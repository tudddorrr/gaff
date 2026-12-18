use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use crate::support::{
    self, Server, answers, begin, boxes_by_key, click_field, eventually, opened_links, press_label,
    runner, settle, shows, temp_dir,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

const SERVER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server");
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
// The boxes carry Trello's own words, which the service sends beside the row.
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

// A stub that prints its own url, so a flow reaches it instead of a model or a board.
struct Stub {
    child: Child,
    url: String,
}

impl Stub {
    fn spawn(script: &str, env: &[(&str, &str)]) -> Self {
        let mut command = Command::new("node");

        command
            .arg(script)
            .current_dir(SERVER)
            .envs(env.iter().copied())
            .stdout(Stdio::piped());

        let mut child = command.spawn().expect("node runs the stub");
        let stdout = child.stdout.take().expect("the stub prints its url");
        let mut line = String::new();

        BufReader::new(stdout)
            .read_line(&mut line)
            .expect("the stub url");

        Self {
            child,
            url: line.trim().to_string(),
        }
    }
}

impl Drop for Stub {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn published(dir: &Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

#[test]
fn adding_a_trello_connector_brings_a_card_into_the_document() {
    shows(
        "A Trello connector is added in settings. The card the person names lands in the document, and the chat names the card it came from.",
    );

    let dir = temp_dir("trello-connector");
    let trello = Stub::spawn("test/stub-trello.ts", &[]);
    let model = Stub::spawn("test/stub-model.ts", &[("STUB_CARD", CARD)]);
    // The app reads no env var: the harness rewrites the one host it calls, before it loads.
    let server = Server::spawn_with(
        &dir,
        &[
            ("NODE_OPTIONS", format!("--import={FAKE}")),
            ("STUB_TRELLO", trello.url.clone()),
            ("GAFF_MODEL_API", model.url.clone()),
        ],
    );

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    // The agent is set up behind the page, so the flow shows the connector and the read.
    sync::runtime().block_on(async {
        http::agent::create(
            &base,
            &http::agent::Form {
                provider: "opencode-go",
                name: "You",
                model: "stub",
                effort: None,
                instructions: Some("Write what the card says."),
                key: Some("sk-stub"),
            },
        )
        .await
        .expect("the agent settings");

        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });

    // The gear opens settings, and the rail's second page holds the connectors.
    press_label(&mut test, text(Message::Settings).as_ref());

    eventually(&mut test, "the connectors page in the rail", |screen| {
        screen.contains(text(Message::Connectors).as_ref())
    });

    press_label(&mut test, text(Message::Connectors).as_ref());
    settle(&mut test);

    eventually(&mut test, "the empty connectors page", |screen| {
        screen.contains(text(Message::NoConnectorsYet).as_ref())
    });

    // Add connector names the services a row can be added for, and the choice opens its dialog.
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

    let opened = opened_links(&mut test);

    assert_eq!(
        opened,
        vec!["https://trello.com/apps/admin/new".to_string()],
        "step 1 does not open the Power-Ups page"
    );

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

    // The refused key goes and the right one takes its place, and the check answers.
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

    // The trash asks first, and the card says only that it cannot be undone.
    press_label(&mut test, text(Message::Remove).as_ref());

    let asked = eventually(&mut test, "the remove confirm", |screen| {
        screen.contains("Remove “Work”?")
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
    settle(&mut test);

    // Save puts both secrets back under dots, so neither reads over a shoulder.
    let saved = support::texts(&mut test).join("\n");

    assert!(
        !saved.contains(KEY),
        "the key stayed in sight after Save:\n{saved}"
    );
    assert!(
        !saved.contains(TOKEN),
        "the token stayed in sight after Save:\n{saved}"
    );

    test.press_key(Key::Escape);

    eventually(&mut test, "the workspace again", |screen| {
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
    settle(&mut test);

    drop(model);
    drop(server);
    drop(trello);
}
