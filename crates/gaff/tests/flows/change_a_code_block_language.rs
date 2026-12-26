use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, click, click_field, eventually, press_keys, press_label, runner,
    seed, settle, shows, temp_dir,
};
use gaff::code_language;
use gaff::text::{Message, text};
use gaff::theme::{self, space};
use rune::Key;

fn open_code_block(test: &mut support::Window) {
    test.write_text("/code");
    settle(test);
    test.press_key(Key::Enter);
    settle(test);
}

fn code_language(test: &support::Window) -> Option<String> {
    test.inner
        .state
        .blocks
        .iter()
        .find(|block| block.kind.name() == "code")
        .and_then(|block| block.code_language.clone())
}

#[test]
fn a_code_block_language_is_picked_from_the_list_and_saved_in_the_fence() {
    shows(
        "A code block shows its code language at the top right. The button opens a searchable list, and the pick sets the markdown fence.",
    );

    let dir = temp_dir("code-language-pick");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));
    let clipboard = rune::clipboard::memory();

    test.inner.use_clipboard(&clipboard);

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    open_code_block(&mut test);
    test.write_text("const x = 1");
    settle(&mut test);

    click(&mut test, "Plain text");
    settle(&mut test);
    test.write_text("ja");
    settle(&mut test);

    let listed = eventually(&mut test, "the filtered code languages", |screen| {
        screen.contains("Java") && screen.contains("JavaScript")
    });
    assert!(
        !listed.contains("Python"),
        "the query did not narrow the code language list: {listed}"
    );

    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(
        code_language(&test).as_deref(),
        Some("java"),
        "Enter did not pick the highlighted code language"
    );
    assert_eq!(
        support::markdown(&test.inner.state),
        "```java\nconst x = 1\n```"
    );

    press_label(&mut test, "Copy code");
    settle(&mut test);
    assert_eq!(
        clipboard.text().as_deref().map(String::as_str),
        Some("const x = 1"),
        "the copy button did not put the code on the clipboard"
    );

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        code_language(&test),
        None,
        "undo did not take the code language back to Plain text"
    );
    assert_eq!(
        support::markdown(&test.inner.state),
        "```\nconst x = 1\n```"
    );

    click(&mut test, "Plain text");
    settle(&mut test);
    test.write_text("zzz");
    settle(&mut test);
    assert!(
        eventually(&mut test, "the no-match line", |screen| {
            screen.contains("No results")
        })
        .contains("No results"),
        "an unmatched query did not say No results"
    );
    test.press_key(Key::Escape);
    settle(&mut test);
    assert_eq!(
        code_language(&test),
        None,
        "Escape changed the code language"
    );
    assert!(
        !eventually(&mut test, "the list gone", |screen| {
            !screen.contains("No results")
        })
        .contains("No results"),
        "Escape left the code language list up"
    );

    click(&mut test, "Plain text");
    settle(&mut test);
    assert!(
        eventually(&mut test, "the code language list", |screen| {
            screen.contains("Find a language")
        })
        .contains("Find a language"),
        "the code language button did not open the list"
    );
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    assert!(
        !eventually(&mut test, "the list closed by a press outside", |screen| {
            !screen.contains("Find a language")
        })
        .contains("Find a language"),
        "a press outside left the code language list up"
    );

    drop(server);
}

#[test]
fn every_code_language_in_the_catalog_has_a_name_and_a_fence_token() {
    let code_languages = code_language::CODE_LANGUAGES;

    assert!(
        code_languages.len() > 20,
        "the catalog is too short to pick from"
    );
    assert_eq!(code_languages[0].token, "");
    assert_eq!(code_languages[0].name, "Plain text");

    for entry in code_languages {
        assert!(!entry.name.trim().is_empty(), "a code language has no name");
        assert!(
            !entry.token.contains(char::is_whitespace),
            "{} has a token a fence cannot carry",
            entry.name
        );
    }

    assert_eq!(code_language::label(Some("js")), "JavaScript");
    assert_eq!(code_language::label(None), "Plain text");
}

#[test]
fn a_code_block_title_is_typed_from_the_header_and_saved_on_the_fence() {
    shows(
        "A code block's title sits at the top-left, opens on a press for typing, and is saved on the fence line after the code language.",
    );

    let dir = temp_dir("code-title");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    open_code_block(&mut test);
    test.write_text("let x = 1");
    settle(&mut test);

    click_field(&mut test, "Add a title");
    settle(&mut test);
    test.write_text("hello.ts");
    test.press_key(Key::Enter);
    settle(&mut test);

    let title = |test: &support::Window| {
        test.inner
            .state
            .blocks
            .iter()
            .find(|block| block.kind.name() == "code")
            .and_then(|block| block.title.clone())
    };

    assert_eq!(title(&test).as_deref(), Some("hello.ts"));
    assert_eq!(
        support::markdown(&test.inner.state),
        "```text hello.ts\nlet x = 1\n```"
    );

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(title(&test), None, "undo did not take the title back");
    assert_eq!(support::markdown(&test.inner.state), "```\nlet x = 1\n```");
    press_keys(&mut test, "mod+shift+z".parse().expect("the redo chord"));
    settle(&mut test);
    assert_eq!(title(&test).as_deref(), Some("hello.ts"));

    // Escape takes back an edit and leaves the title it had.
    click_field(&mut test, "Edit code title, hello.ts");
    settle(&mut test);
    test.write_text("changed");
    test.press_key(Key::Escape);
    settle(&mut test);
    assert_eq!(title(&test).as_deref(), Some("hello.ts"));

    // The code language picker writes its token before the title on the fence.
    click(&mut test, "Plain text");
    settle(&mut test);
    test.write_text("ja");
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "```java hello.ts\nlet x = 1\n```"
    );

    // Clearing the title takes it off the block and leaves the code language fence.
    click_field(&mut test, "Edit code title, hello.ts");
    settle(&mut test);
    test.press_key(Key::Backspace);
    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(title(&test), None);
    assert_eq!(
        support::markdown(&test.inner.state),
        "```java\nlet x = 1\n```"
    );

    drop(server);
}

