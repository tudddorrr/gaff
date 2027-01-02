use std::fmt;
use std::future::Future;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::ids::UserId;

mod replica;
mod socket;
#[cfg(test)]
mod tests;

pub use replica::Replica;
pub use socket::Sync;

// The blocks a document is made of, named the same in server/src/sync/blocks.ts.
pub const BLOCKS: &str = "blocks";
// The lines the room's people and agents wrote, in the order they arrived.
pub const CHAT: &str = "chat";
// The claim a run holds on the room, named the same in server/src/agent/locks.ts.
pub const LOCKS: &str = "locks";

/// One block as the room stores it. A kind this build does not draw still round-trips.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredBlock {
    pub id: String,
    pub kind: String,
    pub text: String,
    pub depth: u8,
    pub code_language: Option<String>,
    pub title: Option<String>,
    pub region: Option<String>,
    pub owner: Option<String>,
    pub alt: Option<String>,
    // A photo's width as a share of the text column; none fits the column.
    pub width: Option<f32>,
}

/// Somebody else in the room, and the block they have the caret in or are writing in.
#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    pub name: String,
    pub agent: bool,
    // The block index the peer stands in. None while an agent only thinks or reads.
    pub block: Option<usize>,
    // The step an agent peer is on, as the code the run reported.
    pub progress: Option<String>,
    // The short status line the agent wrote for the person watching.
    pub status: Option<String>,
    // Where the step lands in the document, when it changes the document.
    pub place: Option<Place>,
}

/// Where a step lands, in the words standing there: a heading, a block, or the end.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Place {
    pub kind: String,
    #[serde(default)]
    pub text: Option<String>,
}

impl Peer {
    // The reported code, empty while the peer reports no step.
    pub fn code(&self) -> &str {
        self.progress.as_deref().unwrap_or("")
    }
}

// What a client tells the room about itself, under the one key both sides read.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
struct Aware {
    #[serde(default)]
    name: String,
    #[serde(default)]
    agent: bool,
    #[serde(default, rename = "line")]
    block: Option<usize>,
    #[serde(default)]
    progress: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    place: Option<Place>,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct Wrapped {
    #[serde(default)]
    gaff: Option<Aware>,
}

/// A block range an agent run claims while it edits, read from the room's locks map.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Claim {
    #[serde(rename = "runId")]
    pub run_id: String,
    #[serde(rename = "ownerId")]
    pub owner_id: String,
    pub blocks: Vec<String>,
    pub until: u64,
}

// A peer as the room last described it, and the clock that said so. A later clock wins.
#[derive(Clone)]
struct Seen {
    clock: u64,
    peer: Option<Peer>,
}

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

#[derive(Debug)]
pub enum Error {
    Server,
    Refused(String),
    Socket(Box<tokio_tungstenite::tungstenite::Error>),
    Decode(yrs::encoding::read::Error),
    Update(yrs::error::UpdateError),
    Json(serde_json::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Server => f.write_str("no gaff server answers"),
            Self::Refused(reason) => write!(f, "the server refused the room: {reason}"),
            Self::Socket(error) => write!(f, "socket error: {error}"),
            Self::Decode(error) => write!(f, "bad protocol message: {error}"),
            Self::Update(error) => write!(f, "bad update: {error}"),
            Self::Json(error) => write!(f, "bad awareness state: {error}"),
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

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// How the socket to the room stands, so the pane can word it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    /// No room is open, because the window holds no document: there is nothing to word.
    Idle,
    /// The first attempt, before anything has been reached: a room opening is not news, so this
    /// says nothing on screen.
    Opening,
    // A socket that ended: the retry loop is running.
    Waiting,
    Open,
    // A refusal ends the retries, so this state stays until the document changes.
    Refused,
}

// What the window queues for the socket: a text update, or where its caret stands.
enum Sent {
    Update(Vec<u8>),
    Aware(Vec<u8>),
}
