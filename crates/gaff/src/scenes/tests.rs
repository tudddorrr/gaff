use std::fs;
use std::path::PathBuf;

use rune::{Env, Runtime};

use crate::scenes::SCENES;
use crate::screen::Screen;
use crate::startup::Start;
use crate::text::{Message, text};
use crate::ui;

const SIZE: (f32, f32) = (1280., 720.);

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

fn expectations(name: &str) -> (Vec<String>, &'static [&'static str]) {
    match name {
        "offline" => (vec![text(Message::NotAvailable).into_owned()], &["offline"]),
        "workspace" => (
            vec![
                text(Message::EmptyList).into_owned(),
                text(Message::NewDocument).into_owned(),
            ],
            &["workspace", "sidebar", "pane"],
        ),
        "settings" => (
            vec![
                text(Message::Agents).into_owned(),
                text(Message::Connectors).into_owned(),
                text(Message::NoAgentsYet).into_owned(),
                text(Message::AddAgent).into_owned(),
            ],
            &["settings"],
        ),
        "agent-streaming" => (
            vec![
                text(Message::Chat).into_owned(),
                text(Message::AgentWritingBlock).into_owned(),
                text(Message::AskPlaceholder).into_owned(),
            ],
            &["workspace", "pane", "chat", "agent-bar"],
        ),
        "agent-form" => (
            vec![
                text(Message::Name).into_owned(),
                text(Message::Model).into_owned(),
                text(Message::ApiKey).into_owned(),
                text(Message::Save).into_owned(),
            ],
            &["settings", "agent-form"],
        ),
        _ => panic!("scene {name} has no expectation"),
    }
}

#[test]
fn every_scene_renders_its_state() {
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
        let (words, keys) = expectations(name);

        for word in words {
            assert!(
                seen.contains(&word),
                "{name} lacks the words {word:?}. The screen reads:\n{seen}"
            );
        }

        for key in keys {
            assert!(rt.find(key).is_some(), "{name} lacks the element {key}");
        }

        drop(rt);
        let _ = fs::remove_dir_all(&dir);
    }
}
