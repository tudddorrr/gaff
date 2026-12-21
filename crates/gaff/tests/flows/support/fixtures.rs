use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use gaff::discovery;
use gaff::http;
use gaff::ids::{FolderId, UserId};
use gaff::sync;

use super::SERVER;

/// A stub that prints its own url, so a flow reaches it instead of a model or a board.
pub struct Stub {
    child: Child,
    pub url: String,
}

impl Stub {
    /// Starts a node script that prints its url on the first line of stdout.
    pub fn spawn(script: &str, env: &[(&str, String)]) -> Self {
        let mut command = Command::new("node");

        command
            .arg(script)
            .current_dir(SERVER)
            .envs(env.iter().map(|(name, value)| (*name, value)))
            .stdout(Stdio::piped());

        let mut child = command.spawn().expect("node runs the stub");
        let stdout = child.stdout.take().expect("the stub prints its url");
        let mut line = String::new();

        BufReader::new(stdout)
            .read_line(&mut line)
            .expect("the stub url");

        Self {
            child,
            url: line.trim().to_string(),
        }
    }
}

impl Drop for Stub {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The address and user the server wrote into this device.
pub fn published(dir: &Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

/// A device with a folder and a document, for editing flows.
pub fn seed(dir: &Path) -> (String, UserId) {
    let (base, user) = published(dir);

    sync::runtime().block_on(async {
        http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    (base, user)
}

/// The stored order of one level, by title.
pub fn order(base: &str, parent: Option<&FolderId>) -> Vec<String> {
    let base = base.to_string();
    let stored = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    let mut rows: Vec<(f64, String)> = stored
        .iter()
        .filter(|one| one.folder_id.as_ref() == parent)
        .map(|one| (one.position, one.title.clone()))
        .collect();

    rows.sort_by(|one, other| one.0.total_cmp(&other.0));

    rows.into_iter().map(|(_, title)| title).collect()
}

/// Saves an agent the server holds, so a flow shows asking rather than typing a key.
pub fn save_agent(base: &str, name: &str, model: &str, effort: Option<&str>, key: Option<&str>) {
    sync::runtime().block_on(async {
        http::agent::create(
            base,
            &http::agent::Form {
                provider: "opencode-go",
                name,
                model,
                effort,
                instructions: None,
                key,
            },
        )
        .await
        .expect("the agent settings");
    });
}

/// The one agent a chat flow needs, ready to run against a stub model.
pub fn set_up_agent(base: &str) {
    save_agent(base, "You", "stub", None, Some("sk-stub"));
}
