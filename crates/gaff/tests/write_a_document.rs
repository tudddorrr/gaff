mod support;

use std::path::Path;

use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use support::{Server, answers, begin, eventually, runner, shot, shows, temp_dir};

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
fn typing_markdown_shows_the_preview_and_reopening_keeps_the_text() {
    shows(
        "Type markdown on the left, read it rendered on the right, reopen the app, and the text is still there.",
    );

    let dir = temp_dir("editor");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let start = begin(Some(&base), Some(user.as_str()), &dir);
    let mut test = runner(start.clone());

    shot(&mut test);
    let listed = eventually(&mut test, "the tree in the sidebar", |screen| {
        screen.contains("Work") && screen.contains("Plan")
    });
    assert!(!listed.contains("not connected"), "{listed}");

    test.write_text("# Ship it\n\nHello");
    shot(&mut test);

    eventually(&mut test, "the typed text in the pane", |screen| {
        screen.contains("# Ship it") && screen.contains("Hello")
    });

    let rendered = support::paragraphs(&mut test);

    // The pane keeps the mark, the preview drops it: the heading is rendered.
    assert!(
        rendered.iter().any(|line| line == "# Ship it\n\nHello"),
        "{rendered:?}"
    );
    assert!(
        rendered.iter().any(|line| line == "Ship it"),
        "{rendered:?}"
    );
    assert!(rendered.iter().any(|line| line == "Hello"), "{rendered:?}");
    shot(&mut test);

    drop(test);

    let mut again = runner(start);
    shot(&mut again);

    let screen = eventually(&mut again, "the text after a reopen", |screen| {
        screen.contains("# Ship it") && screen.contains("Hello")
    });
    assert!(!screen.contains("not connected"), "{screen}");
    shot(&mut again);

    drop(server);
}
