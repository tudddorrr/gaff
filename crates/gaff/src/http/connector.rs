use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Error, Refusal, check, client, patch, send};
use crate::ids::ConnectorId;

const PATH: &str = "/connectors";

/// The service a connector reaches. A service this build does not know decodes as `Other`.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Trello,
    Mcp,
    #[serde(other)]
    Other,
}

impl Source {
    /// The id the server names the service by, which is also what its mark answers to.
    pub fn as_str(&self) -> &'static str {
        match self {
            Source::Trello => "trello",
            Source::Mcp => "mcp",
            Source::Other => "",
        }
    }
}

/// One box a service asks a person to fill.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Field {
    /// The key this box's value sits under.
    pub name: String,
    /// The box's own name, for a screen reader.
    pub label: String,
    /// A secret reads as dots until a person asks to see it.
    pub secret: bool,
    /// The example the box shows while it stands empty, or empty when it shows none.
    #[serde(default)]
    pub placeholder: String,
}

/// A service, and the boxes its dialog holds. The page draws a group and a dialog per service the
/// server names, so a second service needs no page code.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Service {
    pub id: Source,
    pub label: String,
    /// The example the name box shows while it stands empty.
    pub placeholder: String,
    pub fields: Vec<Field>,
}

/// One account on one service. The values are the boxes its dialog filled.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Connector {
    pub id: ConnectorId,
    pub source: Source,
    pub name: String,
    pub values: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct List {
    connectors: Vec<Connector>,
    services: Vec<Service>,
}

#[derive(Deserialize)]
struct One {
    connector: Connector,
}

/// What a check answered. A row that answers says whether its reads can be cited; one that does
/// not says what the server needs, and a refusal names the status and the box it turned down.
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    /// The row answers.
    Ok,
    /// The server wants a browser sign-in, which the dialog's Connect starts.
    SignIn,
    /// The server wants a token, riding in the header this names.
    Token {
        header: String,
    },
    Refused {
        status: String,
        field: Option<String>,
        /// The sign-in the row held has expired, so Connect has to run again.
        reconnect: bool,
    },
    Unreachable,
}

pub async fn list(base: &str) -> Result<(Vec<Connector>, Vec<Service>), Error> {
    let answer: List = send(client().get(format!("{base}{PATH}"))).await?;

    Ok((answer.connectors, answer.services))
}

#[derive(Serialize)]
struct NewConnector {
    source: Source,
}

/// A row lands unnamed and with every box empty, so its dialog opens on blanks.
pub async fn create(base: &str, source: Source) -> Result<Connector, Error> {
    let body = NewConnector { source };
    let answer: One = send(client().post(format!("{base}{PATH}")).json(&body)).await?;

    Ok(answer.connector)
}

#[derive(Serialize)]
struct Change<'a> {
    name: &'a str,
    values: &'a BTreeMap<String, String>,
}

pub async fn save(
    base: &str,
    id: &ConnectorId,
    name: &str,
    values: &BTreeMap<String, String>,
) -> Result<Connector, Error> {
    let body = Change { name, values };
    let answer: One = send(patch(base, PATH, id.as_str()).json(&body)).await?;

    Ok(answer.connector)
}

pub async fn remove(base: &str, id: &ConnectorId) -> Result<(), Error> {
    check(client().delete(format!("{base}{PATH}/{}", id.as_str()))).await
}

#[derive(Serialize)]
struct Attempt<'a> {
    values: &'a BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Answered {
    connected: bool,
    auth: String,
    #[serde(default)]
    header: String,
}

/// Asks the service whether the boxes answer, before the row is saved.
pub async fn test(base: &str, id: &ConnectorId, values: &BTreeMap<String, String>) -> Check {
    let request = client()
        .post(format!("{base}{PATH}/{}/check", id.as_str()))
        .json(&Attempt { values });

    match request.send().await {
        Err(_) => Check::Unreachable,
        Ok(response) if response.status().is_success() => {
            let body = response.text().await.unwrap_or_default();

            match serde_json::from_str::<Answered>(&body) {
                Ok(answer) if answer.connected => Check::Ok,
                Ok(answer) if answer.auth == "oauth" => Check::SignIn,
                Ok(answer) => Check::Token {
                    header: answer.header,
                },
                Err(_) => Check::Unreachable,
            }
        }
        Ok(response) => {
            let answer = refusal(&response.text().await.unwrap_or_default());

            // A server that never answered reads as silence, unless the refusal names the box
            // that was wrong.
            match &answer {
                Check::Refused { status, field, .. } if status == "0" && field.is_none() => {
                    Check::Unreachable
                }
                _ => answer,
            }
        }
    }
}

/// Starts a browser sign-in for the row, and answers the url the browser goes to.
pub async fn authorize(
    base: &str,
    id: &ConnectorId,
    values: &BTreeMap<String, String>,
) -> Result<String, Error> {
    let answer: SignIn = send(
        client()
            .post(format!("{base}{PATH}/{}/authorize", id.as_str()))
            .json(&Attempt { values }),
    )
    .await?;

    Ok(answer.url)
}

#[derive(Deserialize)]
struct SignIn {
    url: String,
}

// The refusal carries the status the service answered and the box it named, which the dialog
// repeats under that box.
fn refusal(body: &str) -> Check {
    let Ok(answer) = serde_json::from_str::<Refusal>(body) else {
        return Check::Unreachable;
    };

    let field = answer.error.params.field.filter(|name| !name.is_empty());
    let status = answer.error.params.status.unwrap_or_default();

    Check::Refused {
        status,
        field,
        reconnect: answer.error.params.reconnect.unwrap_or_default() == "true",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connector_reads_off_the_wire() {
        let raw = r#"{"id":"0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11","name":"Work","source":"trello","values":{"url":"https://mcp.trello.com/v1"}}"#;
        let connector: Connector = serde_json::from_str(raw).unwrap();

        assert_eq!(connector.name, "Work");
        assert_eq!(connector.source, Source::Trello);
        assert_eq!(
            connector.values.get("url").map(String::as_str),
            Some("https://mcp.trello.com/v1")
        );
    }

    // A service this build does not know decodes as `Other`, so one such row never hides the rest.
    #[test]
    fn a_service_this_build_does_not_know_decodes_as_other() {
        let raw = r#"[{"id":"0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11","name":"Work","source":"jira","values":{}},{"id":"6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b","name":"Side","source":"mcp","values":{}}]"#;
        let rows: Vec<Connector> = serde_json::from_str(raw).unwrap();

        assert_eq!(rows[0].source, Source::Other);
        assert_eq!(rows[1].source, Source::Mcp);
    }

    #[test]
    fn a_refusal_carries_the_status_the_box_it_names_and_an_expired_sign_in() {
        let body = r#"{"error":{"code":"connector_refused","params":{"status":"401","field":"token"}},"message":"x"}"#;

        assert_eq!(
            refusal(body),
            Check::Refused {
                status: "401".to_string(),
                field: Some("token".to_string()),
                reconnect: false,
            }
        );

        let expired = r#"{"error":{"code":"connector_refused","params":{"status":"401","reconnect":"true"}}}"#;

        assert_eq!(
            refusal(expired),
            Check::Refused {
                status: "401".to_string(),
                field: None,
                reconnect: true,
            }
        );
        assert_eq!(refusal("not json"), Check::Unreachable);
    }
}
