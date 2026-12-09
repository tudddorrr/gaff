mod support;

use std::path::Path;

use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{Message, text};
use support::{Server, answers, begin, eventually, press_label, runner, settle, shows, temp_dir};

fn seed(dir: &Path) -> (String, UserId) {
    let published = discovery::resolve(None, dir).expect("the server published itself");
    let base = published.http.clone();
    let user = published.user.clone().expect("a published user");

    sync::runtime().block_on(async {
        http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    (base, user)
}

#[test]
fn the_switcher_swaps_the_field_and_the_preview_and_a_reopen_keeps_the_text() {
    shows(
        "The document opens rendered. One press on the editor mark brings the field in its place, and a reopen keeps the text.",
    );

    let dir = temp_dir("editor");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let start = begin(Some(&base), Some(user.as_str()), &dir);
    let mut test = runner(start.clone());

    let listed = eventually(&mut test, "the tree in the sidebar", |screen| {
        screen.contains("Work") && screen.contains("Plan")
    });
    assert!(!listed.contains("not connected"), "{listed}");

    // The rendered text is what the pane shows, so the field is one press away.
    press_label(&mut test, text(Message::Editor).as_ref());
    // The field takes the keyboard a frame after it appears.
    settle(&mut test);

    test.write_text("# Ship it\n\nHello");

    // The field stands where the preview stood, so the mark and the words share one pane.
    let typed = eventually(&mut test, "the typed text in the field", |screen| {
        screen.contains("# Ship it\n\nHello")
    });
    assert!(!typed.contains("Ship it\nHello\n"), "{typed}");

    press_label(&mut test, text(Message::Preview).as_ref());

    // The preview drops the mark, and it takes the field's place rather than joining it.
    let shown = eventually(&mut test, "the rendered text", |screen| {
        screen.contains("Ship it") && screen.contains("Hello")
    });
    assert!(!shown.contains("# Ship it"), "{shown}");

    let rendered = support::paragraphs(&mut test);

    assert!(
        rendered.iter().any(|line| line == "Ship it"),
        "{rendered:?}"
    );
    assert!(rendered.iter().any(|line| line == "Hello"), "{rendered:?}");
    assert!(
        !rendered.iter().any(|line| line.contains("# Ship it")),
        "{rendered:?}"
    );

    drop(test);

    let mut again = runner(start);

    let screen = eventually(&mut again, "the text after a reopen", |screen| {
        screen.contains("Ship it") && screen.contains("Hello")
    });
    // The reopen lands in the rendered view, which drops the mark the source keeps.
    assert!(!screen.contains("# Ship it"), "{screen}");
    assert!(!screen.contains("not connected"), "{screen}");

    drop(server);
}
