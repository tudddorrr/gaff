use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rune::Waker;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as Frame;
use yrs::encoding::read::{Cursor, Read};
use yrs::encoding::write::Write;
use yrs::sync::SyncMessage;
use yrs::updates::decoder::{Decode, DecoderV1};
use yrs::updates::encoder::{Encode, Encoder, EncoderV1};

use crate::discovery;
use crate::ids::{DocumentId, UserId};

use super::{Error, Live, Replica, Sent};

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
const AWARENESS: u8 = 1;
const QUERY_AWARENESS: u8 = 3;
const AUTH: u8 = 2;
const AUTH_TOKEN: u8 = 0;
const AUTH_DENIED: u8 = 1;
const AUTHENTICATED: u8 = 2;
const CLOSE: u8 = 7;

pub struct Sync {
    overridden: Option<String>,
    dir: PathBuf,
    document: DocumentId,
    token: String,
    replica: Arc<Replica>,
    outbox: mpsc::UnboundedReceiver<Sent>,
}

impl Sync {
    pub fn open(
        overridden: Option<String>,
        dir: &Path,
        document: DocumentId,
        actor: &UserId,
        waker: Waker,
    ) -> Self {
        let (outbox, queued) = mpsc::unbounded_channel();

        Self {
            overridden,
            dir: dir.to_path_buf(),
            document,
            token: token(actor),
            replica: Arc::new(Replica::new(outbox, waker)),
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
        // A frame that removed a peer may have been sent while this socket was down, and no later
        // frame names that client again, so the answer to the query below is the whole truth.
        replica.forget_peers();

        sink.send(Frame::binary(auth_frame(document, token)))
            .await?;
        sink.send(Frame::binary(sync_frame(
            document,
            &SyncMessage::SyncStep1(replica.state_vector()),
        )))
        .await?;
        // Ask for everyone already in the room, then say where this window stands.
        sink.send(Frame::binary(query_frame(document))).await?;

        if let Some(mine) = replica.say_again() {
            sink.send(Frame::binary(aware_frame(document, &mine)))
                .await?;
        }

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
                Some(sent) = outbox.recv() => {
                    let frame = match sent {
                        Sent::Update(update) => {
                            sync_frame(document, &SyncMessage::Update(update))
                        }
                        Sent::Aware(update) => aware_frame(document, &update),
                    };

                    sink.send(Frame::binary(frame)).await?;
                }
                _ = keepalive.tick() => {
                    let message = SyncMessage::SyncStep1(replica.state_vector());
                    sink.send(Frame::binary(sync_frame(document, &message)))
                        .await?;
                    // The room forgets a client that says nothing for 30 s, so the caret is said
                    // again on every keepalive.
                    if let Some(mine) = replica.say_again() {
                        sink.send(Frame::binary(aware_frame(document, &mine)))
                            .await?;
                    }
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

fn aware_frame(document: &DocumentId, update: &[u8]) -> Vec<u8> {
    let mut encoder = EncoderV1::new();

    encoder.write_string(document.as_str());
    encoder.write_var(AWARENESS);
    encoder.write_buf(update);

    encoder.to_vec()
}

fn query_frame(document: &DocumentId) -> Vec<u8> {
    let mut encoder = EncoderV1::new();

    encoder.write_string(document.as_str());
    encoder.write_var(QUERY_AWARENESS);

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
        AWARENESS => {
            replica.aware(decoder.read_buf()?)?;
            Ok(vec![])
        }
        CLOSE => Err(Error::Refused(decoder.read_string()?.to_string())),
        _ => Ok(vec![]),
    }
}
