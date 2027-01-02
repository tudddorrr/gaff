use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};

use rune::Waker;
use serde::Deserialize;
use tokio::sync::mpsc;
use yrs::encoding::read::{Cursor, Read};
use yrs::encoding::write::Write;
use yrs::updates::decoder::{Decode, DecoderV1};
use yrs::updates::encoder::{Encoder, EncoderV1};
use yrs::{
    Array, ArrayRef, Doc, GetString, Map, MapPrelim, MapRef, OffsetKind, Options, Out, ReadTxn,
    StateVector, Text, TextRef, Transact, TransactionMut, Update,
};

use super::{
    Aware, BLOCKS, CHAT, ChatEntry, Claim, Error, LOCKS, Live, Peer, Seen, Sent, StoredBlock,
    Wrapped,
};

pub struct Replica {
    doc: Doc,
    blocks: ArrayRef,
    chat: ArrayRef,
    locks: MapRef,
    // The id this window is known by in the room, and what it last said about itself.
    pub(super) client: u64,
    me: std::sync::Mutex<Option<(Aware, u64)>>,
    peers: std::sync::Mutex<BTreeMap<u64, Seen>>,
    // Every agent state as it arrived, in order. A step that a later state overwrites within
    // one poll still lands here, so the panel can show each step in turn.
    steps: std::sync::Mutex<VecDeque<Peer>>,
    outbox: mpsc::UnboundedSender<Sent>,
    live: std::sync::Mutex<Live>,
    ready: AtomicBool,
    // Asks the window for a frame, because an idle window draws nothing and the room answers on
    // a thread of its own.
    waker: Waker,
}

impl Replica {
    pub(super) fn new(outbox: mpsc::UnboundedSender<Sent>, waker: Waker) -> Self {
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
            ready: AtomicBool::new(false),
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
        let mut steps = hold(&self.steps);

        steps.drain(..).collect()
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
        *hold(&self.live)
    }

    /// The other people and agents in the room, in name order.
    pub fn peers(&self) -> Vec<Peer> {
        let held = hold(&self.peers);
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
            status: None,
            place: None,
        };
        let mut me = hold(&self.me);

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

    // Drops every peer the room may no longer hold, while keeping each clock so a reconnect does
    // not repeat a step the panel already took.
    pub(super) fn forget_peers(&self) {
        let mut peers = hold(&self.peers);
        let mut changed = false;

        for seen in peers.values_mut() {
            if seen.peer.take().is_some() {
                changed = true;
            }
        }

        drop(peers);

        if changed {
            (self.waker)();
        }
    }

    // What the room is told on every fresh socket, so a window that reconnects is still here.
    pub(super) fn say_again(&self) -> Option<Vec<u8>> {
        let mut me = hold(&self.me);
        let (state, clock) = me.as_mut()?;

        *clock += 1;

        Some(awareness(self.client, *clock, &state_of(state)))
    }

    // The room's states of every client, applied in one pass. A stale clock is dropped.
    pub(super) fn aware(&self, bytes: &[u8]) -> Result<(), Error> {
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
                    status: state.status,
                    place: state.place,
                }),
                // A removal carries null. Another app writes states with no `gaff` key, so the
                // client skips them.
                Some(Wrapped { gaff: None }) => continue,
                None => None,
            };

            heard.push((client, clock, peer));
        }

        let mut peers = hold(&self.peers);

        for (client, clock, peer) in heard {
            if client == self.client {
                continue;
            }

            let seen = peers.get(&client);
            let fresh = seen.is_none_or(|seen| seen.clock < clock);
            let restored = peer.is_some()
                && seen.is_some_and(|seen| seen.clock == clock && seen.peer.is_none());

            if fresh || restored {
                if fresh
                    && let Some(peer) = &peer
                    && peer.agent
                {
                    let mut steps = hold(&self.steps);

                    steps.push_back(peer.clone());
                }

                peers.insert(client, Seen { clock, peer });
            }
        }

        drop(peers);
        (self.waker)();

        Ok(())
    }

    pub(super) fn set_live(&self, now: Live) {
        let mut held = hold(&self.live);
        let changed = *held != now;

        *held = now;
        drop(held);

        if changed {
            (self.waker)();
        }
    }

    pub(super) fn state_vector(&self) -> StateVector {
        self.doc.transact().state_vector()
    }

    pub(super) fn missing(&self, known: &StateVector) -> Vec<u8> {
        self.doc.transact().encode_state_as_update_v1(known)
    }

    pub(super) fn mark_ready(&self) {
        self.ready.store(true, Ordering::Release);
    }

    pub fn ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }

    pub(super) fn apply(&self, update: &[u8]) -> Result<(), Error> {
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

fn hold<T>(lock: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|held| held.into_inner())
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
    let number = |key: &str| match map.get(txn, key) {
        Some(Out::Any(yrs::Any::Number(found))) => found.as_f64(),
        _ => None,
    };
    let depth = match map.get(txn, "depth") {
        Some(Out::Any(yrs::Any::Number(number))) => number
            .as_i64()
            .unwrap_or(0)
            .clamp(0, crate::screen::MAX_LIST_DEPTH as i64)
            as u8,
        _ => 0,
    };

    Some(StoredBlock {
        id: id.to_string(),
        kind: kind.to_string(),
        text,
        depth,
        code_language: word("codeLanguage"),
        title: word("title"),
        region: word("region"),
        owner: word("owner"),
        alt: word("alt"),
        width: number("width").map(|value| value.clamp(0.25, 1.0) as f32),
    })
}

