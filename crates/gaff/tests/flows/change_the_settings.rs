use crate::support;

use std::path::Path;

use crate::support::{
    Server, answers, begin, box_of, click, eventually, eventually_labels, point_by_label,
    press_label, runner, settle, shows, temp_dir,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{BRAND, Message, text};
use rune::Key;

fn published(dir: &Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

// The gear ends the window's bar, and the screen it opens holds the whole window.
fn gear(test: &mut support::Window) {
    let at = point_by_label(test, text(Message::Settings).as_ref()).expect("the settings button");

    test.click_cursor(at);
    settle(test);
}

#[test]
fn the_gear_opens_the_agent_page_and_escape_puts_the_window_back() {
    shows("The gear opens the settings screen on the agent form, and Escape closes it.");

    let dir = temp_dir("settings-screen");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    gear(&mut test);

    eventually(&mut test, "the agent page", |screen| {
        screen.contains(text(Message::Agents).as_ref())
            && screen.contains(text(Message::Model).as_ref())
            && screen.contains(text(Message::ApiKey).as_ref())
    });

    test.press_key(Key::Escape);

    eventually(&mut test, "the workspace again", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
            && !screen.contains(text(Message::Model).as_ref())
    });

    drop(server);
}

#[test]
fn the_gear_ends_the_bar_and_the_foot_of_the_tree_holds_the_room_alone() {
    shows(
        "The gear stands past every tab at the bar's trailing edge, and the tree's foot holds no row.",
    );

    let dir = temp_dir("settings-gear-place");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("the document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the document", |labels| labels.contains("Plan"));
    click(&mut test, "Plan");
    eventually(&mut test, "the tab", |screen| screen.contains("Plan"));

    let at = point_by_label(&mut test, text(Message::Settings).as_ref()).expect("the gear");
    // The tab's own name, drawn in the bar and not in the tree below it.
    let tab = test
        .inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting && info.rect[1] < gaff::theme::TOPBAR)
        .filter(|info| {
            info.text.as_deref() == Some("Plan") || info.label.as_deref() == Some("Plan")
        })
        .map(|info| f64::from(info.rect[0] + info.rect[2]))
        .next()
        .expect("the tab's name");

    // The tabs grow into whatever room the bar has left, so the gear's place may not depend on
    // how many of them a person has open.
    assert!(
        at.0 > tab,
        "the gear at {} stands over the tab's name, which ends at {tab}",
        at.0
    );

    // The bar keeps 12 past its last mark, so the gear ends the band the tabs grow into.
    let edge = at.0 + f64::from(gaff::theme::ROW_HEIGHT) / 2. + f64::from(gaff::theme::space::MD);

    assert!(
        (edge - f64::from(support::SIZE.0)).abs() <= 1.,
        "the gear ends at {edge} in a window {} wide",
        support::SIZE.0
    );

    // The row that used to open the page is gone, so nothing but the room's state holds the foot.
    assert!(
        support::row_of(&mut test, text(Message::Settings).as_ref()).is_none(),
        "a Settings row still stands in the tree"
    );

    drop(server);
}

