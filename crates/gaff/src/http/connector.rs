use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Error, check, client, patch, send};
use crate::ids::ConnectorId;

const PATH: &str = "/connectors";

/// The service a connector reaches. A service this build does not know decodes as `Other`.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Trello,
    #[serde(other)]
    Other,
}

impl Source {
    /// The id the server names the service by, which is also what its mark answers to.
    pub fn as_str(&self) -> &'static str {
        match self {
            Source::Trello => "trello",
            Source::Other => "",
        }
    }
}

/// One box a service asks a person to fill.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Field {
    /// The key this box's value sits under.
    pub name: String,
    /// The box's own name, for a screen reader. The step over it says what it is.
    pub label: String,
    /// A secret reads as dots until a person asks to see it.
    pub secret: bool,
}

/// One step of the dialog: a numbered heading, a sentence, a link, and the box it fills.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Step {
    pub title: String,
    /// The field this step fills, by name. A step without one only says and links.
    pub field: Option<String>,
    pub body: Option<String>,
    pub link: Option<Link>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Link {
    pub label: String,
    /// A template, with `{field}` standing for a box's value.
    pub href: String,
}

/// A link a service hands a value out at, with the boxes filled in. `None` when a box it names
/// still stands empty, so the dialog never opens a page that cannot work.
pub fn fill_link(template: &str, values: &BTreeMap<String, String>) -> Option<String> {
    let mut url = template.to_string();

    for (name, value) in values {
        let slot = format!("{{{name}}}");

        if url.contains(&slot) {
            if value.trim().is_empty() {
                return None;
            }

            url = url.replace(&slot, &urlencode(value.trim()));
        }
    }

    Some(url)
}

// A query value, so a key with a character that needs escaping still reaches the page whole.
fn urlencode(value: &str) -> String {
    let mut out = String::new();

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }

    out
}

/// A service, and the boxes its dialog holds. The page draws a group and a dialog per service the
/// server names, so a second service needs no page code.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Service {
    pub id: Source,
    pub label: String,
    pub fields: Vec<Field>,
    pub steps: Vec<Step>,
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

/// What a check answered. A refusal names the status, and the box the service turned down when it
/// says which, so the dialog can stand its line under that box.
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    Ok,
    Refused {
        status: String,
        field: Option<String>,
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

/// Asks the service whether the boxes answer, before the row is saved.
pub async fn test(base: &str, id: &ConnectorId, values: &BTreeMap<String, String>) -> Check {
    let request = client()
        .post(format!("{base}{PATH}/{}/check", id.as_str()))
        .json(&Attempt { values });

    match request.send().await {
        Err(_) => Check::Unreachable,
        Ok(response) if response.status().is_success() => Check::Ok,
        Ok(response) => {
            let (status, field) = refusal(&response.text().await.unwrap_or_default());

            Check::Refused { status, field }
        }
    }
}

// The refusal carries the status the service answered and the box it named, which the dialog
// repeats under that box.
fn refusal(body: &str) -> (String, Option<String>) {
    let Ok(answer) = serde_json::from_str::<Refusal>(body) else {
        return (String::new(), None);
    };

    let field = answer.error.params.field.filter(|name| !name.is_empty());

    (answer.error.params.status.unwrap_or_default(), field)
}

#[derive(Deserialize)]
struct Refusal {
    error: Reason,
}

#[derive(Deserialize)]
struct Reason {
    #[serde(default)]
    params: Params,
}

#[derive(Default, Deserialize)]
struct Params {
    status: Option<String>,
    field: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connector_reads_off_the_wire() {
        let raw = r#"{"id":"0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11","name":"Work","source":"trello","values":{"key":"k","token":"t"}}"#;
        let connector: Connector = serde_json::from_str(raw).unwrap();

        assert_eq!(connector.name, "Work");
        assert_eq!(connector.source, Source::Trello);
        assert_eq!(connector.values.get("key").map(String::as_str), Some("k"));
        assert_eq!(connector.values.get("token").map(String::as_str), Some("t"));
    }

    // A service this build does not know decodes as `Other`, so one such row never hides the rest.
    #[test]
    fn a_service_this_build_does_not_know_decodes_as_other() {
        let raw = r#"[{"id":"0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11","name":"Work","source":"jira","values":{}},{"id":"6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b","name":"Side","source":"trello","values":{}}]"#;
        let rows: Vec<Connector> = serde_json::from_str(raw).unwrap();

        assert_eq!(rows[0].source, Source::Other);
        assert_eq!(rows[1].source, Source::Trello);
    }

    #[test]
    fn a_link_takes_the_boxes_it_names() {
        let template = "https://trello.com/1/authorize?key={key}&scope=read";
        let held = BTreeMap::from([("key".to_string(), "abc 123".to_string())]);

        assert_eq!(
            fill_link(template, &held).as_deref(),
            Some("https://trello.com/1/authorize?key=abc%20123&scope=read")
        );

        let empty = BTreeMap::from([("key".to_string(), " ".to_string())]);

        assert_eq!(fill_link(template, &empty), None);
    }

    #[test]
    fn a_refusal_carries_the_status_and_the_box_it_names() {
        let body = r#"{"error":{"code":"connector_refused","params":{"status":"401","field":"key"}},"message":"x"}"#;

        assert_eq!(refusal(body), ("401".to_string(), Some("key".to_string())));
        assert_eq!(refusal("not json"), (String::new(), None));
    }
}
