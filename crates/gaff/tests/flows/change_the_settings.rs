use crate::support;

use std::fs;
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

// The one subscription the server sends, so the menu and the form read as a person sees them.
const PROVIDER: &str = "OpenCode Go";
// The catalog the app reads when the form opens. A flow keeps its own, so the list is the test's.
const CATALOG: &str = r#"{"opencode-go":{"models":{"glm-5.3":{"name":"GLM-5.3","tool_call":true,"modalities":{"output":["text"]},"reasoning_options":[{"type":"effort","values":["low","high"]}]},"beam-contributor":{"name":"Beam Contributor","tool_call":true,"modalities":{"output":["text"]}}}}}"#;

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
            && screen.contains(text(Message::NoAgentsYet).as_ref())
            && screen.contains(text(Message::AddAgent).as_ref())
    });

    test.press_key(Key::Escape);

    eventually(&mut test, "the workspace again", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
            && !screen.contains(text(Message::NoAgentsYet).as_ref())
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
        http::agent::create(
            &base,
            &http::agent::Form {
                provider: "opencode-go",
                name: "gaffbot",
                model: "glm-5.3",
                effort: None,
                instructions: Some("Write a short block."),
                key: Some("sk-device-1234"),
            },
        )
        .await
        .expect("the agent settings");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    gear(&mut test);

    eventually(&mut test, "the agent's row", |screen| {
        screen.contains("gaffbot")
    });

    press_label(&mut test, text(Message::Edit).as_ref());

    // A key the device holds opens masked, so it never reads over a shoulder.
    let masked = eventually(&mut test, "the agent form", |screen| {
        screen.contains(text(Message::ApiKey).as_ref())
    });
    assert!(
        !masked.contains("sk-device-1234"),
        "the key opens in sight:\n{masked}"
    );
    // The key lands from the device a moment after the form opens, under dots.
    eventually(&mut test, "the eye to offer to show the key", |screen| {
        screen.contains(text(Message::ShowKey).as_ref())
    });

    press_label(&mut test, text(Message::ShowKey).as_ref());

    let shown = eventually(&mut test, "the eye to offer to hide the key", |screen| {
        screen.contains(text(Message::HideKey).as_ref())
    });
    assert!(shown.contains(text(Message::HideKey).as_ref()), "{shown}");

    press_label(&mut test, text(Message::Save).as_ref());

    // Save puts the form away, and the key never reaches the row it leaves.
    let saved = eventually(&mut test, "the agent's row", |screen| {
        screen.contains("gaffbot") && !screen.contains(text(Message::ApiKey).as_ref())
    });
    assert!(
        !saved.contains("sk-device-1234"),
        "the key stayed in sight after Save:\n{saved}"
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

    // A device with no agent adds one, and the form it opens starts on a blank key.
    press_label(&mut test, text(Message::AddAgent).as_ref());
    press_label(&mut test, PROVIDER);

    eventually(&mut test, "the agent form", |screen| {
        screen.contains(text(Message::ApiKey).as_ref())
    });

    assert!(
        support::point_by_label(&mut test, text(Message::HideKey).as_ref()).is_some(),
        "the eye offers to show a key the device does not hold"
    );

    drop(server);
}

#[test]
fn add_agent_offers_the_subscription_then_saves_the_agent_it_forms() {
    shows(
        "Add agent offers the subscription, the form takes a name, a model and a key, and the agent lands in the list with its model and effort.",
    );

    let dir = temp_dir("agent-add");
    // The catalog stands on the device, and a fresh read gets nothing back.
    fs::write(dir.join("models.json"), CATALOG).expect("the catalog");

    let server = Server::spawn_with(
        &dir,
        &[("GAFF_MODELS_API", "http://127.0.0.1:9/api.json".into())],
    );

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    gear(&mut test);

    eventually(&mut test, "the empty agent page", |screen| {
        screen.contains(text(Message::NoAgentsYet).as_ref())
    });

    press_label(&mut test, text(Message::AddAgent).as_ref());

    // The menu shows the subscription, and a press on it opens the form under that name.
    eventually(&mut test, "the subscription in the menu", |screen| {
        screen.contains(PROVIDER)
    });

    press_label(&mut test, PROVIDER);

    let opened = eventually(&mut test, "the new agent's form", |screen| {
        screen.contains(text(Message::ChooseModel).as_ref())
            && screen.contains(text(Message::ApiKey).as_ref())
    });
    assert!(
        opened.contains(&format!("{} {PROVIDER} agent", "New")),
        "the form does not name the subscription it adds under:\n{opened}"
    );

    support::click_field(&mut test, text(Message::Name).as_ref());
    support::keyboard(&mut test, "the name field");
    test.write_text("Scribe");

    // The catalog a form opens comes from the device, and the box lists it by name.
    press_label(&mut test, text(Message::ChooseModel).as_ref());

    eventually(&mut test, "the models the form offers", |screen| {
        screen.contains("GLM-5.3")
    });

    press_label(&mut test, "GLM-5.3");

    // The effort stands for a model with levels, and opens on the model's own default.
    let levels = eventually(&mut test, "the effort the model lists", |screen| {
        screen.contains(text(Message::Effort).as_ref())
    });
    assert!(
        levels.contains(text(Message::ModelDefault).as_ref()),
        "{levels}"
    );

    // The row fades in, so the flow lets it arrive before the next box takes the keyboard.
    support::poll_some(&mut test);

    // The box opens the default and the levels the model lists, and takes what a person presses.
    press_label(&mut test, text(Message::ModelDefault).as_ref());

    eventually(&mut test, "the levels the model lists", |screen| {
        screen.contains("Low") && screen.contains("High")
    });

    // The list fades in, so the flow lets it arrive before it presses a level.
    support::poll_some(&mut test);

    press_label(&mut test, "High");

    eventually(&mut test, "the level the form took", |screen| {
        screen.contains("High") && !screen.contains("Low")
    });

    support::click_field(&mut test, text(Message::ApiKey).as_ref());
    support::keyboard(&mut test, "the key field");
    test.write_text("sk-device-1234");

    press_label(&mut test, text(Message::Save).as_ref());

    // The form goes, and the row it saved shows what the agent runs and at what effort.
    let saved = eventually(&mut test, "the agent's row", |screen| {
        screen.contains("Scribe") && !screen.contains(text(Message::ApiKey).as_ref())
    });
    assert!(
        saved.contains("GLM-5.3 · High"),
        "the row does not say the model and the level the flow took:\n{saved}"
    );

    drop(server);
}

#[test]
fn escape_over_the_form_puts_the_form_away_and_leaves_the_page() {
    shows("Escape closes the agent form first, and the page stands until the next press.");

    let dir = temp_dir("settings-form-escape");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    gear(&mut test);

    eventually(&mut test, "the empty agent page", |screen| {
        screen.contains(text(Message::NoAgentsYet).as_ref())
    });

    press_label(&mut test, text(Message::AddAgent).as_ref());

    eventually(&mut test, "the subscription in the menu", |screen| {
        screen.contains(PROVIDER)
    });

    press_label(&mut test, PROVIDER);

    eventually(&mut test, "the new agent's form", |screen| {
        screen.contains(text(Message::ApiKey).as_ref())
    });

    test.press_key(Key::Escape);

    eventually(&mut test, "the page without its form", |screen| {
        screen.contains(text(Message::NoAgentsYet).as_ref())
            && !screen.contains(text(Message::ApiKey).as_ref())
    });

    test.press_key(Key::Escape);

    eventually(&mut test, "the workspace again", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    drop(server);
}

#[test]
fn a_window_too_short_for_the_form_scrolls_it_instead_of_cutting_it_off() {
    shows("A short window scrolls the agent form, so its boxes and Save stay in reach.");

    let dir = temp_dir("settings-short-window");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    // Short enough that the form stands taller than the window it opens in.
    let mut test = support::sized(begin(Some(&base), Some(user.as_str()), &dir), (720., 360.));

    gear(&mut test);

    eventually(&mut test, "the empty agent page", |screen| {
        screen.contains(text(Message::NoAgentsYet).as_ref())
    });

    press_label(&mut test, text(Message::AddAgent).as_ref());

    eventually(&mut test, "the subscription in the menu", |screen| {
        screen.contains(PROVIDER)
    });

    press_label(&mut test, PROVIDER);

    eventually(&mut test, "the new agent's form", |screen| {
        screen.contains(text(Message::ApiKey).as_ref())
    });

    // The form keeps its box shapes inside the window, and Save is still on screen.
    let save = support::point_by_label(&mut test, text(Message::Save).as_ref())
        .expect("Save stands on the screen");

    assert!(
        save.1 < 360.,
        "Save stands at {} in a window 360 tall",
        save.1
    );

    // The key's box stands below the fold, and a wheel over the form brings it in.
    let before =
        support::box_of(&mut test, text(Message::ApiKey).as_ref()).expect("the key's label");

    assert!(
        before.1 > 300.,
        "the key already stands in sight at {} without a scroll",
        before.1
    );

    support::wheel(&mut test, (164., 250.), -200.);
    support::poll_some(&mut test);

    let after =
        support::box_of(&mut test, text(Message::ApiKey).as_ref()).expect("the key's label");

    assert!(
        after.1 < before.1,
        "the form did not scroll: the key stands at {} then {}",
        before.1,
        after.1
    );

    drop(server);
}

#[test]
fn two_agents_stand_in_the_list_and_the_trash_takes_one_away() {
    shows(
        "Two agents stand under their subscription with the model each runs, and Remove takes one.",
    );

    let dir = temp_dir("agent-two");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    sync::runtime().block_on(async {
        for (name, model, effort) in [
            ("Scribe", "glm-5.3", Some("high")),
            ("Reviewer", "beam-contributor", None),
        ] {
            http::agent::create(
                &base,
                &http::agent::Form {
                    provider: "opencode-go",
                    name,
                    model,
                    effort,
                    instructions: None,
                    key: Some("sk-device-1234"),
                },
            )
            .await
            .expect("an agent");
        }
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    gear(&mut test);

    // The catalog was never read here, so the rows name the ids their agents hold.
    let listed = eventually(&mut test, "both agents", |screen| {
        screen.contains("Scribe") && screen.contains("Reviewer")
    });
    assert!(
        listed.contains("glm-5.3 · High"),
        "the row does not name the model and its effort:\n{listed}"
    );
    assert!(
        listed.contains(PROVIDER),
        "the rows do not stand under their subscription:\n{listed}"
    );

    // The head's own button opens the same menu over a page that holds rows.
    press_label(&mut test, text(Message::AddAgent).as_ref());

    eventually(
        &mut test,
        "the menu over a page that holds rows",
        |screen| screen.contains(PROVIDER),
    );

    test.press_key(Key::Escape);
    settle(&mut test);

    let rows = support::boxes_by_key(&mut test, &format!("agent/{}", first_agent(&base)));
    let row = rows.first().copied().expect("the first agent's row");

    assert_eq!(
        row.3,
        f64::from(gaff::theme::space::XXXL),
        "the agent's row is not one row tall"
    );

    // The trash asks first, and the card shows the agent it would remove.
    press_label(&mut test, text(Message::Remove).as_ref());

    let asked = eventually(&mut test, "the remove confirm", |screen| {
        screen.contains("Remove \u{201c}Scribe\u{201d}?")
    });
    assert!(
        asked.contains(text(Message::Irreversible).as_ref()),
        "{asked}"
    );

    let button = support::boxes_by_key(&mut test, "confirm-delete");
    let at = button.first().copied().expect("the confirm's own button");

    test.click_cursor((at.0 + at.2 / 2., at.1 + at.3 / 2.));

    let left = eventually(&mut test, "the one agent left", |screen| {
        screen.contains("Reviewer") && !screen.contains("Scribe")
    });
    assert!(left.contains("beam-contributor"), "{left}");

    drop(server);
}

// The agents as the server holds them, in the order a run reads them.
fn first_agent(base: &str) -> String {
    let agents = sync::runtime()
        .block_on(async { http::agent::list(base).await })
        .expect("the agent list");

    agents.agents[0].id.to_string()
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

        // An agent with the two a run needs, so the chat shows its own title beside the brand.
        http::agent::create(
            &base,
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
