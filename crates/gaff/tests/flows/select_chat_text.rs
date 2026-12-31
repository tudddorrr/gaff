use crate::support::{
    self, Server, Stub, begin, eventually, press_keys, press_label, published, runner,
    set_up_agent, settle, shows, temp_dir,
};
use gaff::http;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

const QUESTION: &str = "Write the ticket into the document.";
const REPLY: &str = "I wrote the block.";

// A chat holding one question and the agent's reply, with the clipboard a copy lands on.
fn asked(
    name: &str,
) -> (
    Server,
    Stub,
    support::Window,
    rune::clipboard::MemoryClipboard,
) {
    let dir = temp_dir(name);
    let stub = Stub::spawn("test/stub-model.ts", &[]);
    let server = Server::spawn_with(&dir, &[("GAFF_MODEL_API", stub.url.clone())]);
    let (base, user) = published(&dir);

    set_up_agent(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));
    let clipboard = rune::clipboard::memory();

    test.inner.use_clipboard(&clipboard);
    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });
    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    test.write_text(QUESTION);
    test.press_key(Key::Enter);

    eventually(&mut test, "the reply in the chat", |screen| {
        screen.contains(REPLY)
    });
    settle(&mut test);

    (server, stub, test, clipboard)
}

fn message_box(test: &mut support::Window, words: &str) -> [f32; 4] {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .find(|info| !info.exiting && info.text.as_deref() == Some(words))
        .map(|info| info.rect)
        .unwrap_or_else(|| panic!("no chat line reads {words:?}"))
}

fn clip(clipboard: &rune::clipboard::MemoryClipboard) -> String {
    clipboard.text().unwrap_or_default().to_string()
}

// Each chat line's writer, named as the card names it.
fn writers(test: &support::Window) -> Vec<String> {
    let screen = &test.inner.state;

    screen
        .chat
        .iter()
        .map(|entry| match entry.agent {
            true => screen.agent_name().unwrap_or_default(),
            false => screen.person_name(&entry.author).unwrap_or_default(),
        })
        .collect()
}

#[test]
fn a_drag_selects_the_writers_name_and_words_across_lines() {
    shows(
        "A drag takes the writer's name and the words in the chat, across two lines, and Copy puts a blank line between one message and the next.",
    );

    let (server, stub, mut test, clipboard) = asked("chat-select");
    let names = writers(&test);
    let first = message_box(&mut test, &names[0]);
    let reply = message_box(&mut test, REPLY);
    let start = (first[0] as f64 + 1.0, (first[1] + first[3] / 2.0) as f64);
    let end = (
        (reply[0] + reply[2]) as f64 + 20.0,
        (reply[1] + reply[3] / 2.0) as f64,
    );
    let whole = format!("{}\n{QUESTION}\n\n{}\n{REPLY}", names[0], names[1]);

    support::drag_points(&mut test, start, end);

    let picked = test.inner.selected_text().unwrap_or_default();

    assert_eq!(picked, whole, "the drag took {picked:?}");

    press_keys(&mut test, "mod+c".parse().expect("the copy chord"));

    assert_eq!(
        clip(&clipboard),
        whole,
        "the copy put {:?} on the clipboard",
        clip(&clipboard)
    );

    drop(stub);
    drop(server);
}

#[test]
fn a_double_click_takes_one_word_and_a_triple_click_takes_the_line() {
    shows(
        "A double-click takes one word of a chat line and a triple-click takes the line, and Copy puts what is selected on the clipboard.",
    );

    let (server, stub, mut test, clipboard) = asked("chat-word");
    let reply = message_box(&mut test, REPLY);
    let at = (reply[0] as f64 + 24.0, (reply[1] + reply[3] / 2.0) as f64);

    test.move_cursor(at);
    test.click_cursor(at);
    test.click_cursor(at);
    settle(&mut test);

    let picked = test.inner.selected_text().unwrap_or_default();

    assert!(
        REPLY.split_whitespace().any(|word| word == picked),
        "the double-click took {picked:?}, not one word of {REPLY:?}"
    );

    press_keys(&mut test, "mod+c".parse().expect("the copy chord"));

    assert_eq!(clip(&clipboard), picked);

    test.click_cursor(at);
    settle(&mut test);

    assert_eq!(
        test.inner.selected_text().as_deref(),
        Some(REPLY),
        "the triple-click took {:?}",
        test.inner.selected_text()
    );

    drop(stub);
    drop(server);
}

#[test]
fn the_select_all_chord_still_takes_the_documents_blocks() {
    shows("With chat words selected, the select-all chord takes the document's blocks.");

    let (server, stub, mut test, _) = asked("chat-select-all");
    let reply = message_box(&mut test, REPLY);

    support::drag_points(
        &mut test,
        (reply[0] as f64 + 1.0, (reply[1] + reply[3] / 2.0) as f64),
        (
            (reply[0] + reply[2]) as f64 + 20.0,
            (reply[1] + reply[3] / 2.0) as f64,
        ),
    );

    assert_eq!(test.inner.selected_text().as_deref(), Some(REPLY));

    press_keys(&mut test, "mod+a".parse().expect("the select all chord"));

    let picked = test.inner.selected_text().unwrap_or_default();

    assert!(
        picked.contains("Ticket ABC-1"),
        "the select-all chord took {picked:?}, not the document"
    );
    assert!(
        !picked.contains(REPLY),
        "the select-all chord kept the chat words: {picked:?}"
    );

    drop(stub);
    drop(server);
}
