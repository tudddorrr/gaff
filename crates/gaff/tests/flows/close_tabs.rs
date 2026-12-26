use crate::support;
use crate::support::{
    Server, begin, click, click_field, eventually, eventually_labels, keyboard_named, keyboard_on,
    point_by_label, published, runner, settle, shows, temp_dir, when,
};
use gaff::http;
use gaff::keys::{self, Action, TabAction};
use gaff::sync;
use gaff::text::{Message, labelled, text};
use rune::{Key, KeyPlatform, PopupEntry};

fn close_label(name: &str) -> String {
    text(Message::CloseTab {
        name: name.to_owned(),
    })
    .into_owned()
}

fn showing(test: &mut support::Window, name: &str) -> bool {
    support::field_text(test, text(Message::Title).as_ref()).as_deref() == Some(name)
}

fn create(base: &str, names: &[&str]) {
    sync::runtime().block_on(async {
        for name in names {
            http::documents::create(base, name, None)
                .await
                .expect("a document");
        }
    });
}

#[test]
fn the_tab_chords_close_reopen_and_leave_the_empty_workspace() {
    shows(
        "Cmd+W or Ctrl+W closes the tab in force, the last tab leaves the empty workspace, and the reopen chord brings the last closed tab back.",
    );

    let dir = temp_dir("close-chords");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    create(&base, &["Plan", "Ideas", "Notes"]);

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the three rows", |labels| {
        labels.contains("Plan") && labels.contains("Ideas") && labels.contains("Notes")
    });

    click(&mut test, "Plan");
    click(&mut test, "Ideas");
    click(&mut test, "Notes");
    when(&mut test, "Notes to open", |test| {
        showing(test, "Notes").then_some(())
    });

    // The pane holds the keyboard, and the chord still closes the tab it shows.
    support::press_first_block(&mut test);
    keyboard_named(
        &mut test,
        text(Message::Document).as_ref(),
        "the body field",
    );

    support::press_keys(&mut test, TabAction::Close.chord());
    when(&mut test, "the tab beside to show", |test| {
        showing(test, "Ideas").then_some(())
    });
    assert!(
        point_by_label(&mut test, &close_label("Notes")).is_none(),
        "the close chord left the closed tab in the bar"
    );
    assert!(
        point_by_label(&mut test, &close_label("Ideas")).is_some(),
        "the tab beside lost its close mark"
    );

    support::press_keys(&mut test, TabAction::Reopen.chord());
    when(&mut test, "the closed tab to come back", |test| {
        showing(test, "Notes").then_some(())
    });
    assert!(
        point_by_label(&mut test, &close_label("Notes")).is_some(),
        "the reopened tab took no place in the bar"
    );

    // One closed tab is remembered, so a second press finds nothing to bring back.
    support::press_keys(&mut test, TabAction::Reopen.chord());
    settle(&mut test);
    assert!(
        showing(&mut test, "Notes"),
        "the second reopen changed the document in force"
    );
    assert_eq!(
        test.inner.state.tabs.len(),
        3,
        "the second reopen added a tab it did not remember"
    );

    // Deleting the remembered document clears it, so the reopen chord finds nothing.
    support::press_keys(&mut test, TabAction::Close.chord());
    when(&mut test, "Ideas beside the last tab", |test| {
        showing(test, "Ideas").then_some(())
    });
    let notes_id = test
        .inner
        .state
        .documents
        .iter()
        .find(|document| document.title == "Notes")
        .expect("Notes")
        .id
        .clone();
    support::right_click(&mut test, "Notes");
    test.sync_and_update();
    test.resolve_popup(Some("delete")).expect("the delete pick");
    eventually(&mut test, "the delete confirm", |screen| {
        screen.contains(
            text(Message::DeleteTitle {
                name: "Notes".to_owned(),
            })
            .as_ref(),
        )
    });
    let confirm = support::boxes_by_key(&mut test, "confirm-delete");
    let at = confirm
        .first()
        .copied()
        .expect("the confirm's delete button");
    test.click_cursor((at.0 + at.2 / 2., at.1 + at.3 / 2.));
    when(&mut test, "Notes to leave the window", |test| {
        (test.inner.state.tabs.len() == 2
            && !test
                .inner
                .state
                .documents
                .iter()
                .any(|document| document.id == notes_id))
        .then_some(())
    });

    support::press_keys(&mut test, TabAction::Reopen.chord());
    settle(&mut test);
    assert!(
        test.inner.state.tabs.len() == 2 && showing(&mut test, "Ideas"),
        "the reopen chord brought back a deleted document"
    );

    support::press_keys(&mut test, TabAction::Close.chord());
    when(&mut test, "Plan as the last tab", |test| {
        showing(test, "Plan").then_some(())
    });
    support::press_keys(&mut test, TabAction::Close.chord());
    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::PickDocument).as_ref())
    });
    assert!(
        test.inner.state.tabs.is_empty() && test.inner.state.open.is_none(),
        "the last tab did not leave the empty workspace"
    );

    support::press_keys(&mut test, TabAction::Close.chord());
    settle(&mut test);
    assert!(
        support::screen(&mut test).contains(text(Message::PickDocument).as_ref()),
        "the close chord changed the empty workspace"
    );

    drop(server);
}

