use serde::{Deserialize, Serialize};

use super::{Error, client, send};

const PATH: &str = "/agent-profile";

/// What the device holds for its agent. The key never comes back from the server.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub display_name: String,
    pub instructions: Option<String>,
    pub model: String,
    pub base_url: Option<String>,
    pub has_key: bool,
}

#[derive(Deserialize)]
struct One {
    profile: Profile,
}

#[derive(Deserialize)]
struct Key {
    key: String,
}

// The key as the device stores it, for the page that masks, reveals and replaces it.
pub async fn device_key(base: &str) -> Result<String, Error> {
    let answer: Key = send(client().get(format!("{base}{PATH}/key"))).await?;

    Ok(answer.key)
}

pub async fn get(base: &str) -> Result<Profile, Error> {
    let answer: One = send(client().get(format!("{base}{PATH}"))).await?;

    Ok(answer.profile)
}

#[derive(Serialize)]
struct Change<'a> {
    #[serde(rename = "displayName")]
    display_name: &'a str,
    instructions: Option<&'a str>,
    model: &'a str,
    #[serde(rename = "baseUrl")]
    base_url: Option<&'a str>,
    // An empty key keeps the stored one, so the field can open blank.
    key: Option<&'a str>,
}

pub async fn save(
    base: &str,
    display_name: &str,
    instructions: Option<&str>,
    model: &str,
    base_url: Option<&str>,
    key: Option<&str>,
) -> Result<Profile, Error> {
    let body = Change {
        display_name,
        instructions,
        model,
        base_url,
        key,
    };
    let answer: One = send(client().patch(format!("{base}{PATH}")).json(&body)).await?;

    Ok(answer.profile)
}
