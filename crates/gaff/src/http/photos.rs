use std::sync::OnceLock;
use std::time::Duration;

use serde::Deserialize;

use super::{Error, check, client, send};

const MAX_FETCH: usize = 20 * 1024 * 1024;

static FETCH_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

// One client for photo fetches, with the longer timeout a slow image needs.
fn fetch_client() -> &'static reqwest::Client {
    FETCH_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("Gaff/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("a photo client")
    })
}

/// The stored file name of a local photo address, or none for anything that is not one.
pub fn local_file(url: &str) -> Option<&str> {
    let name = url.strip_prefix("/files/")?;
    let (id, extension) = name.rsplit_once('.')?;

    if id.len() != 36
        || !id.bytes().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
        || !matches!(extension, "png" | "jpg" | "gif" | "webp")
    {
        return None;
    }

    Some(name)
}

#[derive(Deserialize)]
struct Uploaded {
    file: FileAnswer,
}

#[derive(Deserialize)]
struct FileAnswer {
    url: String,
}

/// Uploads one photo's bytes to the local server and answers the address the block stores.
pub async fn upload(base: &str, mime: &str, bytes: Vec<u8>) -> Result<String, Error> {
    let request = client()
        .post(format!("{base}/files"))
        .header("content-type", mime)
        .body(bytes);
    let answer: Uploaded = send(request).await?;

    Ok(answer.file.url)
}

/// Removes an uploaded photo the local server holds.
pub async fn remove(base: &str, url: &str) -> Result<(), Error> {
    let name = local_file(url).ok_or(Error::Decode)?;
    let request = client().delete(format!("{base}/files/{name}"));

    check(request).await
}

/// Fetches a photo's bytes, whether it sits on the local server or behind a web address.
pub async fn fetch(url: &str) -> Result<Vec<u8>, Error> {
    let mut response = fetch_client()
        .get(url)
        .send()
        .await
        .map_err(|_| Error::Offline)?;

    if !response.status().is_success() {
        return Err(Error::Refused(String::new()));
    }

    if response
        .content_length()
        .is_some_and(|length| length as usize > MAX_FETCH)
    {
        return Err(Error::Refused(String::new()));
    }

    let mut bytes = Vec::new();

    while let Some(chunk) = response.chunk().await.map_err(|_| Error::Offline)? {
        if bytes.len().saturating_add(chunk.len()) > MAX_FETCH {
            return Err(Error::Refused(String::new()));
        }

        bytes.extend_from_slice(&chunk);
    }

    Ok(bytes)
}
