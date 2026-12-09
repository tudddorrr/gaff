use serde::Deserialize;

use super::{Error, client, send};
use crate::ids::UserId;

const PATH: &str = "/users";

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: UserId,
    pub display_name: String,
}

#[derive(Deserialize)]
struct List {
    users: Vec<Person>,
}

// A chat line names its writer, so the window asks who the writers are.
pub async fn list(base: &str) -> Result<Vec<Person>, Error> {
    let answer: List = send(client().get(format!("{base}{PATH}"))).await?;

    Ok(answer.users)
}
