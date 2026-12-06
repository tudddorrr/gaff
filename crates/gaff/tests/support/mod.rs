#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use freya::prelude::MouseButton;
use freya_core::elements::label::LabelElement;
use freya_core::elements::paragraph::ParagraphElement;
use freya_core::elements::rect::RectElement;
use freya_core::events::platform::{MouseEventName, PlatformEvent};
use freya_testing::TestingRunner;
use gaff::discovery;
use gaff::ui::{self, Start};

const SIZE: (f32, f32) = (1280., 720.);
// Mirrors `theme::ROW_HEIGHT`, so a band can be aimed at from a label's centre.
const ROW_HEIGHT: f64 = gaff::theme::ROW_HEIGHT as f64;

#[derive(Clone, Copy)]
pub enum Band {
    Top,
    Middle,
    Bottom,
}
const SERVER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server");
const STEP: Duration = Duration::from_millis(20);
const PATIENCE: Duration = Duration::from_secs(15);
const READY: Duration = Duration::from_secs(20);

pub struct Server {
    child: Child,
}

impl Server {
    pub fn spawn(dir: &Path) -> Self {
        let child = Command::new("node")
            .arg("src/main.ts")
            .current_dir(SERVER)
            .env("GAFF_DATA_DIR", dir)
            .env("GAFF_PORT", "0")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("node on PATH, and pnpm -C server install has run");

        Self { child }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub async fn answers(dir: &Path) {
    let deadline = Instant::now() + READY;

    while Instant::now() < deadline {
        if let Some(server) = discovery::resolve(None, dir)
            && gaff::http::health(&server.http).await
        {
            return;
        }

        tokio::time::sleep(STEP).await;
    }

    panic!("the server never answered /health");
}

pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gaff-{name}-{}", std::process::id()));

    fs::create_dir_all(&dir).unwrap();
    let _ = fs::remove_file(dir.join("state.json"));

    dir
}

pub fn begin(server: Option<&str>, user: Option<&str>, data_dir: &Path) -> Start {
    Start {
        server: server.map(str::to_string),
        user: user.map(|raw| raw.parse().expect("a user id")),
        data_dir: data_dir.to_path_buf(),
    }
}

pub fn runner(start: Start) -> TestingRunner {
    TestingRunner::new(move || ui::app(start.clone()), SIZE.into(), |_| {}, 1.0).0
}

pub fn texts(test: &mut TestingRunner) -> Vec<String> {
    test.sync_and_update();

    test.find_many(|_, element| {
        (element as &dyn std::any::Any)
            .downcast_ref::<LabelElement>()
            .map(|label| label.text.to_string())
    })
}

pub fn paragraphs(test: &mut TestingRunner) -> Vec<String> {
    test.sync_and_update();

    test.find_many(|_, element| {
        (element as &dyn std::any::Any)
            .downcast_ref::<ParagraphElement>()
            .map(|paragraph| {
                paragraph
                    .spans
                    .iter()
                    .map(|span| span.text.to_string())
                    .collect::<String>()
            })
    })
}

// The same wait, over the words in the tree rather than the whole screen.
pub fn eventually_labels(
    test: &mut TestingRunner,
    what: &str,
    check: impl Fn(&str) -> bool,
) -> String {
    let deadline = Instant::now() + PATIENCE;

    loop {
        let seen = texts(test).join("\n");

        if check(&seen) {
            return seen;
        }

        if Instant::now() > deadline {
            panic!("timed out waiting for {what}. The labels read:\n{seen}");
        }

        test.poll_n(STEP, 5);
    }
}

pub fn screen(test: &mut TestingRunner) -> String {
    let mut all = texts(test);

    all.extend(paragraphs(test));

    all.join("\n")
}

// Pumps the window until the screen shows what the flow waits for.
pub fn eventually(test: &mut TestingRunner, what: &str, check: impl Fn(&str) -> bool) -> String {
    let deadline = Instant::now() + PATIENCE;

    loop {
        let seen = screen(test);

        if check(&seen) {
            return seen;
        }

        if Instant::now() > deadline {
            panic!("timed out waiting for {what}. The screen shows:\n{seen}");
        }

        test.poll_n(STEP, 5);
    }
}

// The middle of the label that reads this text, exactly or with a mark in front of it.
pub fn point(test: &mut TestingRunner, text: &str) -> Option<(f64, f64)> {
    test.sync_and_update();

    let shown: Vec<(String, (f64, f64))> = test.find_many(|node, element| {
        let label = (element as &dyn std::any::Any).downcast_ref::<LabelElement>()?;
        let center = node.layout().area.center();

        Some((label.text.to_string(), (center.x as f64, center.y as f64)))
    });

    let exact = shown.iter().find(|(shown, _)| shown == text);
    let loose = shown.iter().find(|(shown, _)| shown.contains(text));

    exact.or(loose).map(|(_, at)| *at)
}

pub fn right_click(test: &mut TestingRunner, text: &str) {
    let point = point(test, text).unwrap_or_else(|| panic!("no label reads {text}"));

    test.send_event(PlatformEvent::Mouse {
        name: MouseEventName::MouseDown,
        cursor: point.into(),
        button: Some(MouseButton::Right),
    });
    test.send_event(PlatformEvent::Mouse {
        name: MouseEventName::MouseUp,
        cursor: point.into(),
        button: Some(MouseButton::Right),
    });
    test.sync_and_update();
}

// The left edge of the label that reads this text, exactly or with a mark in front of it.
pub fn left_of(test: &mut TestingRunner, text: &str) -> Option<f64> {
    test.sync_and_update();

    let shown: Vec<(String, f64)> = test.find_many(|node, element| {
        let label = (element as &dyn std::any::Any).downcast_ref::<LabelElement>()?;

        Some((label.text.to_string(), node.layout().area.min_x() as f64))
    });

    let exact = shown.iter().find(|(shown, _)| shown == text);
    let loose = shown.iter().find(|(shown, _)| shown.contains(text));

    exact.or(loose).map(|(_, x)| *x)
}

// Press on one row and let go over another, the way a person reorders a list.
pub fn drag(test: &mut TestingRunner, from: &str, to: &str, band: Band) {
    let start = point(test, from).unwrap_or_else(|| panic!("no label reads {from}"));
    let landing = point(test, to).unwrap_or_else(|| panic!("no label reads {to}"));
    let half = ROW_HEIGHT / 2.;
    let y = match band {
        Band::Top => landing.1 - half + 1.,
        Band::Middle => landing.1,
        Band::Bottom => landing.1 + half - 1.,
    };

    test.press_cursor(start);
    test.move_cursor((landing.0, y));
    test.release_cursor((landing.0, y));
}

// The middle of the box whose accessibility label reads this, for controls that carry an icon only.
pub fn point_by_label(test: &mut TestingRunner, text: &str) -> Option<(f64, f64)> {
    test.sync_and_update();

    test.find(|node, element| {
        let rect = (element as &dyn std::any::Any).downcast_ref::<RectElement>()?;

        if rect.accessibility.builder.label() != Some(text) {
            return None;
        }

        let center = node.layout().area.center();

        Some((center.x as f64, center.y as f64))
    })
}

pub fn press_label(test: &mut TestingRunner, text: &str) {
    let at = point_by_label(test, text).unwrap_or_else(|| panic!("no control labelled {text}"));

    test.click_cursor(at);
}

pub fn click(test: &mut TestingRunner, text: &str) {
    let point = point(test, text).unwrap_or_else(|| panic!("no label reads {text}"));

    test.click_cursor(point);
}

// A few frames, so a field that just appeared has taken the keyboard.
pub fn settle(test: &mut TestingRunner) {
    test.poll_n(STEP, 5);
}

// Pumps the window while the server catches up, then answers what the check found.
pub fn until<T>(test: &mut TestingRunner, what: &str, mut check: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + PATIENCE;

    loop {
        if let Some(found) = check() {
            return found;
        }

        if Instant::now() > deadline {
            panic!("timed out waiting for {what}");
        }

        test.poll_n(STEP, 5);
    }
}

// Lets the window run its tasks for a moment, so a timer inside the app can fire.
pub fn poll_some(test: &mut TestingRunner) {
    test.poll(
        std::time::Duration::from_millis(20),
        std::time::Duration::from_millis(300),
    );
}

pub fn shot(test: &mut TestingRunner) {
    let Some(root) = std::env::var("GAFF_DEMO_DIR").ok() else {
        return;
    };

    let name = std::thread::current()
        .name()
        .unwrap_or("flow")
        .replace("::", "-");
    let dir = PathBuf::from(root).join(name);
    fs::create_dir_all(&dir).unwrap();

    let next = fs::read_dir(&dir)
        .map(|entries| entries.count())
        .unwrap_or(0)
        + 1;
    test.render_to_file(dir.join(format!("{next:03}.png")));
}

pub fn shows(text: &str) {
    let Some(root) = std::env::var("GAFF_DEMO_DIR").ok() else {
        return;
    };

    let name = std::thread::current()
        .name()
        .unwrap_or("flow")
        .replace("::", "-");
    let dir = PathBuf::from(root).join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("shows.txt"), text).unwrap();
}