#[test]
fn clicking_another_block_while_a_code_title_is_open_saves_it_and_moves_the_caret() {
    shows("A click on another block saves the open code title and gives that block the caret.");

    let dir = temp_dir("code-title-leave");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("Intro");
    test.press_key(Key::Enter);
    settle(&mut test);
    open_code_block(&mut test);
    test.write_text("let x = 1");
    settle(&mut test);

    click_field(&mut test, "Add a title");
    settle(&mut test);
    test.write_text("draft.ts");

    // Clicking the block above leaves the title field, saves the title, and gives that block
    // the caret.
    click(&mut test, "Intro");
    settle(&mut test);

    let intro = test
        .inner
        .state
        .blocks
        .first()
        .expect("the intro block")
        .id
        .clone();
    let title = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.kind.name() == "code")
        .and_then(|block| block.title.clone());

    assert_eq!(title.as_deref(), Some("draft.ts"));
    assert_eq!(
        test.inner.state.focused_block.as_deref(),
        Some(intro.as_str()),
        "the caret stayed in the title after clicking another block"
    );

    drop(server);
}

#[test]
fn a_code_language_list_stays_clear_of_its_button_in_a_short_window() {
    shows(
        "On a short window the code language list shrinks to the roomier side of its button and its rows scroll, so it never covers the button.",
    );

    let dir = temp_dir("code-language-short");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = support::sized(begin(Some(&base), Some(user.as_str()), &dir), (1280., 480.));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    open_code_block(&mut test);
    test.write_text("const x = 1");
    settle(&mut test);
    click(&mut test, "Plain text");
    settle(&mut test);

    let menu = support::boxes_by_key(&mut test, "code-language-menu")
        .into_iter()
        .next()
        .expect("the code language list");
    let button = test
        .inner
        .elements()
        .into_iter()
        .find(|info| {
            !info.exiting
                && info
                    .key
                    .as_deref()
                    .is_some_and(|key| key.starts_with("lang-"))
        })
        .map(|info| info.rect)
        .expect("the code language button");
    let top = f64::from(theme::TOPBAR + space::SM);
    let foot = 480.0 - f64::from(space::SM);
    let natural =
        f64::from(space::SM * 2.0 + theme::ROW_HEIGHT + space::SM + theme::CODE_LANGUAGE_LIST);

    assert!(
        menu.1 >= top - 0.5 && menu.1 + menu.3 <= foot + 0.5,
        "the code language list left the window: {menu:?}"
    );
    assert!(
        menu.1 >= f64::from(button[1] + button[3]) + f64::from(space::XS) - 0.5
            || menu.1 + menu.3 <= f64::from(button[1]) - f64::from(space::XS) + 0.5,
        "the code language list covered its button: {menu:?} against {button:?}"
    );
    assert!(
        menu.3 < natural,
        "the list did not shrink to the room it had: {menu:?}"
    );

    drop(server);
}

#[test]
fn changing_a_code_block_to_text_drops_its_code_language_and_title() {
    shows(
        "Turning a code block into plain text takes its code language and title off the block and the fence away.",
    );

    let dir = temp_dir("code-kind-change");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    open_code_block(&mut test);
    test.write_text("let x = 1");
    settle(&mut test);

    click_field(&mut test, "Add a title");
    settle(&mut test);
    test.write_text("documents.ts");
    test.press_key(Key::Enter);
    settle(&mut test);

    click(&mut test, "Plain text");
    settle(&mut test);
    test.write_text("ja");
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "```java documents.ts\nlet x = 1\n```"
    );

    press_keys(&mut test, "mod+a".parse().expect("the select-all chord"));
    settle(&mut test);
    eventually(&mut test, "the menu over the code selection", |screen| {
        screen.contains(text(Message::Code).as_ref())
    });
    let head = support::point_by_label(&mut test, text(Message::Code).as_ref())
        .expect("the code block row");
    test.move_cursor(head);
    settle(&mut test);
    support::press_label(&mut test, text(Message::TextBlock).as_ref());
    settle(&mut test);

    let code = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.kind.name() == "code");
    assert!(code.is_none(), "the block stayed a code block");
    assert_eq!(support::markdown(&test.inner.state), "let x = 1");

    drop(server);
}
