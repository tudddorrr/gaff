use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::support::{
    self, Server, Stub, begin, boxes_by_key, click_field, eventually, opened_links, press_label,
    published, runner, set_up_agent, settle, shows, temp_dir,
};
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

// The module the server loads first, so its requests reach the stub instead of Trello.
const FAKE: &str = concat!(
    "file://",
    env!("CARGO_MANIFEST_DIR"),
    "/../../server/test/fake-trello.ts"
);
// The one card the stub Trello holds, and the credentials it accepts.
const CARD: &str = "https://trello.com/c/aBc12XyZ";
// The name the person gives the account, so two Trello rows would read apart.
const NAME: &str = "Work";
// The one service the menu offers, by the name the server gives it.
const SERVICE: &str = "Trello";
const KEY_LABEL: &str = "API key";
// The step that opens Trello, and the step that opens the Power-Ups page.
const OPEN_TRELLO: &str = "Open Trello";
const OPEN_POWER_UPS: &str = "Open Power-Ups";
const KEY: &str = "stub-key";
const TOKEN: &str = "stub-token";
// A key the stub board answers 401 for, so the dialog's refusal line stands before the right one.
const WRONG: &str = "nope";

struct Fixture {
    dir: PathBuf,
    _server: Server,
    _trello: Stub,
    _model: Stub,
    base: String,
    user: UserId,
}

/// A server with the Trello and model stubs attached, one agent and one document.
fn fixture(name: &str) -> Fixture {
    let dir = temp_dir(name);
    let trello = Stub::spawn("test/stub-trello.ts", &[]);
    let model = Stub::spawn("test/stub-model.ts", &[("STUB_CARD", CARD.to_string())]);
    let server = Server::spawn_with(
        &dir,
        &[
            ("NODE_OPTIONS", format!("--import={FAKE}")),
            ("STUB_TRELLO", trello.url.clone()),
            ("GAFF_MODEL_API", model.url.clone()),
        ],
    );

    let (base, user) = published(&dir);
    set_up_agent(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
    });

    Fixture {
        dir,
        _server: server,
        _trello: trello,
        _model: model,
        base,
        user,
    }
}

/// A connector the server already holds, so a flow covers the row without the dialog.
fn seed_connector(base: &str) {
    let connector = sync::runtime()
        .block_on(async { http::connector::create(base, http::connector::Source::Trello).await })
        .expect("a new connector");
    let mut values = BTreeMap::new();

    values.insert("key".to_string(), KEY.to_string());
    values.insert("token".to_string(), TOKEN.to_string());

    sync::runtime()
        .block_on(async { http::connector::save(base, &connector.id, NAME, &values).await })
        .expect("the saved connector");
}

fn open_connectors(test: &mut support::Window) {
    press_label(test, text(Message::Settings).as_ref());

    eventually(test, "the connectors page in the rail", |screen| {
        screen.contains(text(Message::Connectors).as_ref())
    });

    press_label(test, text(Message::Connectors).as_ref());
    settle(test);

    eventually(test, "the connectors page", |screen| {
        screen.contains(text(Message::AddConnector).as_ref())
    });
}

#[test]
fn the_add_menu_lines_up_and_opens_the_trello_steps() {
    shows(
        "Add connector names Trello, its menu ends on the button's edge, and the dialog's Power-Ups link opens the page.",
    );

    let fixture = fixture("trello-menu");
    let mut test = runner(begin(
        Some(&fixture.base),
        Some(fixture.user.as_str()),
        &fixture.dir,
    ));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    open_connectors(&mut test);

    press_label(&mut test, text(Message::AddConnector).as_ref());

    eventually(&mut test, "the menu of services", |screen| {
        screen.contains(SERVICE)
    });

    // The menu's edge stands on the button's, so it reads as the button's own list.
    let button = boxes_by_key(&mut test, "add-connector");
    let menu = boxes_by_key(&mut test, "add-menu");
    let button_right = button.first().map(|one| one.0 + one.2).unwrap_or_default();
    let menu_right = menu.first().map(|one| one.0 + one.2).unwrap_or_default();

    assert!(
        (button_right - menu_right).abs() <= 1.,
        "the menu ends at {menu_right}, the button at {button_right}"
    );

    press_label(&mut test, SERVICE);

    eventually(&mut test, "the guided dialog", |screen| {
        screen.contains("New Trello connector") && screen.contains("1. Create a Power-Up")
    });

    // Step 1 opens the page a Power-Up is made at, before any key is needed.
    press_label(&mut test, OPEN_POWER_UPS);
    settle(&mut test);

    assert_eq!(
        opened_links(&mut test),
        vec!["https://trello.com/apps/admin/new".to_string()],
        "step 1 does not open the Power-Ups page"
    );
}

