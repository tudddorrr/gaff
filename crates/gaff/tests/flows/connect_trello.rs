use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::support::{
    self, Server, Stub, begin, boxes_by_key, click_field, eventually, opened_links, press_label,
    published, runner, set_up_agent, settle, shows, temp_dir,
};
use gaff::http;
use gaff::http::connector::Source;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

// The module the server loads first, so its requests reach the stub instead of Trello's server.
const FAKE: &str = concat!(
    "file://",
    env!("CARGO_MANIFEST_DIR"),
    "/../../server/test/fake-mcp.ts"
);
// The one card the stub server holds, as the link a person pastes.
const CARD: &str = "https://trello.com/c/aBc12XyZ";
// The name the person gives the account, so two rows would read apart.
const NAME: &str = "Work";
// The one preset service the menu offers first, by the name the server gives it.
const SERVICE: &str = "Trello";
const CUSTOM: &str = "Custom MCP";
const URL_LABEL: &str = "Server URL";
const TOKEN_LABEL: &str = "Access token";
// The token the token-taking stub accepts, and one it refuses.
const TOKEN: &str = "stub-token";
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
    let trello = Stub::spawn(
        "test/stub-mcp.ts",
        &[("STUB_MCP_RESOURCE", "https://mcp.trello.com/v1".to_string())],
    );
    let model = Stub::spawn("test/stub-model.ts", &[("STUB_CARD", CARD.to_string())]);
    let server = Server::spawn_with(
        &dir,
        &[
            ("NODE_OPTIONS", format!("--import={FAKE}")),
            ("STUB_MCP", trello.url.clone()),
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

/// Walks the sign-in the way a browser does: the consent page redirects to this device's own
/// loopback route, which finishes the connector.
fn land(base: &str, url: &str) {
    sync::runtime().block_on(async {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("an http client");

        let consent = client.get(url).send().await.expect("the consent page");

        let location = consent
            .headers()
            .get("location")
            .and_then(|one| one.to_str().ok())
            .unwrap_or_default()
            .to_string();

        // The landing place is this device's own loopback route, which is a whole address.
        let target = if location.starts_with("http") {
            location
        } else {
            format!("{base}{location}")
        };

        let landing = client
            .get(target)
            .send()
            .await
            .expect("the sign-in landing");

        assert!(landing.status().is_success(), "the sign-in did not land");
    });
}

/// A connector the server already holds, signed in through the browser, so a flow covers the row
/// without the dialog.
fn seed_connector(base: &str) {
    let values = BTreeMap::new();
    let connector = sync::runtime()
        .block_on(async { http::connector::create(base, Source::Trello).await })
        .expect("a new connector");

    sync::runtime()
        .block_on(async { http::connector::save(base, &connector.id, NAME, &values).await })
        .expect("the saved connector");

    let url = sync::runtime()
        .block_on(async { http::connector::authorize(base, &connector.id, &values).await })
        .expect("the sign-in url");

    land(base, &url);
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
fn the_add_menu_lines_up_and_opens_the_trello_sign_in() {
    shows(
        "Add connector names Trello and the MCP server, its menu ends on the button's edge, and the Trello dialog opens on its sign-in step.",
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
        screen.contains(SERVICE) && screen.contains(CUSTOM)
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

    // The Trello dialog asks for no box but the name, because its server's address never
    // changes, and Connect is the one press that reaches it.
    eventually(&mut test, "the connect dialog", |screen| {
        screen.contains("New Trello connector") && screen.contains(text(Message::Connect).as_ref())
    });

    let fields = boxes_by_key(&mut test, "field-input");

    assert_eq!(
        fields.len(),
        1,
        "the dialog draws a box that is not the name"
    );
    assert!(
        !boxes_by_key(&mut test, "connect-connector").is_empty(),
        "the dialog draws no Connect button"
    );
    assert!(
        boxes_by_key(&mut test, "check-connector").is_empty(),
        "the dialog draws a Check button"
    );
}

#[test]
fn the_connector_dialog_signs_in_through_the_browser_and_saves() {
    shows(
        "The dialog checks the server, Connect opens the sign-in in the browser, the row answers once the sign-in lands, and Save keeps the connected row.",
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

    eventually(&mut test, "the sign-in dialog", |screen| {
        screen.contains("New Trello connector")
    });

    click_field(&mut test, text(Message::Name).as_ref());
    settle(&mut test);
    test.write_text(NAME);

    // Save stands shut until Connect finishes, so a press before it lands saves nothing.
    press_label(&mut test, text(Message::Save).as_ref());
    settle(&mut test);

    assert!(
        support::screen(&mut test).contains(text(Message::Connect).as_ref()),
        "Save closed the dialog before any sign-in"
    );

    press_label(&mut test, text(Message::Connect).as_ref());

    // The browser is pointed at the server's own consent page, and comes back to this device.
    let deadline = Instant::now() + support::PATIENCE;
    let mut opened = opened_links(&mut test);

    while opened.is_empty() && Instant::now() < deadline {
        test.poll_n(support::STEP, 5);

        opened = opened_links(&mut test);
    }

    assert_eq!(opened.len(), 1, "the sign-in was not opened: {opened:?}");
    assert!(
        opened[0].contains("code_challenge_method=S256")
            && opened[0].contains(&urlencode("http://127.0.0.1")),
        "the sign-in does not carry its proof and landing place: {}",
        opened[0]
    );

    // Until the browser lands, the row is still waiting for its sign-in, never connected.
    eventually(&mut test, "the waiting line", |screen| {
        screen.contains(text(Message::WaitingToConnect).as_ref())
    });
    assert!(
        !support::screen(&mut test).contains(text(Message::Connected).as_ref()),
        "the dialog said connected before the sign-in landed"
    );

    // A press outside the dialog leaves it open, so a stray click on the way back from the
    // browser keeps the sign-in.
    test.click_cursor(support::EMPTY_ROOM);
    settle(&mut test);

    assert!(
        support::screen(&mut test).contains(text(Message::Connect).as_ref()),
        "a press outside closed the dialog"
    );

    land(&fixture.base, &opened[0]);

    eventually(&mut test, "the row to answer", |screen| {
        screen.contains(text(Message::Connected).as_ref())
    });

    press_label(&mut test, text(Message::Save).as_ref());

    // The name is already in the form, so wait for the dialog to go to know the save answered.
    eventually(&mut test, "the saved row", |screen| {
        screen.contains(NAME) && !screen.contains(text(Message::Save).as_ref())
    });
}

#[test]
fn a_custom_server_takes_its_address_and_a_token_the_dialog_learns() {
    shows(
        "A custom MCP server takes its address, a wrong token is refused under the box the server asked for, and a right one connects and saves.",
    );

    let fixture = fixture("trello-token");
    let keyed = Stub::spawn(
        "test/stub-mcp.ts",
        &[("STUB_MCP_AUTH", "token".to_string())],
    );
    let address = format!("{}/v1", keyed.url);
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
        screen.contains(CUSTOM)
    });
    press_label(&mut test, CUSTOM);

    eventually(&mut test, "the custom dialog", |screen| {
        screen.contains("New Custom MCP connector") && screen.contains(URL_LABEL)
    });

    click_field(&mut test, text(Message::Name).as_ref());
    settle(&mut test);
    test.write_text(NAME);

    click_field(&mut test, URL_LABEL);
    settle(&mut test);
    test.write_text(&address);

    // Connect asks the server what it needs, and the token box stands when the server wants one.
    press_label(&mut test, text(Message::Connect).as_ref());

    eventually(&mut test, "the token box", |screen| {
        screen.contains(TOKEN_LABEL)
    });

    click_field(&mut test, TOKEN_LABEL);
    settle(&mut test);
    test.write_text(WRONG);

    // A token the server refuses says so under its own box, before anything is saved.
    press_label(&mut test, text(Message::Connect).as_ref());

    eventually(&mut test, "the refusal under the token box", |screen| {
        screen.contains("Custom MCP refused the token (401).")
    });

    click_field(&mut test, TOKEN_LABEL);
    settle(&mut test);

    for _ in 0..WRONG.len() {
        test.press_key(Key::Backspace);
    }

    test.write_text(TOKEN);

    press_label(&mut test, text(Message::Connect).as_ref());

    eventually(&mut test, "Connect to answer", |screen| {
        screen.contains(text(Message::Connected).as_ref())
    });

    press_label(&mut test, text(Message::Save).as_ref());

    eventually(&mut test, "the saved row", |screen| {
        screen.contains(NAME) && !screen.contains(text(Message::Save).as_ref())
    });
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
fn asking_the_agent_reads_the_card_into_the_document() {
    shows(
        "With the connector signed in, an ask reads the Trello card into the document and names the card it came from.",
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

// The share of a url the query takes, so a landing place in it can be found whole.
fn urlencode(value: &str) -> String {
    let mut out = String::new();

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }

    out
}
