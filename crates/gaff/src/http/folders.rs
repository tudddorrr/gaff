use serde::{Deserialize, Serialize};

use super::{Error, check, client, patch, send};
use crate::ids::FolderId;

const PATH: &str = "/folders";

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: FolderId,
    pub parent_id: Option<FolderId>,
    pub name: String,
    pub position: f64,
}

#[derive(Deserialize)]
struct List {
    folders: Vec<Folder>,
}

#[derive(Deserialize)]
struct One {
    folder: Folder,
}

pub async fn list(base: &str) -> Result<Vec<Folder>, Error> {
    let answer: List = send(client().get(format!("{base}{PATH}"))).await?;

    Ok(answer.folders)
}

#[derive(Serialize)]
struct NewFolder<'a> {
    name: &'a str,
    #[serde(rename = "parentId", skip_serializing_if = "Option::is_none")]
    parent: Option<&'a FolderId>,
}

pub async fn create(base: &str, name: &str, parent: Option<&FolderId>) -> Result<Folder, Error> {
    let body = NewFolder { name, parent };
    let answer: One = send(client().post(format!("{base}{PATH}")).json(&body)).await?;

    Ok(answer.folder)
}

#[derive(Serialize)]
struct NewName<'a> {
    name: &'a str,
}

pub async fn rename(base: &str, id: &FolderId, name: &str) -> Result<Folder, Error> {
    let body = NewName { name };
    let answer: One = send(patch(base, PATH, id.as_str()).json(&body)).await?;

    Ok(answer.folder)
}

#[derive(Serialize)]
struct NewPlace {
    #[serde(rename = "parentId")]
    parent: Option<FolderId>,
    position: f64,
}

// One request moves a row and gives it its new place among its new siblings.
pub async fn place(
    base: &str,
    id: &FolderId,
    parent: Option<FolderId>,
    position: f64,
) -> Result<Folder, Error> {
    let body = NewPlace { parent, position };
    let answer: One = send(patch(base, PATH, id.as_str()).json(&body)).await?;

    Ok(answer.folder)
}

pub async fn delete(base: &str, id: &FolderId) -> Result<(), Error> {
    let request = client().delete(format!("{base}{PATH}/{}", id.as_str()));

    check(request).await
}
