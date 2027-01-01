pub mod agent;
pub mod connector;
pub mod documents;
pub mod folders;
pub mod photos;
pub mod users;

use std::fmt;
use std::sync::OnceLock;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;

pub use agent::{Agent, Model, Provider};
pub use connector::Connector;
pub use documents::{Document, Match};
pub use folders::Folder;
pub use users::Person;

pub const HEALTH: &str = "/health";
const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub enum Error {
    Offline,
    Refused(String),
    Decode,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Offline => f.write_str("the server does not answer"),
            Self::Refused(reason) => f.write_str(reason),
            Self::Decode => f.write_str("the server sent something unexpected"),
        }
    }
}

impl std::error::Error for Error {}

static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

// One client, so each call does not build a TLS backend.
fn client() -> &'static reqwest::Client {
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .expect("an http client")
    })
}

pub async fn health(base: &str) -> bool {
    match client().get(format!("{base}{HEALTH}")).send().await {
        Ok(response) => response.status().is_success(),
        Err(_) => false,
    }
}

#[derive(Deserialize)]
struct Refusal {
    error: Reason,
}

#[derive(Deserialize)]
struct Reason {
    code: String,
    #[serde(default)]
    params: Params,
}

#[derive(Default, Deserialize)]
struct Params {
    status: Option<String>,
    field: Option<String>,
    reconnect: Option<String>,
}

fn patch(base: &str, path: &str, id: &str) -> reqwest::RequestBuilder {
    client().patch(format!("{base}{path}/{id}"))
}

// A query value, so a key with a character that needs escaping still reaches the server whole.
pub(super) fn urlencode(value: &str) -> String {
    let mut out = String::new();

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }

    out
}

async fn send<T: DeserializeOwned>(request: reqwest::RequestBuilder) -> Result<T, Error> {
    let body = answer(request).await?;

    serde_json::from_str(&body).map_err(|_| Error::Decode)
}

async fn check(request: reqwest::RequestBuilder) -> Result<(), Error> {
    answer(request).await.map(|_| ())
}

async fn answer(request: reqwest::RequestBuilder) -> Result<String, Error> {
    let response = request.send().await.map_err(|_| Error::Offline)?;
    let status = response.status();
    let body = response.text().await.map_err(|_| Error::Offline)?;

    if !status.is_success() {
        return Err(refused(&body));
    }

    Ok(body)
}

fn refused(body: &str) -> Error {
    match serde_json::from_str::<Refusal>(body) {
        Ok(refusal) => Error::Refused(refusal.error.code),
        Err(_) => Error::Refused(String::new()),
    }
}
