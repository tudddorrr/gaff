use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rune::Waker;
use serde::Deserialize;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as Frame;
use yrs::encoding::read::{Cursor, Read};
use yrs::encoding::write::Write;
use yrs::sync::SyncMessage;
use yrs::updates::decoder::{Decode, DecoderV1};
use yrs::updates::encoder::{Encode, Encoder, EncoderV1};
use yrs::{
    Array, ArrayRef, Doc, GetString, Map, MapPrelim, MapRef, OffsetKind, Options, Out, ReadTxn,
    StateVector, Text, TextRef, Transact, TransactionMut, Update,
};

use crate::discovery;
use crate::ids::{DocumentId, UserId};

// The blocks a document is made of, named the same in server/src/sync/blocks.ts.
pub const BLOCKS: &str = "blocks";
// The lines the room's people and agents wrote, in the order they arrived.
pub const CHAT: &str = "chat";
// The claim a run holds on the room, named the same in server/src/agent/locks.ts.
pub const LOCKS: &str = "locks";

/// One block as the room stores it. The kind names the block's own kind, so a kind this build
/// does not draw still round-trips.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredBlock {
    pub id: String,
    pub kind: String,
    pub text: String,
    pub region: Option<String>,
    pub owner: Option<String>,
    pub alt: Option<String>,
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

