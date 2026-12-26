use serde::{Deserialize, Serialize};

use super::{Error, check, client, patch, send, urlencode};
use crate::ids::{DocumentId, FolderId};

const PATH: &str = "/documents";

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: DocumentId,
    pub title: String,
    pub folder_id: Option<FolderId>,
    pub position: f64,
}

#[derive(Deserialize)]
struct List {
    documents: Vec<Document>,
}

#[derive(Deserialize)]
struct One {
    document: Document,
}

/// The first line in a document's body that holds the query, and the block kind it sits in.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub document_id: DocumentId,
    pub block_id: Option<String>,
    pub kind: String,
    pub line: String,
}

#[derive(Deserialize)]
struct Matches {
    matches: Vec<Match>,
}

pub async fn list(base: &str) -> Result<Vec<Document>, Error> {
    let answer: List = send(client().get(format!("{base}{PATH}"))).await?;

    Ok(answer.documents)
}

pub async fn search(base: &str, query: &str) -> Result<Vec<Match>, Error> {
    let path = format!("{base}{PATH}/search?q={}", urlencode(query));
    let answer: Matches = send(client().get(path)).await?;

    Ok(answer.matches)
}

#[derive(Serialize)]
struct NewDocument<'a> {
    title: &'a str,
    #[serde(rename = "folderId", skip_serializing_if = "Option::is_none")]
    folder: Option<&'a FolderId>,
}

pub async fn create(base: &str, title: &str, folder: Option<&FolderId>) -> Result<Document, Error> {
    let body = NewDocument { title, folder };
    let answer: One = send(client().post(format!("{base}{PATH}")).json(&body)).await?;

    Ok(answer.document)
}

#[derive(Serialize)]
struct NewTitle<'a> {
    title: &'a str,
}

pub async fn rename(base: &str, id: &DocumentId, title: &str) -> Result<Document, Error> {
    let body = NewTitle { title };
    let answer: One = send(patch(base, PATH, id.as_str()).json(&body)).await?;

    Ok(answer.document)
}

#[derive(Serialize)]
struct NewPlace {
    #[serde(rename = "folderId")]
    folder: Option<FolderId>,
    position: f64,
}

pub async fn place(
    base: &str,
    id: &DocumentId,
    folder: Option<FolderId>,
    position: f64,
) -> Result<Document, Error> {
    let body = NewPlace { folder, position };
    let answer: One = send(patch(base, PATH, id.as_str()).json(&body)).await?;

    Ok(answer.document)
}

#[derive(Serialize)]
struct NewMessage<'a> {
    text: &'a str,
}

/// Asks the room's agent. The answer arrives in the chat, not in this reply.
pub async fn ask(base: &str, id: &DocumentId, text: &str) -> Result<(), Error> {
    let body = NewMessage { text };
    let request = client()
        .post(format!("{base}{PATH}/{}/messages", id.as_str()))
        .json(&body);

    check(request).await
}

pub async fn delete(base: &str, id: &DocumentId) -> Result<(), Error> {
    let request = client().delete(format!("{base}{PATH}/{}", id.as_str()));

    check(request).await
}
