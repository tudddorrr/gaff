use std::env;
use std::fs;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::ids::UserId;

pub const FILE: &str = "server.url";
const TIMEOUT: Duration = Duration::from_millis(150);
const HTTP: &str = "http ";
const USER: &str = "user ";

pub struct Server {
    pub http: String,
    pub user: Option<UserId>,
    pub reachable: bool,
}

pub fn data_dir() -> PathBuf {
    if let Ok(dir) = env::var("GAFF_DATA_DIR") {
        return PathBuf::from(dir);
    }

    let home = env::var("HOME").unwrap_or_default();

    if cfg!(target_os = "windows") {
        let appdata = env::var("APPDATA").unwrap_or_else(|_| home.clone());
        return PathBuf::from(appdata).join("gaff");
    }

    if cfg!(target_os = "macos") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("gaff");
    }

    PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("gaff")
}

pub fn published_http(text: &str) -> Option<String> {
    text.lines()
        .find_map(|line| line.strip_prefix(HTTP))
        .map(|url| url.trim().to_string())
}

pub fn published_user(text: &str) -> Option<UserId> {
    text.lines()
        .find_map(|line| line.strip_prefix(USER))?
        .trim()
        .parse()
        .ok()
}

pub fn reachable(url: &str) -> bool {
    let Some(authority) = url.strip_prefix("http://") else {
        return false;
    };

    let Some((host, port)) = authority.rsplit_once(':') else {
        return false;
    };

    let Ok(port) = port.parse::<u16>() else {
        return false;
    };

    let Ok(addresses) = (host, port).to_socket_addrs() else {
        return false;
    };

    addresses
        .into_iter()
        .any(|address| TcpStream::connect_timeout(&address, TIMEOUT).is_ok())
}

pub fn resolve(overridden: Option<String>, dir: &Path) -> Option<Server> {
    let (http, user) = locate(overridden, dir)?;
    let reachable = reachable(&http);

    Some(Server {
        http,
        user,
        reachable,
    })
}

// Reads the published endpoint without probing it, so the socket lets the connect prove liveness.
pub(crate) fn locate(overridden: Option<String>, dir: &Path) -> Option<(String, Option<UserId>)> {
    match overridden {
        Some(url) => Some((url.trim().to_string(), None)),
        None => {
            let text = fs::read_to_string(dir.join(FILE)).ok()?;
            let http = published_http(&text)?;

            Some((http, published_user(&text)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn dir_with(name: &str, contents: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("gaff-discovery-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), contents).unwrap();
        dir
    }

    #[test]
    fn reads_the_published_http_url() {
        let dir = dir_with(
            "reads",
            "http http://127.0.0.1:4999\nws ws://127.0.0.1:4998\n",
        );
        let server = resolve(None, &dir).unwrap();

        assert_eq!(server.http, "http://127.0.0.1:4999");
        assert!(!server.reachable);
    }

    #[test]
    fn reads_the_published_user() {
        let alex = "0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11";
        let text = format!("http http://127.0.0.1:4999\nuser {alex}\n");

        assert_eq!(
            published_user(&text).map(|user| user.as_str().to_string()),
            Some(alex.to_string())
        );
        assert!(published_user("http http://127.0.0.1:4999\n").is_none());
        assert!(published_user("user not-a-uuid\n").is_none());
    }

    #[test]
    fn sees_a_listening_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let dir = dir_with("listens", &format!("http http://127.0.0.1:{port}\n"));

        assert!(resolve(None, &dir).unwrap().reachable);
    }

    #[test]
    fn the_override_wins_and_a_missing_file_is_none() {
        let dir = env::temp_dir().join("gaff-discovery-missing");
        fs::create_dir_all(&dir).unwrap();
        let _ = fs::remove_file(dir.join(FILE));

        assert!(resolve(None, &dir).is_none());
        assert_eq!(
            resolve(Some("http://example.test:1".into()), &dir)
                .unwrap()
                .http,
            "http://example.test:1"
        );
    }
}
