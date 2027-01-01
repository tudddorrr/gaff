use rune::TextEdit;
use rune_kit::ComboboxState;

use crate::http::{Agent, Document, Model, Person, Provider};
use crate::ids::{AgentId, DocumentId, UserId};
use crate::screen::{Form, LiveBlock, Page, Screen, Status};
use crate::sync::{ChatEntry, Live, Peer};
use crate::text::Message;
use crate::ui::markdown::Block;

type Scene = (&'static str, fn(&mut Screen));

pub const SCENES: &[Scene] = &[
    ("offline", offline),
    ("workspace", workspace),
    ("settings", settings),
    ("agent-streaming", agent_streaming),
    ("agent-form", agent_form),
    ("quotes", quotes),
    ("dividers", dividers),
];

// ui::view shows the workspace only when a base exists, and no scene calls a server.
const BASE: &str = "local";
const PROVIDER: &str = "opencode-go";
const CONSOLE: &str = "https://opencode.ai/console";
const USER: &str = "0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11";
const AGENT: &str = "6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b";
const DOCUMENT: &str = "7c2b1e5d-8f3a-4b6c-9d0e-2f3a4b5c6d7e";
// Epoch milliseconds never reach u64::MAX, so the run stays live while the scene stands.
const LIVE_RUN_UNTIL: u64 = u64::MAX;

fn offline(s: &mut Screen) {
    // first_run may have started requests against a server published in the data directory.
    s.load.cancel();
    s.agent_load.cancel();
    s.model_load.cancel();
    s.connector_load.cancel();

    s.start.server = None;
    s.base = None;
    s.user = None;
    s.status = Status {
        address: None,
        detail: Some(Message::NotAvailable),
    };
    s.folders.clear();
    s.documents.clear();
    s.people.clear();
    s.agents.clear();
    s.providers.clear();
    s.models.clear();
    s.connectors.clear();
    s.services.clear();
    s.open = None;
    s.tabs.clear();
    s.chat.clear();
    s.peers.clear();
    s.settings = false;
    s.page = Page::default();
    s.form = None;
    s.confirm = None;
    s.notice = None;
    s.adding = false;
    s.edit = None;
    s.live = Live::Idle;
    s.draft = TextEdit::default();
    s.title = TextEdit::default();
}

fn workspace(s: &mut Screen) {
    offline(s);
    s.base = Some(BASE.to_string());
}

fn settings(s: &mut Screen) {
    workspace(s);
    s.settings = true;
    s.page = Page::Agents;
}

fn agent_streaming(s: &mut Screen) {
    workspace(s);

    let user: UserId = USER.parse().expect("a user id");
    let agent: AgentId = AGENT.parse().expect("an agent id");
    let document: DocumentId = DOCUMENT.parse().expect("a document id");

    s.user = Some(user.clone());
    s.people = vec![Person {
        id: user.clone(),
        display_name: "Alex".to_string(),
    }];
    s.providers = vec![Provider {
        id: PROVIDER.to_string(),
        name: "OpenCode Go".to_string(),
        console: CONSOLE.to_string(),
    }];
    s.agents = vec![Agent {
        id: agent,
        provider: PROVIDER.to_string(),
        name: "Bea".to_string(),
        instructions: None,
        model: "glm-5.3".to_string(),
        effort: None,
        has_key: true,
    }];
    s.documents = vec![Document {
        id: document.clone(),
        title: "Plan".to_string(),
        folder_id: None,
        position: 1.0,
    }];
    s.open = Some(document.clone());
    s.tabs = vec![document];
    s.title = TextEdit::new("Plan");
    s.blocks = vec![LiveBlock {
        id: "b0".to_string(),
        kind: Block::Text,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new("The agent is drafting this section."),
        region: None,
        owner: None,
        alt: None,
        width: None,
    }];
    s.chat = vec![ChatEntry {
        author: user,
        agent: false,
        text: "Draft the next section.".to_string(),
    }];
    s.peers = vec![Peer {
        name: "Bea".to_string(),
        agent: true,
        block: Some(0),
        progress: Some("insert_markdown".to_string()),
        status: None,
        place: None,
    }];
    s.run_until = Some(LIVE_RUN_UNTIL);
    s.live = Live::Open;
}

fn agent_form(s: &mut Screen) {
    settings(s);

    s.providers = vec![Provider {
        id: PROVIDER.to_string(),
        name: "OpenCode Go".to_string(),
        console: CONSOLE.to_string(),
    }];
    s.models = vec![Model {
        id: "glm-5.3".to_string(),
        name: "GLM-5.3".to_string(),
        efforts: vec!["low".to_string(), "high".to_string()],
    }];
    s.form = Some(Form {
        id: None,
        provider: PROVIDER.to_string(),
        name: TextEdit::default(),
        instructions: TextEdit::default(),
        model: "glm-5.3".to_string(),
        effort: String::new(),
        key: TextEdit::default(),
        reveal: true,
        result: None,
        checking: false,
        model_pick: ComboboxState::default(),
        effort_open: false,
    });
}

fn quotes(s: &mut Screen) {
    workspace(s);

    let user: UserId = USER.parse().expect("a user id");
    let document: DocumentId = DOCUMENT.parse().expect("a document id");
    let block = |id: &str, kind: Block, text: &str| LiveBlock {
        id: id.to_string(),
        kind,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(text),
        region: None,
        owner: None,
        alt: None,
        width: None,
    };

    s.user = Some(user);
    s.documents = vec![Document {
        id: document.clone(),
        title: "Styling".to_string(),
        folder_id: None,
        position: 1.0,
    }];
    s.open = Some(document.clone());
    s.tabs = vec![document.clone()];
    s.focused_block = None;
    s.pending_focus = None;
    s.follow_title();
    s.blocks = vec![
        block("b1", Block::Heading(2), "Quoting"),
        block(
            "b2",
            Block::Quote,
            "A blockquote with a trailing attribution.\n\n> And a nested quote inside it.\n\n— Somebody",
        ),
    ];
    s.notice = None;
}

fn dividers(s: &mut Screen) {
    workspace(s);

    let user: UserId = USER.parse().expect("a user id");
    let document: DocumentId = DOCUMENT.parse().expect("a document id");
    let block = |id: &str, kind: Block, text: &str| LiveBlock {
        id: id.to_string(),
        kind,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(text),
        region: None,
        owner: None,
        alt: None,
        width: None,
    };

    s.user = Some(user);
    s.documents = vec![Document {
        id: document.clone(),
        title: "Positioning".to_string(),
        folder_id: None,
        position: 1.0,
    }];
    s.open = Some(document.clone());
    s.tabs = vec![document.clone()];
    s.focused_block = None;
    s.pending_focus = None;
    s.follow_title();
    s.blocks = vec![
        block(
            "b1",
            Block::Text,
            "Documents live on the device until a person shares them.",
        ),
        block("b2", Block::Divider, ""),
        block(
            "b3",
            Block::Text,
            "The agent reads the document in front of you and spends your key.",
        ),
        block("b4", Block::Divider, ""),
        block(
            "b5",
            Block::Text,
            "Everything leaves the device only when you share a document.",
        ),
    ];
    s.notice = None;
}

#[cfg(test)]
mod tests;
