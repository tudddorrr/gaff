use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::support::{
    self, Server, answers, begin, box_of, click, eventually, press_label, runner, screen, settle,
    shows, temp_dir,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

const SERVER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server");
// The name a document holds until a person gives it one, stored by the server.
const UNNAMED: &str = "Untitled";

// A model that answers one tool call and one line of text. The flow runs the real agent against it.
struct Stub {
    child: Child,
}

impl Stub {
    fn spawn() -> (Self, String) {
        Self::spawn_with(&[])
    }

    fn spawn_delayed(delay_ms: u32) -> (Self, String) {
        Self::spawn_with(&[("STUB_DELAY", delay_ms.to_string())])
    }

    fn spawn_markdown(markdown: &str) -> (Self, String) {
        Self::spawn_with(&[("STUB_MARKDOWN", markdown.to_string())])
    }

    fn spawn_with(env: &[(&str, String)]) -> (Self, String) {
        let mut child = Command::new("node")
            .arg("test/stub-model.ts")
            .envs(env.iter().map(|(name, value)| (*name, value)))
            .current_dir(SERVER)
            .stdout(Stdio::piped())
            .spawn()
            .expect("node runs the stub model");
        let stdout = child.stdout.take().expect("the stub prints its url");
        let mut line = String::new();

        BufReader::new(stdout)
            .read_line(&mut line)
            .expect("the stub url");

        (Self { child }, line.trim().to_string())
    }
}

impl Drop for Stub {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn published(dir: &Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

// A server whose gateway is the stub, so a run calls it instead of the internet.
fn served(dir: &Path, url: &str) -> Server {
    Server::spawn_with(dir, &[("GAFF_MODEL_API", url.to_string())])
}

// The agent is set up once and kept, so the flow shows asking rather than typing a url.
fn set_up(base: &str) {
    sync::runtime().block_on(async {
        http::agent::create(
            base,
            &http::agent::Form {
                provider: "opencode-go",
                name: "You",
                model: "stub",
                effort: None,
                instructions: Some("Write a short block."),
                key: Some("sk-stub"),
            },
        )
        .await
        .expect("the agent settings");
    });
}

#[test]
fn the_chat_stands_only_beside_a_named_document() {
    shows("A document holds a room once it has a name, so the chat waits for the name.");

    let dir = temp_dir("no-document-no-chat");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    let empty = screen(&mut test);

    assert!(
        !empty.contains(text(Message::Chat).as_ref()),
        "the chat stands with no document open:\n{empty}"
    );
    assert!(
        !empty.contains(text(Message::Send).as_ref()),
        "the field to ask stands with no document open:\n{empty}"
    );

    click(&mut test, text(Message::NewDocument).as_ref());
    eventually(&mut test, "the new row", |screen| screen.contains(UNNAMED));
    settle(&mut test);

    let unnamed = screen(&mut test);

    assert!(
        !unnamed.contains(text(Message::Chat).as_ref()),
        "the chat stands beside a document with no name yet:\n{unnamed}"
    );

    test.write_text("Plan");
    test.press_key(Key::Enter);

    eventually(&mut test, "the chat beside the named document", |screen| {
        screen.contains(text(Message::NoAgentYet).as_ref())
    });

    drop(server);
}

#[test]
fn asking_the_agent_writes_a_block_into_the_document() {
    shows("Ask in the chat, and the answer arrives with a marked block in the document.");

    let dir = temp_dir("agent-ask");
    let (stub, url) = Stub::spawn();
    let server = served(&dir, &url);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    set_up(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });

    // The chat stands beside the document, and its field takes the keyboard on a press.
    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    test.write_text("Write the ticket into the document.");
    test.press_key(Key::Enter);

    eventually(&mut test, "the reply in the chat", |screen| {
        screen.contains("I wrote the block.")
    });
    eventually(&mut test, "the block in the rendered document", |screen| {
        screen.contains("Ticket ABC-1")
    });

    // The block's marker lines stay out of the way, and the room keeps them for the run that
    // finds its block again.
    settle(&mut test);

    let shown = eventually(&mut test, "the block in the pane", |screen| {
        screen.contains("Ticket ABC-1")
    });
    assert!(
        !shown.contains("<!-- agent"),
        "a marker line still shows: {shown}"
    );
    assert!(
        test.inner
            .state
            .blocks
            .iter()
            .any(|block| block.region.is_some()),
        "the block lost its region"
    );

    drop(stub);
    drop(server);
}

#[test]
fn an_image_in_the_document_takes_a_press_select_all_and_delete() {
    shows("An image block selects on a press, a drag and Cmd+A, and Delete removes it.");

    let dir = temp_dir("agent-image-delete");
    let (stub, url) = Stub::spawn_markdown(
        "![one](https://example.com/one.png)\n\n![two](https://example.com/two.png)",
    );
    let server = served(&dir, &url);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    set_up(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    test.write_text("Put the pictures in the document.");
    test.press_key(Key::Enter);

    eventually(&mut test, "the reply in the chat", |screen| {
        screen.contains("I wrote the block.")
    });

    eventually(&mut test, "the two images in the pane", |screen| {
        screen.contains("one") && screen.contains("two")
    });
    settle(&mut test);

    let ids: Vec<String> = test
        .inner
        .state
        .blocks
        .iter()
        .filter(|block| block.kind.name() == "image")
        .map(|block| block.id.clone())
        .collect();

    assert_eq!(ids.len(), 2, "the document did not take two images");

    let first = support::boxes_by_key(&mut test, &format!("read-{}", ids[0]))
        .into_iter()
        .next()
        .expect("the first image's link");
    let second = support::boxes_by_key(&mut test, &format!("read-{}", ids[1]))
        .into_iter()
        .next()
        .expect("the second image's link");
    let start = (first.0 + 4.0, first.1 + first.3 / 2.0);
    let end = (second.0 + second.2 - 4.0, second.1 + second.3 / 2.0);

    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);

    for step in 1..=4 {
        let along = f64::from(step) / 4.0;

        test.move_cursor((
            start.0 + (end.0 - start.0) * along,
            start.1 + (end.1 - start.1) * along,
        ));
        test.inner.frame(0.0);
    }

    test.release_cursor(end);
    settle(&mut test);

    let picked = test
        .inner
        .selected_text()
        .expect("a drag across the two images");

    assert!(
        picked.contains("one.png") && picked.contains("two.png"),
        "a drag across the images missed one: {picked:?}"
    );

    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    let embed = support::boxes_by_key(&mut test, &format!("embed-{}", ids[0]))
        .into_iter()
        .next()
        .expect("the first image box");
    let at = (embed.0 + embed.2 / 2.0, embed.1 + embed.3 / 2.0);

    test.click_cursor(at);
    settle(&mut test);

    assert!(
        test.inner
            .state
            .chosen
            .iter()
            .any(|piece| piece.block == ids[0]),
        "a press on the image did not select it"
    );

    test.press_key(Key::Delete);
    settle(&mut test);

    assert!(
        test.inner
            .state
            .blocks
            .iter()
            .all(|block| block.id != ids[0]),
        "the image the press selected stayed behind"
    );
    assert!(
        test.inner
            .state
            .blocks
            .iter()
            .any(|block| block.id == ids[1]),
        "deleting one image took the other with it"
    );

    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    test.inner.key(rune::KeyEvent {
        key: Key::Command('a'),
        mods: rune::Mods {
            cmd: true,
            ..Default::default()
        },
    });
    test.inner.frame(0.0);
    settle(&mut test);

    let whole = test
        .inner
        .selected_text()
        .expect("the page selected on the second image");

    assert!(
        whole.contains("https://example.com/two.png"),
        "select all missed the image: {whole:?}"
    );

    test.press_key(Key::Delete);
    settle(&mut test);

    assert!(
        support::markdown(&test.inner.state).is_empty(),
        "the image select all took stayed behind: {}",
        support::markdown(&test.inner.state)
    );
    assert_eq!(test.inner.state.blocks.len(), 1);
    assert_eq!(test.inner.state.blocks[0].kind.name(), "text");
    assert_eq!(test.inner.state.blocks[0].edit.text, "");

    drop(stub);
    drop(server);
}

#[test]
fn the_chat_mark_puts_the_column_away_and_brings_it_back() {
    shows(
        "The chat stands beside a named document until the bar's mark puts it away, and the mark brings it back.",
    );

    let dir = temp_dir("chat-toggle");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the chat beside the document", |screen| {
        screen.contains(text(Message::NoAgentYet).as_ref())
    });

    press_label(&mut test, text(Message::Chat).as_ref());

    let away = eventually(&mut test, "the chat to stand down", |screen| {
        !screen.contains(text(Message::NoAgentYet).as_ref())
    });
    assert!(!away.contains(text(Message::NoAgentYet).as_ref()), "{away}");

    press_label(&mut test, text(Message::Chat).as_ref());

    let back = eventually(&mut test, "the chat to come back", |screen| {
        screen.contains(text(Message::NoAgentYet).as_ref())
    });
    assert!(back.contains(text(Message::NoAgentYet).as_ref()), "{back}");

    drop(server);
}

