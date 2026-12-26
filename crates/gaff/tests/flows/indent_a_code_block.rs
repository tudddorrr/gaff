use crate::support;

use crate::support::{
    Server, begin, eventually, press_keys, runner, seed, settle, shows, temp_dir,
};
use rune::Key;

fn open_code_block(test: &mut support::Window) {
    test.write_text("/code");
    settle(test);
    test.press_key(Key::Enter);
    settle(test);
}

fn code(test: &support::Window) -> String {
    test.inner
        .state
        .blocks
        .iter()
        .find(|block| block.kind.name() == "code")
        .expect("the code block")
        .edit
        .text
        .clone()
}

fn code_selection(test: &support::Window) -> (usize, usize) {
    let block = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.kind.name() == "code")
        .expect("the code block");

    (
        block.edit.anchor.min(block.edit.focus),
        block.edit.anchor.max(block.edit.focus),
    )
}

#[test]
fn tab_indents_and_shift_tab_outdents_a_code_block() {
    shows(
        "Tab indents a code line in a code block, Shift+Tab outdents it, and the keyboard stays in the block.",
    );

    let dir = temp_dir("editor-code-indent");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    open_code_block(&mut test);
    test.write_text("if true {");
    test.press_key(Key::Enter);
    settle(&mut test);

    test.press_key(Key::Tab);
    settle(&mut test);
    test.press_key(Key::Tab);
    settle(&mut test);
    test.write_text("return");
    settle(&mut test);
    assert_eq!(
        code(&test),
        "if true {\n    return",
        "two Tabs at a line's head did not add two levels"
    );

    test.press_shift(Key::Tab);
    settle(&mut test);
    assert_eq!(
        code(&test),
        "if true {\n  return",
        "Shift+Tab did not outdent one level"
    );

    test.press_shift(Key::Tab);
    settle(&mut test);
    assert_eq!(
        code(&test),
        "if true {\nreturn",
        "Shift+Tab did not outdent the last level"
    );
    let focused = test.inner.state.focused_block.clone();

    test.press_shift(Key::Tab);
    settle(&mut test);
    assert_eq!(
        code(&test),
        "if true {\nreturn",
        "Shift+Tab at column 0 changed the line"
    );
    assert_eq!(
        test.inner.state.focused_block, focused,
        "Shift+Tab at column 0 dropped the keyboard from the block"
    );

    test.write_text(";");
    settle(&mut test);
    assert_eq!(
        code(&test),
        "if true {\nreturn;",
        "the keyboard left the code block at column 0"
    );

    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("ab");
    test.press_key(Key::Left);
    settle(&mut test);
    test.press_key(Key::Tab);
    settle(&mut test);
    assert_eq!(
        code(&test),
        "if true {\nreturn;\na  b",
        "Tab at the caret did not insert two spaces there"
    );

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        code(&test),
        "if true {\nreturn;\nab",
        "undo did not take back the indentation as one step"
    );

    drop(server);
}

#[test]
fn undo_after_tab_at_the_end_of_a_code_block_keeps_the_word_before_it() {
    let dir = temp_dir("editor-code-end-undo");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    open_code_block(&mut test);
    test.write_text("let x");
    settle(&mut test);
    test.press_key(Key::Tab);
    settle(&mut test);
    assert_eq!(
        code(&test),
        "let x  ",
        "Tab did not insert two spaces at the end"
    );

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        code(&test),
        "let x",
        "undo removed the word typed before the indentation"
    );

    drop(server);
}

#[test]
fn selected_code_lines_shift_together_and_keep_the_selection() {
    shows("Tab and Shift+Tab shift every selected code line together and keep the selection.");

    let dir = temp_dir("editor-code-selection");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    open_code_block(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    test.press_key(Key::Home);
    settle(&mut test);
    test.press_key(Key::Up);
    settle(&mut test);
    test.press_key(Key::Up);
    settle(&mut test);
    test.press_shift(Key::Down);
    settle(&mut test);
    test.press_shift(Key::Down);
    settle(&mut test);

    test.press_key(Key::Tab);
    settle(&mut test);
    assert_eq!(
        code(&test),
        "  alpha\n  beta\ngamma",
        "Tab did not shift every selected code line"
    );
    assert_eq!(
        code_selection(&test),
        (2, 15),
        "Tab moved the selection off the same words"
    );
    assert!(
        test.inner.state.focused_block.is_some(),
        "Tab dropped the keyboard from the code block"
    );
    assert!(
        test.inner.state.chosen.is_empty(),
        "Tab turned the field selection into a cross-block selection"
    );

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        code(&test),
        "alpha\nbeta\ngamma",
        "undo did not take back the line shift as one step"
    );
    assert_eq!(
        code_selection(&test),
        (0, 11),
        "undo did not put the selection back"
    );

    press_keys(&mut test, "mod+shift+z".parse().expect("the redo chord"));
    settle(&mut test);
    assert_eq!(
        code(&test),
        "  alpha\n  beta\ngamma",
        "redo did not shift the lines again"
    );
    assert_eq!(
        code_selection(&test),
        (2, 15),
        "redo did not put the shifted selection back"
    );

    test.press_shift(Key::Tab);
    settle(&mut test);
    assert_eq!(
        code(&test),
        "alpha\nbeta\ngamma",
        "Shift+Tab did not outdent every selected code line"
    );
    assert_eq!(
        code_selection(&test),
        (0, 11),
        "Shift+Tab moved the selection off the same words"
    );

    test.press_shift(Key::Tab);
    settle(&mut test);
    assert_eq!(
        code(&test),
        "alpha\nbeta\ngamma",
        "Shift+Tab changed unindented selected lines"
    );

    drop(server);
}
