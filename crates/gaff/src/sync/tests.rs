use std::sync::Arc;

use rune::Waker;
use tokio::sync::mpsc;

use crate::ids::{DocumentId, UserId};

use super::replica::{awareness, state_of};
use super::*;

// A replica a unit test drives on its own has no window to wake.
fn quiet() -> Waker {
    Arc::new(|| {})
}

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
        depth: 0,
        code_language: None,
        title: None,
        region: None,
        owner: None,
        alt: None,
        width: None,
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

// After set_blocks writes the same blocks again, the state vector does not advance.
#[test]
fn an_unchanged_block_inserts_no_items() {
    let (outbox, _) = channel();
    let room = Replica::new(outbox, quiet());
    let mut wanted = block("b1", "text", "body");
    wanted.region = Some("main".to_string());
    wanted.owner = Some("Tudor".to_string());
    wanted.alt = Some("diagram".to_string());

    room.set_blocks(&[wanted.clone()]);
    let before = room.state_vector();

    room.set_blocks(&[wanted]);

    assert_eq!(
        room.state_vector(),
        before,
        "unchanged blocks still inserted items"
    );
}

// A photo's width travels with the block through the room.
#[test]
fn a_photo_width_round_trips_through_the_room() {
    let room = replica();
    let mut photo = block("b1", "image", "/files/one.png");
    photo.alt = Some("one".to_string());
    photo.width = Some(0.6);

    room.set_blocks(&[photo.clone()]);
    assert_eq!(room.blocks(), vec![photo]);
}

// A code block's code language travels with the block through the room.
#[test]
fn a_code_language_round_trips_through_the_room() {
    let room = replica();
    let mut code = block("b1", "code", "const x = 1");
    code.code_language = Some("javascript".to_string());
    code.title = Some("documents.js".to_string());

    room.set_blocks(&[code.clone()]);
    assert_eq!(room.blocks(), vec![code.clone()]);

    let before = room.state_vector();
    code.code_language = Some("typescript".to_string());
    room.set_blocks(&[code.clone()]);
    assert_eq!(room.blocks(), vec![code]);
    assert_ne!(
        room.state_vector(),
        before,
        "the changed code language sent no update"
    );
}

// A reconnect restores the peer without pushing the step the panel already took.
#[test]
fn a_reconnect_does_not_repeat_the_current_agent_step() {
    let (outbox, _) = channel();
    let here = Replica::new(outbox, quiet());
    let step = awareness(
        7,
        1,
        "{\"gaff\":{\"name\":\"You\",\"agent\":true,\"line\":2,\"progress\":\"insert_markdown\"}}",
    );

    here.aware(&step).expect("a valid awareness update");
    assert_eq!(here.take_steps().len(), 1);

    here.forget_peers();
    here.aware(&step).expect("a valid awareness update");

    assert_eq!(here.peers().len(), 1, "the peer came back");
    assert!(
        here.take_steps().is_empty(),
        "the reconnect wrote the same step again"
    );

    let next = awareness(
        7,
        2,
        "{\"gaff\":{\"name\":\"You\",\"agent\":true,\"line\":3,\"progress\":\"thinking\"}}",
    );

    here.aware(&next).expect("a valid awareness update");
    assert_eq!(here.take_steps().len(), 1);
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
            status: None,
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
            status: None,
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
            status: None,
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
