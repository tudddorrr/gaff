use std::time::{Duration, Instant};

use gaff::headless::Window;

use super::{PATIENCE, STEP};

/// One wait: the deadline, the pump and the timeout panic live here, so each waiter only says
/// what it reads and what to show when the wait runs out.
fn wait_for<T>(
    test: &mut Window,
    times: u32,
    mut found: impl FnMut(&mut Window) -> Option<T>,
    mut timeout: impl FnMut(&mut Window) -> !,
) -> T {
    let deadline = Instant::now() + PATIENCE;

    loop {
        if let Some(value) = found(test) {
            return value;
        }

        if Instant::now() > deadline {
            timeout(test);
        }

        test.poll_n(STEP, times);
    }
}

/// The same wait, over the tree's own words.
pub fn tree_eventually(test: &mut Window, what: &str, check: impl Fn(&str) -> bool) -> String {
    wait_for(
        test,
        5,
        |test| {
            let seen = super::tree_labels(test).join("\n");

            check(&seen).then_some(seen)
        },
        |test| {
            let seen = super::tree_labels(test).join("\n");

            panic!("timed out waiting for {what}. The tree reads:\n{seen}")
        },
    )
}

/// The same wait, over the labels the window draws.
pub fn eventually_labels(test: &mut Window, what: &str, check: impl Fn(&str) -> bool) -> String {
    wait_for(
        test,
        5,
        |test| {
            let seen = super::texts(test).join("\n");

            check(&seen).then_some(seen)
        },
        |test| {
            let seen = super::texts(test).join("\n");

            panic!("timed out waiting for {what}. The labels read:\n{seen}")
        },
    )
}

/// Pumps the window until the screen shows what the flow waits for.
pub fn eventually(test: &mut Window, what: &str, check: impl Fn(&str) -> bool) -> String {
    wait_for(
        test,
        5,
        |test| {
            let seen = super::screen(test);

            check(&seen).then_some(seen)
        },
        |test| {
            let seen = super::screen(test);

            panic!("timed out waiting for {what}. The screen shows:\n{seen}")
        },
    )
}

/// Pumps the window until the keyed element stands, then answers the words on screen.
pub fn eventually_key(test: &mut Window, key: &str, what: &str) -> String {
    wait_for(
        test,
        5,
        |test| test.inner.find(key).map(|_| ()),
        |test| {
            panic!(
                "{what} never showed. The screen reads:\n{}",
                super::screen(test)
            )
        },
    );

    super::screen(test)
}

/// Waits for the field named this to hold the keyboard.
pub fn keyboard_named(test: &mut Window, name: &str, what: &str) -> String {
    wait_for(
        test,
        1,
        |test| {
            test.inner
                .elements()
                .into_iter()
                .find(|info| {
                    info.focused
                        && !info.exiting
                        && info.role == "textbox"
                        && info.accessible_name.as_deref() == Some(name)
                })
                .map(|info| info.path)
        },
        |_| panic!("{what} never took the keyboard"),
    )
}

/// Waits for a field under this key to hold the keyboard.
pub fn keyboard_on(test: &mut Window, key: &str, what: &str) -> String {
    wait_for(
        test,
        1,
        |test| {
            test.inner
                .elements()
                .into_iter()
                .find(|info| {
                    info.focused && !info.exiting && info.path.split('/').any(|part| part == key)
                })
                .map(|info| info.path)
        },
        |_| panic!("{what} never took the keyboard"),
    )
}

/// Pumps the window while the server catches up, then answers what the check found.
pub fn until<T>(test: &mut Window, what: &str, mut check: impl FnMut() -> Option<T>) -> T {
    wait_for(
        test,
        5,
        |_| check(),
        |_| panic!("timed out waiting for {what}"),
    )
}

/// Lets the window run its tasks for a moment, so a timer inside the app can fire.
pub fn poll_some(test: &mut Window) {
    test.poll(Duration::from_millis(20), Duration::from_millis(300));
}

/// Rests on a control until its tooltip shows, then answers the words the tooltip draws.
pub fn tooltip(test: &mut Window, what: &str) -> String {
    wait_for(
        test,
        10,
        |test| {
            test.inner
                .help_tooltip()
                .map(|(words, _)| words.to_string())
        },
        |_| panic!("{what} never showed its tooltip"),
    )
}

/// Pumps the window until the check answers over the window itself, naming what it waited for.
pub fn when<T>(
    test: &mut Window,
    what: &str,
    mut check: impl FnMut(&mut Window) -> Option<T>,
) -> T {
    wait_for(
        test,
        5,
        |test| check(test),
        |_| panic!("timed out waiting for {what}"),
    )
}
