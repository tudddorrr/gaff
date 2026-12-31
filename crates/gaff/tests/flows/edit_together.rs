use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use crate::support::{SERVER, Server, answers, shows, temp_dir};
use gaff::ids::{DocumentId, UserId};
use gaff::sync::Sync;

const ALEX: &str = "0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11";
const SAM: &str = "6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b";
const PATIENCE: Duration = Duration::from_secs(15);
const STEP: Duration = Duration::from_millis(20);

fn stored(id: &str, text: &str) -> gaff::sync::StoredBlock {
    gaff::sync::StoredBlock {
        id: id.to_string(),
        kind: "text".to_string(),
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

fn seed(dir: &Path) -> DocumentId {
    let output = Command::new("node")
        .arg("test/seed-document.ts")
        .current_dir(SERVER)
        .env("GAFF_DATA_DIR", dir)
        .output()
        .expect("node runs the seed");
    let printed = String::from_utf8_lossy(&output.stdout).trim().to_string();

    assert!(
        output.status.success(),
        "seeding failed: {printed} {}",
        String::from_utf8_lossy(&output.stderr)
    );

    printed.parse().expect("a document id")
}

async fn eventually(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;

    while Instant::now() < deadline {
        if check() {
            return;
        }

        tokio::time::sleep(STEP).await;
    }

    panic!("timed out waiting for {what}");
}

#[tokio::test]
async fn two_people_edit_one_document_and_the_text_survives_a_restart() {
    shows(
        "Two replicas edit one document, both see the text, and an edit after a server restart lands on both.",
    );

    let dir = temp_dir("sync");
    let server = Server::spawn_as_is(&dir);

    answers(&dir).await;

    let document = seed(&dir);
    let alex: UserId = ALEX.parse().unwrap();
    let sam: UserId = SAM.parse().unwrap();
    let quiet = || -> rune::Waker { std::sync::Arc::new(|| {}) };
    let one = Sync::open(None, &dir, document.clone(), &alex, quiet());
    let two = Sync::open(None, &dir, document, &sam, quiet());
    let first = one.replica();
    let second = two.replica();
    let task_one = tokio::spawn(one.run());
    let task_two = tokio::spawn(two.run());

    first.set_blocks(&[stored("b1", "hello ")]);
    eventually("the first edit on the second replica", || {
        second.blocks() == vec![stored("b1", "hello ")]
    })
    .await;

    second.set_blocks(&[stored("b1", "hello world")]);
    eventually("both edits on both replicas", || {
        first.blocks() == vec![stored("b1", "hello world")]
            && second.blocks() == vec![stored("b1", "hello world")]
    })
    .await;

    drop(server);
    let _restarted = Server::spawn_as_is(&dir);
    answers(&dir).await;

    first.set_blocks(&[stored("b1", "!hello world")]);
    eventually("the edit after the restart on the second replica", || {
        second.blocks() == vec![stored("b1", "!hello world")]
    })
    .await;

    task_one.abort();
    task_two.abort();
}

// The room carries each window's caret, so a person sees who else is in the document and where
// they are working.
#[tokio::test]
async fn two_people_see_where_each_other_works() {
    shows("Two replicas in one room announce where each person works, and neither lists itself.");

    let dir = temp_dir("sync-presence");
    let server = Server::spawn_as_is(&dir);

    answers(&dir).await;

    let document = seed(&dir);
    let alex: UserId = ALEX.parse().unwrap();
    let sam: UserId = SAM.parse().unwrap();
    let quiet = || -> rune::Waker { std::sync::Arc::new(|| {}) };
    let one = Sync::open(None, &dir, document.clone(), &alex, quiet());
    let two = Sync::open(None, &dir, document, &sam, quiet());
    let first = one.replica();
    let second = two.replica();
    let task_one = tokio::spawn(one.run());
    let task_two = tokio::spawn(two.run());

    eventually("the room to hold both windows", || {
        first.live() == gaff::sync::Live::Open && second.live() == gaff::sync::Live::Open
    })
    .await;

    first.announce("Alex", 0);
    eventually("the first window's caret on the second", || {
        second.peers().iter().any(|peer| peer.name == "Alex")
    })
    .await;

    second.announce("Sam", 12);
    eventually(
        "the second window's caret on the first, with its line",
        || {
            first
                .peers()
                .iter()
                .any(|peer| peer.name == "Sam" && peer.block == Some(12))
        },
    )
    .await;

    // A window does not list itself, so the bar names the other people and no one else.
    assert!(
        first.peers().iter().all(|peer| peer.name != "Alex"),
        "a window listed itself: {:?}",
        first.peers()
    );

    task_one.abort();
    task_two.abort();
    drop(server);
}
