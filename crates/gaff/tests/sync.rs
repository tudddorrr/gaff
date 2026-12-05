mod support;

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use gaff::discovery;
use gaff::ids::{DocumentId, UserId};
use gaff::sync::Sync;
use support::temp_dir;

const SERVER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server");
const ALEX: &str = "0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11";
const SAM: &str = "6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b";
const READY: Duration = Duration::from_secs(20);
const PATIENCE: Duration = Duration::from_secs(15);
const STEP: Duration = Duration::from_millis(20);

struct Server {
    child: Child,
}

impl Server {
    fn spawn(dir: &Path) -> Self {
        let child = Command::new("node")
            .arg("src/main.ts")
            .current_dir(SERVER)
            .env("GAFF_DATA_DIR", dir)
            .env("GAFF_PORT", "0")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("node on PATH, and pnpm -C server install has run");

        Self { child }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

async fn answers(dir: &Path) {
    let deadline = Instant::now() + READY;

    while Instant::now() < deadline {
        if let Some(server) = discovery::resolve(None, dir)
            && gaff::http::health(&server.http).await
        {
            return;
        }

        tokio::time::sleep(STEP).await;
    }

    panic!("the server never answered /health");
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
async fn two_replicas_converge_and_reconnect_after_a_restart() {
    let dir = temp_dir("sync");
    let server = Server::spawn(&dir);

    answers(&dir).await;

    let document = seed(&dir);
    let alex: UserId = ALEX.parse().unwrap();
    let sam: UserId = SAM.parse().unwrap();
    let one = Sync::open(None, &dir, document.clone(), &alex);
    let two = Sync::open(None, &dir, document, &sam);
    let first = one.replica();
    let second = two.replica();
    let task_one = tokio::spawn(one.run());
    let task_two = tokio::spawn(two.run());

    first.insert(0, "hello ");
    eventually("the first edit on the second replica", || {
        second.text() == "hello "
    })
    .await;

    second.insert(second.text().len() as u32, "world");
    eventually("both edits on both replicas", || {
        first.text() == "hello world" && second.text() == "hello world"
    })
    .await;

    drop(server);
    let _restarted = Server::spawn(&dir);
    answers(&dir).await;

    first.insert(0, "!");
    eventually("the edit after the restart on the second replica", || {
        second.text() == "!hello world"
    })
    .await;

    task_one.abort();
    task_two.abort();
}
