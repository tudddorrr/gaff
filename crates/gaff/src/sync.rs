use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as Frame;
use yrs::encoding::read::{Cursor, Read};
use yrs::encoding::write::Write;
use yrs::sync::SyncMessage;
use yrs::updates::decoder::{Decode, DecoderV1};
use yrs::updates::encoder::{Encode, Encoder, EncoderV1};
use yrs::{Doc, GetString, ReadTxn, StateVector, Text, TextRef, Transact, TransactionMut, Update};

use crate::discovery;
use crate::ids::{DocumentId, UserId};

pub const TEXT: &str = "content";

// The socket shares the HTTP port; the server answers it next to /health.
const PATH: &str = "/sync";
const RETRY: Duration = Duration::from_millis(500);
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

pub struct Replica {
    doc: Doc,
    text: TextRef,
    outbox: mpsc::UnboundedSender<Vec<u8>>,
}

impl Replica {
    fn new(outbox: mpsc::UnboundedSender<Vec<u8>>) -> Self {
        let doc = Doc::new();
        let text = doc.get_or_insert_text(TEXT);

        Self { doc, text, outbox }
    }

    pub fn text(&self) -> String {
        let txn = self.doc.transact();
        self.text.get_string(&txn)
    }

    pub fn insert(&self, index: u32, text: &str) {
        self.edit(|txn, body| body.insert(txn, index, text));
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
        loop {
            match self.session().await {
                Err(refused @ Error::Refused(_)) => return refused,
                _ => tokio::time::sleep(RETRY).await,
            }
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
