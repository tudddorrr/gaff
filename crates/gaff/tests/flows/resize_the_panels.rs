use crate::support;

use std::path::Path;

use crate::support::{
    Server, Window, answers, begin, eventually, left_of, point_by_label, runner, settle, shows,
    temp_dir,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{BRAND, Message, text};
use gaff::theme;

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

        // The model and the key a run needs, so the chat shows its title and the window carries
        // its grip.
        http::agent::create(
            base,
            &http::agent::Form {
                provider: "opencode-go",
                name: "You",
                model: "stub",
                effort: None,
                instructions: None,
                key: Some("sk-stub"),
            },
        )
        .await
        .expect("the agent settings");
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
    // A tree row is as wide as the tree, so its width says where the edge stands.
    let before = support::row_of(&mut test, "Work")
        .expect("the folder row")
        .2;
    let grip = test.inner.find("sidebar-grip").expect("the tree's grip");

    drag_sideways(&mut test, f64::from(grip.0), f64::from(grip.0) + BY);

    let wider = support::row_of(&mut test, "Work")
        .expect("the folder row")
        .2;
    assert!(
        (wider - before - BY).abs() <= SLACK,
        "the tree took {} px of the drag, not {BY}",
        wider - before
    );

    // The chat's grip sits before its card, and a drag left widens the chat.
    let chat = left_of(&mut test, text(Message::Chat).as_ref()).expect("the chat title");
    let edge = test.inner.find("chat-grip").expect("the chat's grip");
    let edge = f64::from(edge.0);

    drag_sideways(&mut test, edge, edge - BY);

    let moved = left_of(&mut test, text(Message::Chat).as_ref()).expect("the chat title");
    assert!(
        (chat - moved - BY).abs() <= SLACK,
        "the chat took {} px of the drag, not {BY}",
        chat - moved
    );

    drop(server);
}

// Where a mark in the tree's header stands: the maker's label names the control.
fn mark(test: &mut Window, message: Message) -> f64 {
    let name = text(message).into_owned();

    point_by_label(test, &name)
        .unwrap_or_else(|| panic!("no mark labelled {name}"))
        .0
}

// The three marks that make rows, on the header's second line, in the order they are drawn.
fn makers(test: &mut Window) -> Vec<f64> {
    [Message::NewDocument, Message::NewFolder]
        .into_iter()
        .map(|message| mark(test, message))
        .collect()
}

fn gaps(marks: &[f64]) -> Vec<f64> {
    marks
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).round())
        .collect()
}

#[test]
fn both_panels_stop_at_one_floor() {
    shows(
        "A drag past the floor leaves the tree and the chat at the same width, and the tree's head whole.",
    );

    let dir = temp_dir("resize-floor");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    seed(&base);

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the folder in the tree", |screen| {
        screen.contains("Work")
    });

    crate::support::eventually_labels(&mut test, "the folder row", |labels| {
        labels.contains("Work")
    });
    crate::support::click(&mut test, "Work");

    eventually(&mut test, "the document inside it", |screen| {
        screen.contains("Plan")
    });
    crate::support::click(&mut test, "Plan");

    eventually(&mut test, "the chat beside it", |screen| {
        screen.contains(text(Message::Chat).as_ref())
            && screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    let wide = makers(&mut test);
    let brand = support::box_of(&mut test, BRAND).expect("the brand");

    // One drag well past the floor takes the tree as narrow as it goes.
    drag_sideways(&mut test, theme::SIDEBAR as f64 + 2., 40.);

    let tree = support::boxes_by_key(&mut test, "sidebar")
        .first()
        .map(|panel| panel.2)
        .unwrap_or_default();

    assert!(
        (tree - theme::PANEL_FLOOR as f64).abs() <= 1.,
        "the tree stopped at {tree}, not the floor {}",
        theme::PANEL_FLOOR
    );

    // The chat's grip is on its own edge, and a drag well to the right takes it to the same floor.
    let edge = test.inner.find("chat-grip").expect("the chat's grip");
    let edge = f64::from(edge.0);

    drag_sideways(&mut test, edge, edge + 400.);

    // The wrap keeps 8 either side of the card, so it stands at the floor plus that.
    let chat = support::boxes_by_key(&mut test, "chat-wrap")
        .first()
        .map(|panel| panel.2)
        .unwrap_or_default();

    assert!(
        (chat - 8. - theme::PANEL_FLOOR as f64).abs() <= 1.,
        "the chat stopped at {}, not the floor {}",
        chat - 8.,
        theme::PANEL_FLOOR
    );

    let narrow = makers(&mut test);
    let kept = support::box_of(&mut test, BRAND).expect("the brand");

    // The makers keep the room they were drawn with, so the line reads the same at either width.
    assert_eq!(
        gaps(&wide),
        gaps(&narrow),
        "the makers at {} became {} at the floor",
        wide.last().copied().unwrap_or_default(),
        narrow.last().copied().unwrap_or_default()
    );

    // The brand keeps the window's leading edge, whatever room the tree takes.
    assert_eq!(brand.0, kept.0, "the brand moved at the floor");

    drop(server);
}
