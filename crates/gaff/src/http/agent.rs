use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{Error, check, client, patch, send};
use crate::ids::AgentId;

const PATH: &str = "/agents";
// A check waits out the server's own patience with the gateway, so its answer is never lost.
const PATIENCE: Duration = Duration::from_secs(15);

/// One agent on the device. The key never comes back from the server, only whether one is stored.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: AgentId,
    pub provider: String,
    pub name: String,
    pub instructions: Option<String>,
    pub model: String,
    pub effort: Option<String>,
    pub has_key: bool,
}

/// A subscription an agent is added under. Every agent under it calls the same gateway.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    pub id: String,
    pub name: String,
    /// The page a person signs in on to make a key.
    pub console: String,
}

/// One model the subscription offers, with the efforts it reasons at.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub id: String,
    pub name: String,
    pub efforts: Vec<String>,
}

/// The agents a device holds, and the subscriptions they hang under.
pub struct Listed {
    pub agents: Vec<Agent>,
    pub providers: Vec<Provider>,
}

#[derive(Deserialize)]
struct List {
    agents: Vec<Agent>,
    providers: Vec<Provider>,
}

#[derive(Deserialize)]
struct One {
    agent: Agent,
}

#[derive(Deserialize)]
struct Key {
    key: String,
}

#[derive(Deserialize)]
struct Catalog {
    models: Vec<Model>,
}

/// What a check answered: the gateway took the model and the key, refused them, or nothing answered.
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    Ok,
    Refused { status: String },
    Unreachable,
}

pub async fn list(base: &str) -> Result<Listed, Error> {
    let answer: List = send(client().get(format!("{base}{PATH}"))).await?;

    Ok(Listed {
        agents: answer.agents,
        providers: answer.providers,
    })
}

/// One agent as the form sends it. An empty key keeps the stored one, so the box can open blank.
#[derive(Serialize)]
pub struct Form<'a> {
    pub provider: &'a str,
    pub name: &'a str,
    pub model: &'a str,
    pub effort: Option<&'a str>,
    pub instructions: Option<&'a str>,
    pub key: Option<&'a str>,
}

pub async fn create(base: &str, form: &Form<'_>) -> Result<Agent, Error> {
    let answer: One = send(client().post(format!("{base}{PATH}")).json(form)).await?;

    Ok(answer.agent)
}

pub async fn save(base: &str, id: &AgentId, form: &Form<'_>) -> Result<Agent, Error> {
    let answer: One = send(patch(base, PATH, id.as_str()).json(form)).await?;

    Ok(answer.agent)
}

pub async fn remove(base: &str, id: &AgentId) -> Result<(), Error> {
    check(client().delete(format!("{base}{PATH}/{}", id.as_str()))).await
}

// The key as the device stores it, for the form that masks, reveals and replaces it.
pub async fn device_key(base: &str, id: &AgentId) -> Result<String, Error> {
    let answer: Key = send(client().get(format!("{base}{PATH}/{}/key", id.as_str()))).await?;

    Ok(answer.key)
}

// Read when a form opens, so the window never waits on a catalog it does not show.
pub async fn models(base: &str, provider: &str) -> Result<Vec<Model>, Error> {
    let answer: Catalog =
        send(client().get(format!("{base}/agent-models?provider={provider}"))).await?;

    Ok(answer.models)
}

#[derive(Serialize)]
struct Attempt<'a> {
    // The agent this form already saved, whose key a blank box stands for.
    id: Option<&'a str>,
    provider: &'a str,
    model: &'a str,
    key: Option<&'a str>,
}

// Asks the gateway whether the model and key answer, before anything is saved.
pub async fn test(
    base: &str,
    id: Option<&AgentId>,
    provider: &str,
    model: &str,
    key: Option<&str>,
) -> Check {
    let body = Attempt {
        id: id.map(AgentId::as_str),
        provider,
        model,
        key,
    };
    // The gateway may take a while to send one token, so the check waits longer than a page
    // request does.
    let request = client()
        .post(format!("{base}/agent-check"))
        .timeout(PATIENCE)
        .json(&body);

    match request.send().await {
        Err(_) => Check::Unreachable,
        Ok(response) if response.status().is_success() => {
            read(&response.text().await.unwrap_or_default())
        }
        Ok(_) => Check::Unreachable,
    }
}

// What the gateway answered, as the server wrapped it. A body that fits none of the three is a
// check that never got an answer.
fn read(raw: &str) -> Check {
    match serde_json::from_str::<Answer>(raw) {
        Ok(Answer {
            result: Answered::Refused { refused },
        }) => Check::Refused {
            status: refused.status,
        },
        Ok(Answer {
            result: Answered::Ok { .. },
        }) => Check::Ok,
        _ => Check::Unreachable,
    }
}

// The server wraps what the gateway answered, so the client parses the wrapper and not the shape.
#[derive(Deserialize)]
struct Answer {
    result: Answered,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Answered {
    Ok {
        #[allow(dead_code)]
        ok: bool,
    },
    Refused {
        refused: Refusal,
    },
    Unreachable {
        #[allow(dead_code)]
        unreachable: bool,
    },
}

#[derive(Deserialize)]
struct Refusal {
    status: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_reads_off_the_wire() {
        let raw = r#"{"id":"0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11","provider":"opencode-go","name":"Scribe","instructions":null,"model":"glm-5.3","effort":"high","hasKey":true}"#;
        let agent: Agent = serde_json::from_str(raw).unwrap();

        assert_eq!(agent.name, "Scribe");
        assert_eq!(agent.model, "glm-5.3");
        assert_eq!(agent.effort.as_deref(), Some("high"));
        assert!(agent.has_key);
    }

    #[test]
    fn a_model_a_form_offers() {
        let raw = r#"{"models":[{"id":"glm-5.3","name":"GLM-5.3","efforts":["low","high"]}]}"#;
        let catalog: Catalog = serde_json::from_str(raw).unwrap();

        assert_eq!(catalog.models[0].name, "GLM-5.3");
        assert_eq!(catalog.models[0].efforts, ["low", "high"]);
    }

    // The three results a check can have, as the server wraps them, so the form words each one.
    #[test]
    fn a_check_reads_the_result_the_server_wraps() {
        assert_eq!(read(r#"{"result":{"ok":true}}"#), Check::Ok);
        assert_eq!(
            read(r#"{"result":{"refused":{"status":"401"}}}"#),
            Check::Refused {
                status: "401".to_string()
            }
        );
        assert_eq!(
            read(r#"{"result":{"unreachable":true}}"#),
            Check::Unreachable
        );
        // A body that wraps nothing counts as nothing, never as a yes.
        assert_eq!(read(r#"{"ok":true}"#), Check::Unreachable);
        assert_eq!(read(""), Check::Unreachable);
    }
}
