use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Message as Frame;
use yrs::encoding::read::{Cursor, Read};
use yrs::encoding::write::Write;
use yrs::sync::SyncMessage;
use yrs::updates::decoder::{Decode, DecoderV1};
use yrs::updates::encoder::{Encode, Encoder, EncoderV1};
use yrs::{
    Array, ArrayRef, Doc, GetString, OffsetKind, Options, ReadTxn, StateVector, Text, TextRef,
    Transact, TransactionMut, Update,
};

use crate::discovery;
use crate::ids::{DocumentId, UserId};

pub const TEXT: &str = "content";
// The lines the room's people and agents wrote, in the order they arrived.
pub const CHAT: &str = "chat";

/// One line of the room's chat, as the server stores it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ChatEntry {
    #[serde(rename = "authorId")]
    pub author: UserId,
    pub agent: bool,
    pub text: String,
}

// A socket and a timer need a reactor, and the window keeps its own executor.
pub fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

    RUNTIME.get_or_init(|| tokio::runtime::Runtime::new().expect("a tokio runtime"))
}

// Hands a future to the reactor and brings its answer back to the window's executor.
pub async fn ask<T: Send + 'static>(task: impl Future<Output = T> + Send + 'static) -> T {
    let (answer, waited) = tokio::sync::oneshot::channel();

    runtime().spawn(async move {
        let _ = answer.send(task.await);
    });

    waited.await.expect("the reactor answered")
}

// The socket shares the HTTP port; the server answers it next to /health.
const PATH: &str = "/sync";
const RETRY: Duration = Duration::from_millis(500);
// Each failed attempt waits twice as long as the one before, up to this, so a server that stays down is not hammered.
const RETRY_MAX: Duration = Duration::from_secs(5);
// The server drops a client that says nothing for 60 s, and a fresh room replays its log.
const KEEPALIVE: Duration = Duration::from_secs(20);

// hocuspocus message tags: the server prefixes every frame with the room name.
const SYNC: u8 = 0;
const SYNC_REPLY: u8 = 4;
const AUTH: u8 = 2;
const AUTH_TOKEN: u8 = 0;
const AUTH_DENIED: u8 = 1;
const AUTHENTICATED: u8 = 2;
const CLOSE: u8 = 7;

#[derive(Debug)]
pub enum Error {
    Server,
    Refused(String),
    Socket(Box<tokio_tungstenite::tungstenite::Error>),
    Decode(yrs::encoding::read::Error),
    Update(yrs::error::UpdateError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Server => f.write_str("no gaff server answers"),
            Self::Refused(reason) => write!(f, "the server refused the room: {reason}"),
            Self::Socket(error) => write!(f, "socket error: {error}"),
            Self::Decode(error) => write!(f, "bad protocol message: {error}"),
            Self::Update(error) => write!(f, "bad update: {error}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<tokio_tungstenite::tungstenite::Error> for Error {
    fn from(error: tokio_tungstenite::tungstenite::Error) -> Self {
        Self::Socket(Box::new(error))
    }
}

impl From<yrs::encoding::read::Error> for Error {
    fn from(error: yrs::encoding::read::Error) -> Self {
        Self::Decode(error)
    }
}

impl From<yrs::error::UpdateError> for Error {
    fn from(error: yrs::error::UpdateError) -> Self {
        Self::Update(error)
    }
}

/// How the socket to the room stands, so the pane can word it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    // No socket yet, or one that just ended: the retry loop is running.
    Waiting,
    Open,
    // A refusal ends the retries, so this state stays until the document changes.
    Refused,
}

pub struct Replica {
    doc: Doc,
    text: TextRef,
    chat: ArrayRef,
    outbox: mpsc::UnboundedSender<Vec<u8>>,
    changes: watch::Sender<u64>,
    live: watch::Sender<Live>,
}

impl Replica {
    fn new(outbox: mpsc::UnboundedSender<Vec<u8>>) -> Self {
        // Yjs measures text in UTF-16 units, so the indices here must count the same unit.
        let doc = Doc::with_options(Options {
            offset_kind: OffsetKind::Utf16,
            ..Default::default()
        });
        let text = doc.get_or_insert_text(TEXT);
        let chat = doc.get_or_insert_array(CHAT);
        let (changes, _) = watch::channel(0);
        let (live, _) = watch::channel(Live::Waiting);

        Self {
            doc,
            text,
            chat,
            outbox,
            changes,
            live,
        }
    }

    pub fn text(&self) -> String {
        let txn = self.doc.transact();
        self.text.get_string(&txn)
    }