#[test]
fn the_connector_dialog_refuses_a_wrong_key_and_saves_a_checked_one() {
    shows(
        "The dialog keeps its eyes clear of the words, refuses a wrong key under its box, carries the key to the token page, and saves the checked connector masked.",
    );

    let fixture = fixture("trello-connector");
    let mut test = runner(begin(
        Some(&fixture.base),
        Some(fixture.user.as_str()),
        &fixture.dir,
    ));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    open_connectors(&mut test);

    press_label(&mut test, text(Message::AddConnector).as_ref());
    eventually(&mut test, "the menu of services", |screen| {
        screen.contains(SERVICE)
    });
    press_label(&mut test, SERVICE);

    eventually(&mut test, "the guided dialog", |screen| {
        screen.contains("New Trello connector") && screen.contains("1. Create a Power-Up")
    });

    // The eye at a box's end keeps its distance from the words, so a long key never runs into it.
    let inputs = boxes_by_key(&mut test, "field-input");
    let eyes = boxes_by_key(&mut test, "reveal-key");

    assert_eq!(eyes.len(), 2, "the two secrets stand without an eye");

    for eye in &eyes {
        let nearest = inputs
            .iter()
            .map(|input| input.0 + input.2)
            .filter(|right| *right <= eye.0)
            .fold(f64::MIN, f64::max);

        assert!(
            eye.0 - nearest >= 8.0,
            "the words run into the eye, {} px apart",
            eye.0 - nearest
        );
    }

    // The boxes are named by the service, so a name, a token and a key are all typed.
    click_field(&mut test, text(Message::Name).as_ref());
    settle(&mut test);
    test.write_text(NAME);

    click_field(&mut test, "Token");
    settle(&mut test);
    test.write_text(TOKEN);

    // A key the board refuses says so under the boxes, before anything is saved.
    click_field(&mut test, KEY_LABEL);
    settle(&mut test);
    test.write_text(WRONG);
    press_label(&mut test, text(Message::Check).as_ref());

    eventually(&mut test, "the refusal under the boxes", |screen| {
        screen.contains("Trello refused the check (401)")
    });

    // The refused key goes and the right one takes its place.
    click_field(&mut test, KEY_LABEL);
    settle(&mut test);

    for _ in 0..WRONG.len() {
        test.press_key(Key::Backspace);
    }

    test.write_text(KEY);

    // Step 3's link opens the page the service hands a token out at, carrying the key from step 2,
    // so nobody assembles it by hand.
    press_label(&mut test, OPEN_TRELLO);
    settle(&mut test);

    let opened = opened_links(&mut test);

    assert_eq!(opened.len(), 1, "the token page was not opened: {opened:?}");
    assert!(
        opened[0].starts_with("https://trello.com/1/authorize?key=")
            && opened[0].contains(&format!("key={KEY}")),
        "the link does not carry the key: {}",
        opened[0]
    );

    press_label(&mut test, text(Message::Check).as_ref());

    eventually(&mut test, "the check to answer", |screen| {
        screen.contains(text(Message::Checked).as_ref())
    });

    press_label(&mut test, text(Message::Save).as_ref());

    // The name is already in the form, so wait for the dialog to go to know the save answered.
    eventually(&mut test, "the saved row", |screen| {
        screen.contains(NAME) && !screen.contains(text(Message::Save).as_ref())
    });

    // Opening the row for editing shows both secrets masked again.
    press_label(&mut test, text(Message::Edit).as_ref());

    let reopened = eventually(&mut test, "the edit connector dialog", |screen| {
        screen.contains("Edit Trello connector") && screen.contains(text(Message::ShowKey).as_ref())
    });
    assert!(
        !reopened.contains(KEY),
        "the reopened dialog showed the key in sight:\n{reopened}"
    );
    assert!(
        !reopened.contains(TOKEN),
        "the reopened dialog showed the token in sight:\n{reopened}"
    );
}

#[test]
fn the_remove_confirm_asks_before_taking_a_connector() {
    shows("Remove asks about the connector first and Cancel leaves the row where it stood.");

    let fixture = fixture("trello-remove");
    seed_connector(&fixture.base);

    let mut test = runner(begin(
        Some(&fixture.base),
        Some(fixture.user.as_str()),
        &fixture.dir,
    ));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    open_connectors(&mut test);
    eventually(&mut test, "the saved row", |screen| screen.contains(NAME));

    press_label(&mut test, text(Message::Remove).as_ref());

    let asked = eventually(&mut test, "the remove confirm", |screen| {
        screen.contains("Remove \u{201c}Work\u{201d}?")
    });

    assert!(
        asked.contains(text(Message::Irreversible).as_ref()),
        "the confirm does not say it cannot be undone:\n{asked}"
    );
    assert!(
        !asked.contains("Cards it already read"),
        "the confirm carries a second line that says nothing:\n{asked}"
    );

    press_label(&mut test, text(Message::Cancel).as_ref());
    let kept = eventually(&mut test, "the confirm to close", |screen| {
        !screen.contains("Remove \u{201c}Work\u{201d}?") && screen.contains(NAME)
    });
    assert!(kept.contains(NAME), "{kept}");
}

#[test]
fn asking_the_agent_reads_the_trello_card_into_the_document() {
    shows(
        "With the connector saved, an ask reads the Trello card into the document and names the card it came from.",
    );

    let fixture = fixture("trello-card");
    seed_connector(&fixture.base);

    let mut test = runner(begin(
        Some(&fixture.base),
        Some(fixture.user.as_str()),
        &fixture.dir,
    ));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    test.write_text("Write what the Trello card says.");
    test.press_key(Key::Enter);

    // The card reaches the document, comments and all.
    eventually(&mut test, "the card in the document", |screen| {
        screen.contains("Ship the connector")
    });
    eventually(&mut test, "the card's comment in the document", |screen| {
        screen.contains("Blocked on review")
    });

    // The chat names the card the block came from, which is the citation the run can give.
    eventually(&mut test, "the source in the chat", |screen| {
        screen.contains("Written from") && screen.contains(CARD)
    });
}
