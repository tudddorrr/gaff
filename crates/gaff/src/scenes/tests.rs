use std::fs;
use std::path::PathBuf;

use rune::{Env, Runtime};

use crate::scenes::SCENES;
use crate::screen::Screen;
use crate::startup::Start;
use crate::text::{Message, text};
use crate::ui;

const SIZE: (f32, f32) = (1280., 720.);

const EXPECTED: &[(&str, &[Message])] = &[
    ("offline", &[Message::NotAvailable]),
    (
        "workspace",
        &[Message::NewFolder, Message::NewDocument, Message::EmptyList],
    ),
    (
        "settings",
        &[
            Message::Settings,
            Message::Agents,
            Message::Connectors,
            Message::NoAgentsYet,
            Message::AddAgent,
        ],
    ),
    (
        "agent-streaming",
        &[
            Message::Chat,
            Message::AgentWritingBlock,
            Message::AskPlaceholder,
        ],
    ),
    (
        "agent-form",
        &[
            Message::Name,
            Message::Model,
            Message::ApiKey,
            Message::Instructions,
            Message::Save,
            Message::Check,
            Message::Cancel,
        ],
    ),
    ("quotes", &[Message::Chat, Message::NoAgentYet]),
    (
        "dividers",
        &[Message::Chat, Message::NoAgentYet, Message::Divider],
    ),
];

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gaff-scene-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch dir");

    dir
}

fn shown(rt: &Runtime<Screen>) -> String {
    rt.elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .flat_map(|info| [info.text, info.label, info.accessible_name])
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
}

fn expected(name: &str) -> Option<&'static [Message]> {
    EXPECTED
        .iter()
        .find(|(scene, _)| *scene == name)
        .map(|(_, words)| *words)
}

#[test]
fn every_scene_renders_its_state() {
    let mut failures: Vec<String> = Vec::new();

    for (name, apply) in SCENES {
        let dir = scratch(name);
        let start = Start {
            server: None,
            user: None,
            data_dir: dir.clone(),
        };
        let mut rt = ui::app(start).headless_runtime(SIZE, Env::new(true, 1.0));
        apply(&mut rt.state);
        rt.frame(0.0);
        rt.frame(0.4);

        let seen = shown(&rt);

        match expected(name) {
            None => failures.push(format!("{name} has no expectation")),
            Some(words) => {
                let missing: Vec<String> = words
                    .iter()
                    .map(|message| text(message.clone()).into_owned())
                    .filter(|word| !seen.contains(word))
                    .collect();

                if !missing.is_empty() {
                    failures.push(format!(
                        "{name} lacks the words {missing:?}. The screen reads:\n{seen}"
                    ));
                }
            }
        }

        drop(rt);
        let _ = fs::remove_dir_all(&dir);
    }

    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