    // An entry the client cannot read is skipped, so one bad line never hides the rest of the room.
    pub fn chat(&self) -> Vec<ChatEntry> {
        let txn = self.doc.transact();
        let mut entries = Vec::new();

        for index in 0..self.chat.len(&txn) {
            let raw = match self.chat.get(&txn, index) {
                Some(yrs::Out::Any(yrs::Any::String(text))) => text.to_string(),
                _ => continue,
            };

            if let Ok(entry) = serde_json::from_str::<ChatEntry>(&raw) {
                entries.push(entry);
            }
        }

        entries
    }

    pub fn insert(&self, index: u32, text: &str) {
        self.edit(|txn, body| body.insert(txn, index, text));
    }

    // A panel holds a plain string, so its change becomes one delete and one insert.
    pub fn set_text(&self, next: &str) {
        let current = self.text();

        if current == next {
            return;
        }

        let before = units(&current);
        let after = units(next);
        let prefix = common_prefix(&before, &after);
        let suffix = common_suffix(&before, &after, prefix);
        let removed = len(&current) - prefix - suffix;
        let inserted = slice(&after, prefix, len(next) - suffix);

        self.edit(|txn, body| {
            if removed > 0 {
                body.remove_range(txn, prefix, removed);
            }

            body.insert(txn, prefix, &inserted);
        });
    }

    // Wakes a reader after a remote update lands.
    pub fn changed(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    pub fn live(&self) -> Live {
        *self.live.borrow()
    }

    // Wakes a reader when the socket opens, drops, or is refused.
    pub fn watched(&self) -> watch::Receiver<Live> {
        self.live.subscribe()
    }

    fn set_live(&self, now: Live) {
        self.live.send_if_modified(|state| {
            let seen = *state != now;
            *state = now;

            seen
        });
    }

    fn state_vector(&self) -> StateVector {
        self.doc.transact().state_vector()
    }

    fn missing(&self, known: &StateVector) -> Vec<u8> {
        self.doc.transact().encode_state_as_update_v1(known)
    }

    fn apply(&self, update: &[u8]) -> Result<(), Error> {
        let decoded = Update::decode_v1(update)?;
        let mut txn = self.doc.transact_mut();

        txn.apply_update(decoded)?;
        drop(txn);

        self.changes.send_modify(|count| *count += 1);

        Ok(())
    }

    // Local edits queue the difference for the socket. A remote apply never does, so nothing echoes.
    fn edit(&self, change: impl FnOnce(&mut TransactionMut, &TextRef)) {
        let before = self.doc.transact().state_vector();
        let mut txn = self.doc.transact_mut();

        change(&mut txn, &self.text);

        let update = txn.encode_state_as_update_v1(&before);
        drop(txn);

        let _ = self.outbox.send(update);
    }
}

pub struct Sync {
    overridden: Option<String>,
    dir: PathBuf,
    document: DocumentId,
    token: String,
    replica: Arc<Replica>,
    outbox: mpsc::UnboundedReceiver<Vec<u8>>,
}

impl Sync {
    pub fn open(
        overridden: Option<String>,
        dir: &Path,
        document: DocumentId,
        actor: &UserId,
    ) -> Self {
        let (outbox, queued) = mpsc::unbounded_channel();

        Self {
            overridden,
            dir: dir.to_path_buf(),
            document,
            token: token(actor),
            replica: Arc::new(Replica::new(outbox)),
            outbox: queued,
        }
    }

    pub fn replica(&self) -> Arc<Replica> {
        Arc::clone(&self.replica)
    }

    // Ports change when the server restarts, so every attempt reads server.url again.
    // A refusal is terminal: the same attempt fails until the token or the document changes.
    pub async fn run(mut self) -> Error {
        let mut wait = RETRY;

        loop {
            let attempt = tokio::time::Instant::now();
            let outcome = self.session().await;

            match outcome {
                Err(refused @ Error::Refused(_)) => {
                    self.replica.set_live(Live::Refused);

                    return refused;
                }
                _ => self.replica.set_live(Live::Waiting),
            }

            // A session that held for a while says the server was there, so the next wait starts short.
            if attempt.elapsed() > RETRY_MAX {
                wait = RETRY;
            }

            tokio::time::sleep(wait).await;
            wait = (wait * 2).min(RETRY_MAX);
        }
    }