// A replica a unit test drives on its own has no window to wake.
#[cfg(test)]
fn quiet() -> Waker {
    std::sync::Arc::new(|| {})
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

pub struct Replica {
    doc: Doc,
    blocks: ArrayRef,
    chat: ArrayRef,
    locks: MapRef,
    // The id this window is known by in the room, and what it last said about itself.
    client: u64,
    me: std::sync::Mutex<Option<(Aware, u64)>>,
    peers: std::sync::Mutex<BTreeMap<u64, Seen>>,
    // Every agent state as it arrived, in order. A step that a later state overwrites within
    // one poll still lands here, so the panel can show each step in turn.
    steps: std::sync::Mutex<VecDeque<Peer>>,
    outbox: mpsc::UnboundedSender<Sent>,
    live: std::sync::Mutex<Live>,
    // Asks the window for a frame, because an idle window draws nothing and the room answers on
    // a thread of its own.
    waker: Waker,
}

impl Replica {
    fn new(outbox: mpsc::UnboundedSender<Sent>, waker: Waker) -> Self {
        // Yjs measures text in UTF-16 units, so the indices here must count the same unit.
        let doc = Doc::with_options(Options {
            offset_kind: OffsetKind::Utf16,
            ..Default::default()
        });
        // The room keeps the highest clock it heard for an id, so the id is the replica's own and
        // dies with it: a window that opens the document again is a new client with a fresh clock.
        let client = doc.client_id().get();
        let blocks = doc.get_or_insert_array(BLOCKS);
        let chat = doc.get_or_insert_array(CHAT);
        let locks = doc.get_or_insert_map(LOCKS);

        Self {
            doc,
            blocks,
            chat,
            locks,
            client,
            me: std::sync::Mutex::new(None),
            peers: std::sync::Mutex::new(BTreeMap::new()),
            steps: std::sync::Mutex::new(VecDeque::new()),
            outbox,
            live: std::sync::Mutex::new(Live::Opening),
            waker,
        }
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

    /// When the claim a run holds on the room expires, in epoch milliseconds.
    pub fn run_until(&self) -> Option<u64> {
        #[derive(Deserialize)]
        struct Held {
            until: u64,
        }

        let txn = self.doc.transact();
        let raw = match self.locks.get(&txn, "run") {
            Some(yrs::Out::Any(yrs::Any::String(held))) => held.to_string(),
            _ => return None,
        };

        serde_json::from_str::<Held>(&raw)
            .ok()
            .map(|held| held.until)
    }

    /// Every live block claim in the room.
    pub fn claims(&self) -> Vec<Claim> {
        let txn = self.doc.transact();
        let raw = match self.locks.get(&txn, "claims") {
            Some(yrs::Out::Any(yrs::Any::String(text))) => text.to_string(),
            _ => return Vec::new(),
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_millis() as u64)
            .unwrap_or(0);

        serde_json::from_str::<Vec<Claim>>(&raw)
            .map(|claims| {
                claims
                    .into_iter()
                    .filter(|claim| claim.until > now)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Every agent state that arrived since the last call, in the order they arrived.
    pub fn take_steps(&self) -> Vec<Peer> {
        self.steps
            .lock()
            .unwrap_or_else(|held| held.into_inner())
            .drain(..)
            .collect()
    }

    /// Every block the room holds, in the order the document shows them.
    pub fn blocks(&self) -> Vec<StoredBlock> {
        let txn = self.doc.transact();

        self.blocks
            .iter(&txn)
            .filter_map(|item| stored(&txn, item))
            .collect()
    }

    /// Brings the room's blocks to what the window holds: blocks by id, in this order, each with
    /// its own kind and text. One transaction, so the socket hears one update.
    pub fn set_blocks(&self, next: &[StoredBlock]) {
        self.transact(|txn, this| {
            this.reconcile(txn, next);
        });
    }

    fn reconcile(&self, txn: &mut TransactionMut, next: &[StoredBlock]) {
        let mut live: Vec<(String, MapRef)> = Vec::new();

        for item in self.blocks.iter(txn) {
            if let Out::YMap(map) = item
                && let Some(Out::Any(yrs::Any::String(id))) = map.get(txn, "id")
            {
                live.push((id.to_string(), map));
            }
        }

        let mut at = 0;

        while at < live.len() {
            if next.iter().any(|want| want.id == live[at].0) {
                at += 1;
            } else {
                self.blocks.remove_range(txn, at as u32, 1);
                live.remove(at);
            }
        }

        for (index, want) in next.iter().enumerate() {
            match live.iter().position(|(id, _)| id == &want.id) {
                Some(pos) if pos == index => fill(txn, &live[pos].1, want),
                Some(pos) => {
                    live.remove(pos);
                    self.blocks.remove_range(txn, pos as u32, 1);

                    let map: MapRef = self.blocks.insert(txn, index as u32, MapPrelim::default());

                    fill(txn, &map, want);
                    live.insert(index, (want.id.clone(), map));
                }
                None => {
                    let map: MapRef = self.blocks.insert(txn, index as u32, MapPrelim::default());

                    fill(txn, &map, want);
                    live.insert(index, (want.id.clone(), map));
                }
            }
        }
    }

    pub fn live(&self) -> Live {
        *self.live.lock().unwrap_or_else(|held| held.into_inner())
    }

    /// The other people and agents in the room, in name order.
    pub fn peers(&self) -> Vec<Peer> {
        let held = self.peers.lock().unwrap_or_else(|held| held.into_inner());
        let mut all: Vec<Peer> = held.values().filter_map(|seen| seen.peer.clone()).collect();

        all.sort_by(|one, other| one.name.cmp(&other.name));
        all
    }

    /// Tells the room which block this window's caret stands in. A block it already said, and one
    /// with no room to hear it, send nothing.
    pub fn announce(&self, name: &str, block: usize) {
        let next = Aware {
            name: name.to_string(),
            agent: false,
            block: Some(block),
            progress: None,
            place: None,
        };
        let mut me = self.me.lock().unwrap_or_else(|held| held.into_inner());

        if me.as_ref().is_some_and(|(said, _)| *said == next) {
            return;
        }

        let clock = me.as_ref().map_or(1, |(_, clock)| clock + 1);

        *me = Some((next.clone(), clock));
        drop(me);

        let _ = self
            .outbox
            .send(Sent::Aware(awareness(self.client, clock, &state_of(&next))));
    }

    // Drops every peer, so a freshly opened socket starts from what the room answers.
    fn forget_peers(&self) {
        let mut peers = self.peers.lock().unwrap_or_else(|held| held.into_inner());

        if peers.is_empty() {
            return;
        }

        peers.clear();
        drop(peers);
        (self.waker)();
    }

    // What the room is told on every fresh socket, so a window that reconnects is still here.
    fn say_again(&self) -> Option<Vec<u8>> {
        let mut me = self.me.lock().unwrap_or_else(|held| held.into_inner());
        let (state, clock) = me.as_mut()?;

        *clock += 1;

        Some(awareness(self.client, *clock, &state_of(state)))
    }

    // The room's states of every client, applied in one pass. A stale clock is dropped.
    fn aware(&self, bytes: &[u8]) -> Result<(), Error> {
        let mut decoder = DecoderV1::new(Cursor::new(bytes));
        let count: u32 = decoder.read_var()?;
        let mut heard = Vec::new();

        for _ in 0..count {
            let client: u64 = decoder.read_var()?;
            let clock: u64 = decoder.read_var()?;
            let raw = decoder.read_string()?;
            let peer = match serde_json::from_str::<Option<Wrapped>>(raw)? {
                Some(Wrapped { gaff: Some(state) }) => Some(Peer {
                    name: state.name,
                    agent: state.agent,
                    block: state.block,
                    progress: state.progress,
                    place: state.place,
                }),
                // A removal says null. A state another app put there names no `gaff`, so it says
                // nothing about this room and is left out.
                Some(Wrapped { gaff: None }) => continue,
                None => None,
            };

            heard.push((client, clock, peer));
        }

        let mut peers = self.peers.lock().unwrap_or_else(|held| held.into_inner());

        for (client, clock, peer) in heard {
            if client == self.client {
                continue;
            }

            let fresh = peers.get(&client).is_none_or(|seen| seen.clock < clock);

            if fresh {
                if let Some(peer) = &peer
                    && peer.agent
                {
                    self.steps
                        .lock()
                        .unwrap_or_else(|held| held.into_inner())
                        .push_back(peer.clone());
                }

                peers.insert(client, Seen { clock, peer });
            }
        }

        drop(peers);
        (self.waker)();

        Ok(())
    }

    fn set_live(&self, now: Live) {
        let mut held = self.live.lock().unwrap_or_else(|held| held.into_inner());
        let changed = *held != now;

        *held = now;
        drop(held);

        if changed {
            (self.waker)();
        }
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

        // The text, the chat and the socket's state all arrive here, so one wake covers them.
        (self.waker)();

        Ok(())
    }

    // Local edits queue the difference for the socket. A remote apply never does, so nothing echoes.
    fn transact(&self, change: impl FnOnce(&mut TransactionMut, &Self)) {
        let before = self.doc.transact().state_vector();
        let mut txn = self.doc.transact_mut();

        change(&mut txn, self);

        let update = txn.encode_state_as_update_v1(&before);
        drop(txn);

        if !update.is_empty() {
            let _ = self.outbox.send(Sent::Update(update));
        }
    }
}

// One stored block as the room reads it back, or none for an entry that is not one.
fn stored<T: ReadTxn>(txn: &T, item: Out) -> Option<StoredBlock> {
    let Out::YMap(map) = item else {
        return None;
    };
    let Some(Out::Any(yrs::Any::String(id))) = map.get(txn, "id") else {
        return None;
    };
    let Some(Out::Any(yrs::Any::String(kind))) = map.get(txn, "kind") else {
        return None;
    };
    let text = match map.get(txn, "text") {
        Some(Out::YText(text)) => text.get_string(txn),
        Some(Out::Any(yrs::Any::String(text))) => text.to_string(),
        _ => String::new(),
    };
    let word = |key: &str| match map.get(txn, key) {
        Some(Out::Any(yrs::Any::String(found))) => Some(found.to_string()),
        _ => None,
    };

    Some(StoredBlock {
        id: id.to_string(),
        kind: kind.to_string(),
        text,
        region: word("region"),
        owner: word("owner"),
        alt: word("alt"),
    })
}

// Puts one block's fields on its map, changing only what differs.
fn fill(txn: &mut TransactionMut, map: &MapRef, want: &StoredBlock) {
    map.insert(txn, "id", want.id.as_str());
    map.insert(txn, "kind", want.kind.as_str());

    let text: TextRef = map.get_or_init(txn, "text");
    set_text(txn, &text, &want.text);

    let mut put = |key: &str, value: &Option<String>| match value {
        Some(found) => {
            map.insert(txn, key, found.as_str());
        }
        None => {
            map.remove(txn, key);
        }
    };

    put("region", &want.region);
    put("owner", &want.owner);
    put("alt", &want.alt);
}

// Writes a block's text as the small change between what it held and what it holds now.
fn set_text(txn: &mut TransactionMut, text: &TextRef, next: &str) {
    let current = text.get_string(txn);

    if current == next {
        return;
    }

    let before = units(&current);
    let after = units(next);
    let prefix = common_prefix(&before, &after);
    let suffix = common_suffix(&before, &after, prefix);
    let removed = len(&current) - prefix - suffix;
    let inserted = slice(&after, prefix, len(next) - suffix);

    if removed > 0 {
        text.remove_range(txn, prefix, removed);
    }

    text.insert(txn, prefix, &inserted);
}

// The state both sides read: the one key, holding what the room may know.
fn state_of(aware: &Aware) -> String {
    serde_json::to_string(&Wrapped {
        gaff: Some(aware.clone()),
    })
    .unwrap_or_else(|_| "null".to_string())
}

// One client's state as the awareness protocol carries it: a count, then the id, the clock and
// the JSON.
fn awareness(client: u64, clock: u64, json: &str) -> Vec<u8> {
    let mut encoder = EncoderV1::new();

    encoder.write_var(1u32);
    encoder.write_var(client);
    encoder.write_var(clock);
    encoder.write_string(json);

    encoder.to_vec()
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn channel() -> (mpsc::UnboundedSender<Sent>, mpsc::UnboundedReceiver<Sent>) {
        mpsc::unbounded_channel()
    }

    fn replica() -> Arc<Replica> {
        let dir = std::env::temp_dir().join("gaff-sync-unit");
        let document: DocumentId = "0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11".parse().unwrap();
        let actor: UserId = "6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b".parse().unwrap();

        Sync::open(None, &dir, document, &actor, quiet()).replica()
    }

    fn block(id: &str, kind: &str, text: &str) -> StoredBlock {
        StoredBlock {
            id: id.to_string(),
            kind: kind.to_string(),
            text: text.to_string(),
            region: None,
            owner: None,
            alt: None,
        }
    }

    // Blocks round-trip through the room: written, edited in place, reordered and removed.
    #[test]
    fn set_blocks_writes_the_given_blocks() {
        let room = replica();

        room.set_blocks(&[
            block("b1", "heading1", "Title"),
            block("b2", "text", "body"),
        ]);
        assert_eq!(
            room.blocks(),
            vec![
                block("b1", "heading1", "Title"),
                block("b2", "text", "body")
            ]
        );

        room.set_blocks(&[
            block("b2", "text", "body!"),
            block("b1", "heading1", "Title"),
        ]);
        assert_eq!(
            room.blocks(),
            vec![
                block("b2", "text", "body!"),
                block("b1", "heading1", "Title")
            ]
        );

        room.set_blocks(&[block("b2", "quote", "body!")]);
        assert_eq!(room.blocks(), vec![block("b2", "quote", "body!")]);
    }

    // A room answers on a thread of its own and an idle window draws nothing, so the replica has
    // to ask for the frame that reads it.
    #[test]
    fn a_remote_update_asks_the_window_for_a_frame() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let woke = std::sync::Arc::new(AtomicUsize::new(0));
        let counter = std::sync::Arc::clone(&woke);
        let (outbox, mut queued) = mpsc::unbounded_channel();
        let replica = Replica::new(
            outbox,
            std::sync::Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
        );

        replica.set_blocks(&[block("b1", "text", "hi")]);
        let Some(Sent::Update(update)) = queued.try_recv().ok() else {
            panic!("the edit was queued for the socket");
        };
        let before = woke.load(Ordering::SeqCst);

        replica.apply(&update).expect("a valid update");

        assert!(
            woke.load(Ordering::SeqCst) > before,
            "the window was never asked to draw the update"
        );
    }

    // A person's caret reaches another window as the block it stands in, and the room names them.
    #[test]
    fn a_peer_state_says_who_is_here_and_where() {
        let (outbox, mut queued) = channel();
        let here = Replica::new(outbox, quiet());

        here.announce("Tudor", 12);

        let Some(Sent::Aware(bytes)) = queued.try_recv().ok() else {
            panic!("the caret was queued for the socket");
        };

        let (outbox, _) = channel();
        let there = Replica::new(outbox, quiet());

        there.aware(&bytes).expect("a valid awareness update");
        assert_eq!(
            there.peers(),
            vec![Peer {
                name: "Tudor".to_string(),
                agent: false,
                block: Some(12),
                progress: None,
                place: None
            }]
        );

        // A window removes itself from the room, and the peer goes with it.
        there
            .aware(&removed(here.client, 2))
            .expect("a valid awareness update");
        assert!(there.peers().is_empty(), "a removed peer still stands");

        // An agent peer carries the step the run reported, as its code.
        let raw = awareness(
            7,
            1,
            "{\"gaff\":{\"name\":\"You\",\"agent\":true,\"line\":2,\"progress\":\"insert_markdown\",\"place\":{\"kind\":\"heading\",\"text\":\"Ticket\"}}}",
        );

        there.aware(&raw).expect("a valid awareness update");
        assert_eq!(
            there.peers(),
            vec![Peer {
                name: "You".to_string(),
                agent: true,
                block: Some(2),
                progress: Some("insert_markdown".to_string()),
                place: Some(Place {
                    kind: "heading".to_string(),
                    text: Some("Ticket".to_string())
                })
            }]
        );

        // A progress state with no line marks no block, so an agent that only thinks never
        // lands a band on block 0.
        let thinking = awareness(
            7,
            2,
            "{\"gaff\":{\"name\":\"You\",\"agent\":true,\"line\":null,\"progress\":\"thinking\"}}",
        );

        there.aware(&thinking).expect("a valid awareness update");
        assert_eq!(there.peers()[0].block, None);

        there
            .aware(&removed(7, 3))
            .expect("a valid awareness update");
        assert!(there.peers().is_empty(), "a removed peer still stands");
    }

    // The state a window sends for itself never comes back as a peer, whichever window reads it.
    #[test]
    fn a_window_never_lists_itself() {
        let (outbox, mut queued) = channel();
        let here = Replica::new(outbox, quiet());

        here.announce("Tudor", 3);

        let Some(Sent::Aware(bytes)) = queued.try_recv().ok() else {
            panic!("the caret was queued for the socket");
        };

        here.aware(&bytes).expect("a valid awareness update");

        assert_eq!(here.peers(), Vec::new(), "a window lists itself");
    }

    // A state another app kept in the room says nothing here, and must not drop the socket.
    #[test]
    fn a_state_this_app_does_not_read_is_skipped() {
        let (outbox, _) = channel();
        let here = Replica::new(outbox, quiet());
        let raw = awareness(9, 2, "{\"user\":{\"name\":\"Web\"}}");

        here.aware(&raw)
            .expect("a state with no gaff is read and skipped");
        assert!(here.peers().is_empty());
    }

    // The room says a state's clock only once, so a stale update never puts a peer back.
    #[test]
    fn an_older_clock_does_not_undo_a_newer_one() {
        let (outbox, _) = mpsc::unbounded_channel();
        let here = Replica::new(outbox, quiet());

        here.aware(&state_update(9, 5, "Tudor", 3))
            .expect("a valid awareness update");
        here.aware(&state_update(9, 4, "Tudor", 9))
            .expect("a valid awareness update");

        assert_eq!(here.peers()[0].block, Some(3));
    }

    fn state_update(client: u64, clock: u64, name: &str, block: usize) -> Vec<u8> {
        awareness(
            client,
            clock,
            &state_of(&Aware {
                name: name.to_string(),
                agent: false,
                block: Some(block),
                progress: None,
                place: None,
            }),
        )
    }

    fn removed(client: u64, clock: u64) -> Vec<u8> {
        awareness(client, clock, "null")
    }

    #[test]
    fn set_blocks_writes_text_that_is_not_ascii() {
        let room = replica();

        room.set_blocks(&[block("b1", "text", "héllo 😀")]);
        room.set_blocks(&[block("b1", "text", "héllo 😀!")]);
        room.set_blocks(&[block("b1", "text", "")]);

        assert_eq!(room.blocks()[0].text, "");
    }
}