#[test]
fn the_gear_s_chord_opens_the_page_wherever_the_keyboard_was() {
    shows("The gear's chord opens the settings page, and Escape puts the window back.");

    let dir = temp_dir("settings-chord");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    support::press_keys(&mut test, gaff::keys::settings_chord());

    eventually(&mut test, "the agent page", |screen| {
        screen.contains(text(Message::Agents).as_ref())
    });

    test.press_key(Key::Escape);

    eventually(&mut test, "the workspace again", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    drop(server);
}

#[test]
fn the_key_the_device_holds_opens_under_dots_and_the_eye_shows_it() {
    shows("The key the device holds opens under dots. The eye shows it, and Save puts it back.");

    let dir = temp_dir("settings-key");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::agent::save(
            &base,
            "gaffbot",
            Some("Write a short block."),
            "your-model-1.0",
            Some("https://api.yourprovider.com"),
            Some("sk-device-1234"),
        )
        .await
        .expect("the agent settings");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    gear(&mut test);

    // A key the device holds opens masked, so it never reads over a shoulder.
    let masked = eventually(&mut test, "the agent page", |screen| {
        screen.contains(text(Message::ApiKey).as_ref())
    });
    assert!(
        !masked.contains("sk-device-1234"),
        "the key opens in sight:\n{masked}"
    );
    assert!(
        support::point_by_label(&mut test, text(Message::ShowKey).as_ref()).is_some(),
        "the eye does not offer to show a masked key"
    );

    press_label(&mut test, text(Message::ShowKey).as_ref());

    let shown = eventually(&mut test, "the eye to offer to hide the key", |screen| {
        screen.contains(text(Message::HideKey).as_ref())
    });
    assert!(shown.contains(text(Message::HideKey).as_ref()), "{shown}");

    press_label(&mut test, text(Message::Save).as_ref());
    support::poll_some(&mut test);

    // Save masks it again: the value leaves the accessible text and the eye offers to show it.
    let saved = support::texts(&mut test).join("\n");
    assert!(
        !saved.contains("sk-device-1234"),
        "the key stayed in sight after Save:\n{saved}"
    );
    assert!(
        support::point_by_label(&mut test, text(Message::ShowKey).as_ref()).is_some(),
        "the eye does not offer to show a masked key"
    );

    drop(server);
}

#[test]
fn a_box_with_no_key_opens_plain() {
    shows("With no key on the device, the key box opens plain.");

    let dir = temp_dir("settings-no-key");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    gear(&mut test);

    eventually(&mut test, "the agent page", |screen| {
        screen.contains(text(Message::ApiKey).as_ref())
    });

    assert!(
        support::point_by_label(&mut test, text(Message::HideKey).as_ref()).is_some(),
        "the eye offers to show a key the device does not hold"
    );

    drop(server);
}

#[test]
fn the_window_s_titles_share_one_size_and_one_top_edge() {
    shows("The brand and the chat title share one size and one top edge.");

    let dir = temp_dir("settings-measure");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    sync::runtime().block_on(async {
        let archive = http::folders::create(&base, "Archive", None)
            .await
            .expect("the folder");

        http::documents::create(&base, "Plan", Some(&archive.id))
            .await
            .expect("the document");

        // An agent with the three a run needs, so the chat shows its own title beside the brand.
        http::agent::save(
            &base,
            "You",
            None,
            "stub",
            Some("http://127.0.0.1:9"),
            Some("sk-stub"),
        )
        .await
        .expect("the agent settings");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder", |labels| labels.contains("Archive"));

    let row = support::row_of(&mut test, "Archive").expect("the folder row");

    click(&mut test, "Archive");
    eventually_labels(&mut test, "the document inside it", |labels| {
        labels.contains("Plan")
    });
    click(&mut test, "Plan");

    eventually(&mut test, "the chat title", |screen| {
        screen.contains(text(Message::Chat).as_ref())
    });

    let chat = box_of(&mut test, text(Message::Chat).as_ref()).expect("the chat title");
    let brand = box_of(&mut test, BRAND).expect("the brand");

    // The brand and the chat's title take one size, though the chat keeps its own margin.
    assert_eq!(
        brand.2, chat.2,
        "the brand and the chat title differ in height"
    );
    assert!(
        chat.1 > brand.1,
        "the chat title at {} stands inside its card from the brand at {}",
        chat.1,
        brand.1
    );

    // A tree row keeps its own height, so the tree reads as one list.
    assert_eq!(row.3, gaff::theme::ROW_HEIGHT as f64);

    gear(&mut test);

    eventually(&mut test, "the agent page", |screen| {
        screen.contains(text(Message::Agents).as_ref())
    });

    // The rail's page row is the tree's row: one size, one left edge.
    let rail = support::row_of(&mut test, text(Message::Agents).as_ref()).expect("the rail row");

    assert_eq!(rail.3, row.3, "a rail row and a tree row differ in height");
    assert!(
        (rail.0 - row.0).abs() <= 1.,
        "a tree row starts at {} and a rail row at {}",
        row.0,
        rail.0
    );

    drop(server);
}