    async fn session(&mut self) -> Result<(), Error> {
        let server = discovery::resolve(self.overridden.clone(), &self.dir).ok_or(Error::Server)?;
        let url = socket_url(&server.http).ok_or(Error::Server)?;
        let (socket, _) = tokio_tungstenite::connect_async(&url).await?;
        let (mut sink, mut stream) = socket.split();
        let Sync {
            document,
            token,
            replica,
            outbox,
            ..
        } = self;

        replica.set_live(Live::Open);

        sink.send(Frame::binary(auth_frame(document, token)))
            .await?;
        sink.send(Frame::binary(sync_frame(
            document,
            &SyncMessage::SyncStep1(replica.state_vector()),
        )))
        .await?;

        let mut keepalive =
            tokio::time::interval_at(tokio::time::Instant::now() + KEEPALIVE, KEEPALIVE);

        loop {
            tokio::select! {
                incoming = stream.next() => {
                    let Some(incoming) = incoming else {
                        return Ok(());
                    };

                    match incoming? {
                        Frame::Binary(bytes) => {
                            for reply in receive(document, replica, &bytes)? {
                                sink.send(Frame::binary(reply)).await?;
                            }
                        }
                        Frame::Close(_) => return Ok(()),
                        _ => {}
                    }
                }
                Some(update) = outbox.recv() => {
                    let message = SyncMessage::Update(update);
                    sink.send(Frame::binary(sync_frame(document, &message)))
                        .await?;
                }
                _ = keepalive.tick() => {
                    let message = SyncMessage::SyncStep1(replica.state_vector());
                    sink.send(Frame::binary(sync_frame(document, &message)))
                        .await?;
                }
            }
        }
    }
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn len(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

fn common_prefix(left: &[u16], right: &[u16]) -> u32 {
    left.iter()
        .zip(right)
        .take_while(|(one, other)| one == other)
        .count() as u32
}

// The suffix may not reach back past the prefix, or the two would claim the same units.
fn common_suffix(left: &[u16], right: &[u16], prefix: u32) -> u32 {
    let room = left.len().min(right.len()) - prefix as usize;

    left.iter()
        .rev()
        .zip(right.iter().rev())
        .take(room)
        .take_while(|(one, other)| one == other)
        .count() as u32
}

fn slice(units: &[u16], start: u32, end: u32) -> String {
    String::from_utf16_lossy(&units[start as usize..end as usize])
}

fn token(actor: &UserId) -> String {
    format!("actor={}&kind=user", actor.as_str())
}

fn socket_url(http: &str) -> Option<String> {
    let (scheme, rest) = match http.split_once("://") {
        Some(("https", rest)) => ("wss", rest),
        Some(("http", rest)) => ("ws", rest),
        _ => return None,
    };

    Some(format!("{scheme}://{rest}{PATH}"))
}

fn auth_frame(document: &DocumentId, token: &str) -> Vec<u8> {
    let mut encoder = EncoderV1::new();

    encoder.write_string(document.as_str());
    encoder.write_var(AUTH);
    encoder.write_var(AUTH_TOKEN);
    encoder.write_string(token);

    encoder.to_vec()
}

fn sync_frame(document: &DocumentId, message: &SyncMessage) -> Vec<u8> {
    let mut encoder = EncoderV1::new();

    encoder.write_string(document.as_str());
    encoder.write_var(SYNC);
    message.encode(&mut encoder);

    encoder.to_vec()
}

fn receive(document: &DocumentId, replica: &Replica, bytes: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
    let mut decoder = DecoderV1::new(Cursor::new(bytes));

    decoder.read_string()?;

    match decoder.read_var::<u8>()? {
        SYNC | SYNC_REPLY => match SyncMessage::decode(&mut decoder)? {
            SyncMessage::SyncStep1(vector) => {
                let reply = SyncMessage::SyncStep2(replica.missing(&vector));

                Ok(vec![sync_frame(document, &reply)])
            }
            SyncMessage::SyncStep2(update) | SyncMessage::Update(update) => {
                replica.apply(&update)?;
                Ok(vec![])
            }
        },
        AUTH => match decoder.read_var::<u8>()? {
            AUTH_DENIED => Err(Error::Refused(decoder.read_string()?.to_string())),
            AUTHENTICATED => {
                decoder.read_string()?;
                Ok(vec![])
            }
            _ => Ok(vec![]),
        },
        CLOSE => Err(Error::Refused(decoder.read_string()?.to_string())),
        _ => Ok(vec![]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replica() -> Arc<Replica> {
        let dir = std::env::temp_dir().join("gaff-sync-unit");
        let document: DocumentId = "0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11".parse().unwrap();
        let actor: UserId = "6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b".parse().unwrap();

        Sync::open(None, &dir, document, &actor).replica()
    }

    #[test]
    fn set_text_writes_the_given_text() {
        let text = replica();

        text.set_text("# Title\n\nbody");
        text.set_text("# Title\n\nbody!");

        assert_eq!(text.text(), "# Title\n\nbody!");
    }

    #[test]
    fn set_text_writes_text_that_is_not_ascii() {
        let text = replica();

        text.set_text("héllo 😀");
        text.set_text("héllo 😀!");
        text.set_text("");

        assert_eq!(text.text(), "");
    }
}