#[test]
fn the_close_chord_waits_for_fields_a_confirm_and_settings() {
    shows(
        "Cmd+W waits in the title, a name field and a confirm, and does nothing on the settings page.",
    );

    let dir = temp_dir("close-waits");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    create(&base, &["Plan", "Ideas"]);

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "both rows", |labels| {
        labels.contains("Plan") && labels.contains("Ideas")
    });

    click(&mut test, "Plan");
    click(&mut test, "Ideas");
    when(&mut test, "Ideas to open", |test| {
        showing(test, "Ideas").then_some(())
    });

    click_field(&mut test, text(Message::Title).as_ref());
    keyboard_named(&mut test, text(Message::Title).as_ref(), "the title field");
    support::press_keys(&mut test, TabAction::Close.chord());
    settle(&mut test);
    assert!(
        point_by_label(&mut test, &close_label("Ideas")).is_some(),
        "the close chord closed the tab while the title held the keyboard"
    );
    test.press_key(Key::Enter);
    settle(&mut test);

    support::press_keys(&mut test, keys::settings_chord());
    eventually(&mut test, "the settings page", |screen| {
        screen.contains(text(Message::Agents).as_ref())
    });
    support::press_keys(&mut test, TabAction::Close.chord());
    settle(&mut test);
    assert!(
        test.inner.state.settings && test.inner.state.tabs.len() == 2,
        "the close chord acted on the settings page"
    );
    test.press_key(Key::Escape);
    settle(&mut test);

    click(&mut test, "Plan");
    when(&mut test, "Plan to open", |test| {
        showing(test, "Plan").then_some(())
    });
    support::press_chord(&mut test, Action::Rename);
    keyboard_on(&mut test, "rename", "the name field");
    support::press_keys(&mut test, TabAction::Close.chord());
    settle(&mut test);
    assert!(
        test.inner.state.tabs.len() == 2
            && point_by_label(&mut test, &close_label("Plan")).is_some(),
        "the close chord closed the tab while a name field held the keyboard"
    );
    test.press_key(Key::Escape);
    settle(&mut test);

    support::press_chord(&mut test, Action::Delete);
    eventually(&mut test, "the delete confirm", |screen| {
        screen.contains(
            text(Message::DeleteTitle {
                name: "Plan".to_owned(),
            })
            .as_ref(),
        )
    });
    support::press_keys(&mut test, TabAction::Close.chord());
    settle(&mut test);
    assert!(
        test.inner.state.tabs.len() == 2
            && support::screen(&mut test).contains(
                text(Message::DeleteTitle {
                    name: "Plan".to_owned(),
                })
                .as_ref(),
            ),
        "the close chord closed the tab or the confirm while the confirm stood"
    );
    test.press_key(Key::Escape);
    settle(&mut test);

    drop(server);
}