// Puts one block's fields on its map, changing only what differs.
fn fill(txn: &mut TransactionMut, map: &MapRef, want: &StoredBlock) {
    set_word(txn, map, "id", &want.id);
    set_word(txn, map, "kind", &want.kind);

    let text: TextRef = map.get_or_init(txn, "text");
    set_text(txn, &text, &want.text);

    set_depth(txn, map, want.depth);
    set_optional(txn, map, "codeLanguage", want.code_language.as_deref());
    set_optional(txn, map, "title", want.title.as_deref());
    set_optional(txn, map, "region", want.region.as_deref());
    set_optional(txn, map, "owner", want.owner.as_deref());
    set_optional(txn, map, "alt", want.alt.as_deref());
    match want.width {
        Some(width) => set_number(txn, map, "width", f64::from(width).clamp(0.25, 1.0)),
        None => {
            if map.get(txn, "width").is_some() {
                map.remove(txn, "width");
            }
        }
    }
}

fn set_depth(txn: &mut TransactionMut, map: &MapRef, depth: u8) {
    let want = depth.min(crate::screen::MAX_LIST_DEPTH);
    let current = match map.get(txn, "depth") {
        Some(Out::Any(yrs::Any::Number(number))) => number.as_i64().unwrap_or(0),
        _ => 0,
    };

    if want == 0 {
        if map.get(txn, "depth").is_some() {
            map.remove(txn, "depth");
        }

        return;
    }

    if current != i64::from(want) {
        map.insert(txn, "depth", i64::from(want));
    }
}

fn set_number(txn: &mut TransactionMut, map: &MapRef, key: &str, value: f64) {
    if let Some(Out::Any(yrs::Any::Number(current))) = map.get(txn, key)
        && current
            .as_f64()
            .is_some_and(|seen| (seen - value).abs() < 1e-6)
    {
        return;
    }

    map.insert(txn, key, value);
}

fn set_word(txn: &mut TransactionMut, map: &MapRef, key: &str, value: &str) {
    if let Some(Out::Any(yrs::Any::String(current))) = map.get(txn, key)
        && &*current == value
    {
        return;
    }

    map.insert(txn, key, value);
}

fn set_optional(txn: &mut TransactionMut, map: &MapRef, key: &str, value: Option<&str>) {
    match (map.get(txn, key), value) {
        (Some(Out::Any(yrs::Any::String(current))), Some(next)) if &*current == next => {}
        (None, None) => {}
        (_, Some(next)) => {
            map.insert(txn, key, next);
        }
        (_, None) => {
            map.remove(txn, key);
        }
    }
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
    let removed = before.len() as u32 - prefix - suffix;
    let inserted = slice(&after, prefix, after.len() as u32 - suffix);

    if removed > 0 {
        text.remove_range(txn, prefix, removed);
    }

    text.insert(txn, prefix, &inserted);
}

// The state both sides read: the one key, holding what the room may know.
pub(super) fn state_of(aware: &Aware) -> String {
    serde_json::to_string(&Wrapped {
        gaff: Some(aware.clone()),
    })
    .unwrap_or_else(|_| "null".to_string())
}

// One client's state as the awareness protocol carries it: a count, then the id, the clock and
// the JSON.
pub(super) fn awareness(client: u64, clock: u64, json: &str) -> Vec<u8> {
    let mut encoder = EncoderV1::new();

    encoder.write_var(1u32);
    encoder.write_var(client);
    encoder.write_var(clock);
    encoder.write_string(json);

    encoder.to_vec()
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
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
