use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

use gaff::discovery;

use super::{READY, SERVER, STEP};

/// A server the flow owns, killed when the value drops.
pub struct Server {
    child: Child,
}

impl Server {
    /// A device the flow owns. The tour a server writes into a device with no documents goes
    /// before the window opens, so a flow starts from the list it makes itself.
    pub fn spawn(dir: &Path) -> Self {
        Self::spawn_with(dir, &[])
    }

    /// A server a flow points at a stub, so a connector reaches one instead of the internet.
    pub fn spawn_with(dir: &Path, env: &[(&str, String)]) -> Self {
        let server = Self::spawn_as_is_with(dir, env);

        gaff::sync::runtime().block_on(async {
            answers(dir).await;

            let published = discovery::resolve(None, dir).expect("the server published itself");
            let documents = gaff::http::documents::list(&published.http)
                .await
                .expect("the document list");

            for document in documents {
                gaff::http::documents::delete(&published.http, &document.id)
                    .await
                    .expect("a deleted document");
            }
        });

        server
    }

    /// A device that already holds what the flow needs: the tour, or what a flow wrote before
    /// it restarted the server.
    pub fn spawn_as_is(dir: &Path) -> Self {
        Self::spawn_as_is_with(dir, &[])
    }

    fn spawn_as_is_with(dir: &Path, env: &[(&str, String)]) -> Self {
        let mut command = Command::new("node");

        command
            .arg("src/main.ts")
            .current_dir(SERVER)
            .env("GAFF_DATA_DIR", dir)
            .env("GAFF_PORT", "0")
            .envs(env.iter().map(|(name, value)| (*name, value)))
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        Self {
            child: command
                .spawn()
                .expect("node on PATH, and pnpm -C server install has run"),
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Waits until the server a device published answers its health route.
pub async fn answers(dir: &Path) {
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
