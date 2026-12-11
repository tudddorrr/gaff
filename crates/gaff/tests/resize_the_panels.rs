mod support;

use std::path::Path;

use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{Message, text};
use gaff::theme;
use support::{
    Server, Window, answers, begin, eventually, left_of, point_by_label, runner, settle, shows,
    temp_dir,
};

// A drag of this many pixels moves a panel edge by the same amount.
const BY: f64 = 56.;
// The drag lands on whole pixels, and the label's own bearing is not the edge.
const SLACK: f64 = 6.;

fn published(dir: &Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

// One document in a closed folder, so its name stands only in the pane's bar.
fn seed(base: &str) {
    sync::runtime().block_on(async {
        let work = http::folders::create(base, "Work", None)
            .await
            .expect("a new folder");

        http::documents::create(base, "Plan", Some(&work.id))
            .await
            .expect("a new document");
    });
}

fn drag_sideways(test: &mut support::Window, from: f64, to: f64) {
    let y = 400.;

    test.press_cursor((from, y));
    settle(test);
    test.move_cursor((to, y));
    settle(test);
    test.release_cursor((to, y));
    settle(test);
}

#[test]
fn both_side_panels_take_a_drag() {
    shows(
        "The tree and the chat take a drag from their own edge, and neither squeezes the other away.",
    );

    let dir = temp_dir("resize-panels");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    seed(&base);

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the folder in the tree", |screen| {
        screen.contains("Work")
    });
    // The folder stays closed, so this name is the bar's and nothing else.
    let title = eventually(&mut test, "the document in the bar", |screen| {
        screen.contains("Plan")
    });
    assert!(title.contains("Plan"), "{title}");

    let before = left_of(&mut test, "Plan").expect("the title in the bar");
    drag_sideways(
        &mut test,
        theme::SIDEBAR as f64 + 2.,
        theme::SIDEBAR as f64 + 2. + BY,
    );

    let wider = left_of(&mut test, "Plan").expect("the title in the bar");
    assert!(
        (wider - before - BY).abs() <= SLACK,
        "the tree took {} px of the drag, not {BY}",
        wider - before
    );

    // The chat's edge sits a handle's width before the column, and a drag left widens the chat.
    let chat = left_of(&mut test, text(Message::Chat).as_ref()).expect("the chat title");
    let edge = 1280. - theme::CHAT as f64 - 2.;

    drag_sideways(&mut test, edge, edge - BY);

    let moved = left_of(&mut test, text(Message::Chat).as_ref()).expect("the chat title");
    assert!(
        (chat - moved - BY).abs() <= SLACK,
        "the chat took {} px of the drag, not {BY}",
        chat - moved
    );

    drop(server);
}

// The four marks in the tree's header, from the maker of a document to the gear.
fn marks(test: &mut Window) -> Vec<f64> {
    [
        Message::NewDocument,
        Message::NewFolder,
        Message::CollapseAll,
        Message::Settings,
    ]
    .into_iter()
    .map(|message| {
        let name = text(message).into_owned();

        point_by_label(test, &name)
            .unwrap_or_else(|| panic!("no mark labelled {name}"))
            .0
    })
    .collect()
}

#[test]
fn a_narrow_tree_keeps_its_header_whole() {
    shows("A tree dragged to its floor keeps the brand and the four marks at one size.");

    let dir = temp_dir("resize-floor");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    let wide = marks(&mut test);

    // One drag well past the floor leaves the tree at its narrowest.
    drag_sideways(&mut test, theme::SIDEBAR as f64 + 2., 40.);

    let narrow = marks(&mut test);

    // The marks keep the room they were drawn with, so the row reads the same at either width.
    assert_eq!(
        wide.windows(2)
            .map(|pair| (pair[1] - pair[0]).round())
            .collect::<Vec<_>>(),
        narrow
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).round())
            .collect::<Vec<_>>(),
        "the marks at {} became {} at the floor",
        wide.last().copied().unwrap_or_default(),
        narrow.last().copied().unwrap_or_default()
    );
    assert!(
        narrow.last().copied().unwrap_or_default() < f64::from(theme::SIDEBAR_FLOOR),
        "the gear stands at {} in a tree {} wide",
        narrow.last().copied().unwrap_or_default(),
        theme::SIDEBAR_FLOOR
    );

    drop(server);
}