#[test]
fn a_long_question_wraps_inside_the_chat_card() {
    shows("A question longer than the chat is wide wraps in the card instead of running off it.");

    let dir = temp_dir("chat-wrap");
    let (stub, url) = Stub::spawn();
    let server = served(&dir, &url);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    set_up(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });

    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    let question = "Write the ticket into the document and say what you changed \
        in the paragraph under it, in one line."
        .to_string();
    let resting = support::boxes_by_key(&mut test, "composer");
    let resting = resting.first().map_or(0.0, |rect| rect.3);

    test.write_text(&question);
    test.poll(Duration::from_millis(20), Duration::from_millis(300));
    let grown = support::boxes_by_key(&mut test, "composer");
    let grown = grown.first().map_or(0.0, |rect| rect.3);

    assert!(
        grown > resting + 16.0,
        "the composer grew from {resting} to {grown} for a long question"
    );

    test.press_key(Key::Enter);

    eventually(&mut test, "the question in the chat", |screen| {
        screen.contains("say what you changed")
    });

    let (_, _, height) = box_of(&mut test, &question).expect("the question");

    assert!(
        height > 40.0,
        "the question runs on one line out of the card, {height} tall"
    );

    drop(stub);
    drop(server);
}

#[test]
fn the_chat_says_what_the_agent_is_doing_while_it_works() {
    shows(
        "Ask, and a floating bar at the foot of the document says Thinking... while the agent works, a second ask sends nothing, then the bar clears when the reply lands.",
    );

    let dir = temp_dir("agent-progress");
    let (stub, url) = Stub::spawn_delayed(4000);
    let server = served(&dir, &url);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    set_up(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });

    let title_before = support::boxes_by_key(&mut test, "doc-title");

    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    test.write_text("Write the ticket into the document.");
    test.press_key(Key::Enter);

    // The stub holds its answer, so the run stands in its first step the whole while.
    eventually(&mut test, "the thinking step in the bottom bar", |screen| {
        screen.contains("Thinking")
    });
    // The bar floats at the foot of the document while the agent only thinks, and the title
    // stays where it stood rather than being pushed down.
    let bar = support::boxes_by_key(&mut test, "agent-bar");

    assert!(
        !bar.is_empty(),
        "the bottom bar is missing while the agent thinks"
    );
    assert!(
        bar[0].1 > 600.0,
        "the bar stands at {} instead of the foot",
        bar[0].1
    );
    assert_eq!(
        support::boxes_by_key(&mut test, "doc-title"),
        title_before,
        "the title moved when the bar came in"
    );

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    test.write_text("Second question.");
    test.press_key(Key::Enter);
    settle(&mut test);

    let held = screen(&mut test);
    assert!(
        held.contains("Second question."),
        "a second ask left the field while the run held the document:\n{held}"
    );

    eventually(&mut test, "the reply in the chat", |screen| {
        screen.contains("I wrote the block.")
    });

    // The bar slides back down after the agent leaves, then the step reads gone from the screen.
    test.poll(Duration::from_millis(20), Duration::from_millis(500));

    let done = screen(&mut test);
    assert!(
        !done.contains("Thinking"),
        "the thinking line stayed after the reply:\n{done}"
    );
    assert!(
        support::boxes_by_key(&mut test, "agent-bar").is_empty(),
        "the bottom bar stayed after the run ended"
    );

    // The wash holds a moment after the step, then fades out; wait long enough to show it.
    test.poll(Duration::from_millis(20), Duration::from_millis(1500));

    drop(stub);
    drop(server);
}

#[test]
fn the_chat_follows_the_newest_line() {
    shows(
        "A room longer than the card keeps its newest line in view, whether a person or the agent wrote it.",
    );

    let dir = temp_dir("chat-follow");
    let (stub, url) = Stub::spawn();
    let server = served(&dir, &url);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    set_up(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    // One question long enough to fill the card several times over.
    let question = "Write the ticket into the document, and say what you changed in the paragraph \
        under it, in one line. "
        .repeat(40);

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);
    test.write_text(&question);
    test.press_key(Key::Enter);

    eventually(&mut test, "the answer in the chat", |screen| {
        screen.contains("I wrote the block.")
    });
    settle(&mut test);

    let card = support::boxes_by_key(&mut test, "chat")
        .first()
        .copied()
        .expect("the chat card");
    let answer = box_of(&mut test, "I wrote the block.").expect("the answer's line");

    assert!(
        answer.1 + answer.2 <= card.1 + card.3,
        "the newest line stands at {} in a card that ends at {}",
        answer.1 + answer.2,
        card.1 + card.3
    );
    assert!(
        answer.1 >= card.1,
        "the newest line stands above the card, at {}",
        answer.1
    );

    drop(stub);
    drop(server);
}