#[test]
fn a_tab_menu_closes_the_pressed_tab_and_the_others() {
    shows(
        "Right-pressing a tab opens Close tab and Close other tabs; Close other tabs keeps the pressed tab, and a lone tab's menu holds Close tab alone.",
    );

    let dir = temp_dir("close-menu");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    create(&base, &["Plan", "Ideas", "Notes"]);

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the three rows", |labels| {
        labels.contains("Plan") && labels.contains("Ideas") && labels.contains("Notes")
    });

    click(&mut test, "Plan");
    click(&mut test, "Ideas");
    click(&mut test, "Notes");
    when(&mut test, "Notes to open", |test| {
        showing(test, "Notes").then_some(())
    });

    let ideas_id = test
        .inner
        .state
        .documents
        .iter()
        .find(|document| document.title == "Ideas")
        .expect("Ideas")
        .id
        .clone();
    let notes_id = test
        .inner
        .state
        .documents
        .iter()
        .find(|document| document.title == "Notes")
        .expect("Notes")
        .id
        .clone();
    let plan_id = test
        .inner
        .state
        .documents
        .iter()
        .find(|document| document.title == "Plan")
        .expect("Plan")
        .id
        .clone();

    let ideas = point_by_label(&mut test, "Ideas").expect("the Ideas tab");
    test.right_click_cursor(ideas);
    test.sync_and_update();
    let ids: Vec<String> = test
        .popup_menu()
        .expect("the tab menu")
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            PopupEntry::Item(item) => Some(item.id().to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(ids, ["close-tab", "close-other-tabs"]);

    test.resolve_popup(Some("close-tab")).expect("the pick");
    settle(&mut test);
    assert_eq!(
        test.inner.state.tabs.len(),
        2,
        "Close tab left the pressed tab in the bar"
    );
    assert!(
        !test.inner.state.tabs.contains(&ideas_id),
        "Close tab left the pressed document in the bar"
    );
    assert!(
        showing(&mut test, "Notes"),
        "Close tab on an inactive tab took the pane off the document in force"
    );

    let plan = point_by_label(&mut test, "Plan").expect("the Plan tab");
    test.right_click_cursor(plan);
    test.sync_and_update();
    let ids: Vec<String> = test
        .popup_menu()
        .expect("the tab menu")
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            PopupEntry::Item(item) => Some(item.id().to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(ids, ["close-tab", "close-other-tabs"]);

    test.resolve_popup(Some("close-other-tabs"))
        .expect("the pick");
    settle(&mut test);
    when(&mut test, "the kept tab to show", |test| {
        showing(test, "Plan").then_some(())
    });
    assert_eq!(
        test.inner.state.tabs,
        vec![plan_id.clone()],
        "Close other tabs kept a second tab"
    );

    let plan = point_by_label(&mut test, "Plan").expect("the Plan tab");
    test.right_click_cursor(plan);
    test.sync_and_update();
    let ids: Vec<String> = test
        .popup_menu()
        .expect("the tab menu")
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            PopupEntry::Item(item) => Some(item.id().to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(ids, ["close-tab"]);
    test.resolve_popup(None).expect("the dismiss");
    settle(&mut test);

    support::press_keys(&mut test, TabAction::Reopen.chord());
    when(&mut test, "the tab in force to come back", |test| {
        showing(test, "Notes").then_some(())
    });
    assert_eq!(
        test.inner.state.tabs.len(),
        2,
        "reopening the closed tab took the kept tab away"
    );

    // Close other tabs on the tab in force remembers the last tab beside it.
    click(&mut test, "Plan");
    when(&mut test, "Plan to show", |test| {
        showing(test, "Plan").then_some(())
    });
    let plan = point_by_label(&mut test, "Plan").expect("the Plan tab");
    test.right_click_cursor(plan);
    test.sync_and_update();
    test.resolve_popup(Some("close-other-tabs"))
        .expect("the pick");
    settle(&mut test);
    when(&mut test, "Plan to stay", |test| {
        showing(test, "Plan").then_some(())
    });
    assert_eq!(test.inner.state.tabs, vec![plan_id]);
    support::press_keys(&mut test, TabAction::Reopen.chord());
    when(&mut test, "the last tab beside to come back", |test| {
        showing(test, "Notes").then_some(())
    });
    assert_eq!(test.inner.state.tabs.len(), 2);

    // A document the server removes behind the window clears the remembered tab.
    support::press_keys(&mut test, TabAction::Close.chord());
    when(&mut test, "Plan to show again", |test| {
        showing(test, "Plan").then_some(())
    });
    sync::runtime().block_on(async {
        http::documents::delete(&base, &notes_id)
            .await
            .expect("the delete");
    });
    test.inner.update(|s, _| s.refresh());
    when(
        &mut test,
        "the removed document to leave the state",
        |test| {
            (test.inner.state.tabs.len() == 1
                && !test
                    .inner
                    .state
                    .documents
                    .iter()
                    .any(|document| document.id == notes_id))
            .then_some(())
        },
    );
    support::press_keys(&mut test, TabAction::Reopen.chord());
    settle(&mut test);
    assert_eq!(
        test.inner.state.tabs.len(),
        1,
        "the reopen chord brought back a document the server removed"
    );

    drop(server);
}

#[test]
fn the_close_mark_names_its_chord_on_hover() {
    shows("The close mark names its chord to a screen reader and shows it in a hover tooltip.");

    let dir = temp_dir("close-tooltip");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    create(&base, &["Plan", "Ideas"]);

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "both rows", |labels| {
        labels.contains("Plan") && labels.contains("Ideas")
    });

    click(&mut test, "Plan");
    click(&mut test, "Ideas");
    when(&mut test, "Ideas to open", |test| {
        showing(test, "Ideas").then_some(())
    });

    let label = labelled(
        &Message::CloseTab {
            name: "Ideas".to_owned(),
        },
        Some(TabAction::Close.printed()),
    );
    let at = point_by_label(&mut test, &label).expect("the close mark labelled with its chord");
    test.move_cursor(at);

    let caps = TabAction::Close.chord().keycaps_on(KeyPlatform::current());
    let expected = format!("{} {}", close_label("Ideas"), caps.join(" "));
    let tip = support::tooltip(&mut test, "the close mark's tooltip");
    assert_eq!(
        tip, expected,
        "the close mark's tooltip lost its chord: {tip:?}"
    );

    drop(server);
}
