#![allow(dead_code)]

use std::fs;
use std::io::Write;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use freya::prelude::{CursorPoint, Key, MouseButton};
use freya_core::elements::label::LabelElement;
use freya_core::elements::paragraph::ParagraphElement;
use freya_core::elements::rect::RectElement;
use freya_core::events::platform::{KeyboardEventName, MouseEventName, PlatformEvent};
use freya_testing::TestingRunner;
use gaff::discovery;
use gaff::keys::Action;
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

// A window that keeps every screen it shows, so a flow becomes a video.
pub struct Window {
    inner: TestingRunner,
    flow: Option<Flow>,
}

struct Flow {
    dir: PathBuf,
    last: Vec<u8>,
    next: usize,
    // When the frame now on screen arrived and whether a poll drew it, so its hold and its
    // kind can be written when it leaves.
    shown: Option<(Instant, bool)>,
}

impl Drop for Window {
    fn drop(&mut self) {
        let Some(flow) = self.flow.as_mut() else {
            return;
        };
        let Some((shown, polled)) = flow.shown else {
            return;
        };

        keep_hold(&flow.dir, shown, Instant::now(), polled);
    }
}

impl Deref for Window {
    type Target = TestingRunner;

    fn deref(&self) -> &TestingRunner {
        &self.inner
    }
}

impl Window {
    // Renders only when the demo has a directory and the screen differs from the last frame.
    fn capture(&mut self, polled: bool) {
        let Some(flow) = self.flow.as_mut() else {
            return;
        };

        let frame = self.inner.render();
        let bytes: &[u8] = &frame;

        if bytes == flow.last.as_slice() {
            return;
        }

        let now = Instant::now();

        if let Some((shown, was_polled)) = flow.shown {
            keep_hold(&flow.dir, shown, now, was_polled);
        }

        fs::write(flow.dir.join(format!("{:03}.png", flow.next)), bytes).expect("a frame on disk");
        flow.last = bytes.to_vec();
        flow.next += 1;
        flow.shown = Some((now, polled));
    }

    pub fn sync_and_update(&mut self) {
        self.inner.sync_and_update();
    }

    pub fn poll(&mut self, step: Duration, duration: Duration) {
        let started = Instant::now();

        while started.elapsed() < duration {
            self.poll_n(step, 1);
        }
    }

    pub fn poll_n(&mut self, step: Duration, times: u32) {
        for _ in 0..times {
            self.inner.poll_n(step, 1);
            self.capture(true);
        }
    }

    pub fn send_event(&mut self, event: PlatformEvent) {
        self.inner.send_event(event);
        self.capture(false);
    }

    pub fn move_cursor(&mut self, cursor: impl Into<CursorPoint>) {
        self.inner.move_cursor(cursor);
        self.capture(false);
    }

    pub fn write_text(&mut self, text: impl ToString) {
        self.inner.write_text(text);
        self.capture(false);
    }

    pub fn press_key(&mut self, key: Key) {
        self.inner.press_key(key);
        self.capture(false);
    }

    pub fn press_cursor(&mut self, cursor: impl Into<CursorPoint>) {
        self.inner.press_cursor(cursor);
        self.capture(false);
    }

    pub fn release_cursor(&mut self, cursor: impl Into<CursorPoint>) {
        self.inner.release_cursor(cursor);
        self.capture(false);
    }

    pub fn click_cursor(&mut self, cursor: impl Into<CursorPoint>) {
        self.inner.click_cursor(cursor);
        self.capture(false);
    }
}

pub fn runner(start: Start) -> Window {
    let inner = TestingRunner::new(move || ui::app(start.clone()), SIZE.into(), |_| {}, 1.0).0;
    let mut window = Window {
        inner,
        flow: flow_dir().map(Flow::open),
    };

    window.sync_and_update();
    window.capture(false);

    window
}

impl Flow {
    fn open(dir: PathBuf) -> Self {
        fs::create_dir_all(&dir).expect("the flow directory");

        let shown = fs::read_dir(&dir)
            .map(|entries| {
                entries
                    .filter(|entry| {
                        entry.as_ref().is_ok_and(|entry| {
                            entry.path().extension().is_some_and(|kind| kind == "png")
                        })
                    })
                    .count()
            })
            .unwrap_or(0);

        Self {
            dir,
            last: Vec::new(),
            next: shown + 1,
            shown: None,
        }
    }
}

// One line per frame, in order: how many milliseconds it stayed on screen, and whether a
// poll drew it. A poll draws an animation step; an event draws a new state.
fn keep_hold(dir: &Path, shown: Instant, gone: Instant, polled: bool) {
    let ms = gone.duration_since(shown).as_millis();
    let kind = if polled { "m" } else { "s" };
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("holds.txt"))
        .expect("the hold file");

    writeln!(file, "{ms} {kind}").expect("a hold on disk");
}

fn flow_dir() -> Option<PathBuf> {
    let root = std::env::var("GAFF_DEMO_DIR").ok()?;
    let name = std::thread::current()
        .name()
        .unwrap_or("flow")
        .replace("::", "-");

    Some(PathBuf::from(root).join(name))
}

pub fn texts(test: &mut Window) -> Vec<String> {
    test.sync_and_update();

    test.find_many(|_, element| {
        (element as &dyn std::any::Any)
            .downcast_ref::<LabelElement>()
            .map(|label| label.text.to_string())
    })
}

pub fn paragraphs(test: &mut Window) -> Vec<String> {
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

// The words the sidebar draws. A note the pane shows in its bar is not a row.
pub fn tree_labels(test: &mut Window) -> Vec<String> {
    test.sync_and_update();

    test.find_many(|node, element| {
        let label = (element as &dyn std::any::Any).downcast_ref::<LabelElement>()?;

        (node.layout().area.min_x() < gaff::theme::SIDEBAR).then(|| label.text.to_string())
    })
}

// The same wait, over the tree's own words.
pub fn tree_eventually(test: &mut Window, what: &str, check: impl Fn(&str) -> bool) -> String {
    let deadline = Instant::now() + PATIENCE;

    loop {
        let seen = tree_labels(test).join("\n");

        if check(&seen) {
            return seen;
        }

        if Instant::now() > deadline {
            panic!("timed out waiting for {what}. The tree reads:\n{seen}");
        }

        test.poll_n(STEP, 5);
    }
}

// The same wait, over the words in the tree rather than the whole screen.
pub fn eventually_labels(test: &mut Window, what: &str, check: impl Fn(&str) -> bool) -> String {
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

pub fn screen(test: &mut Window) -> String {
    let mut all = texts(test);

    all.extend(paragraphs(test));

    all.join("\n")
}

// Pumps the window until the screen shows what the flow waits for.
pub fn eventually(test: &mut Window, what: &str, check: impl Fn(&str) -> bool) -> String {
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
pub fn point(test: &mut Window, text: &str) -> Option<(f64, f64)> {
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

pub fn right_click(test: &mut Window, text: &str) {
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
pub fn left_of(test: &mut Window, text: &str) -> Option<f64> {
    test.sync_and_update();

    let shown: Vec<(String, f64)> = test.find_many(|node, element| {
        let label = (element as &dyn std::any::Any).downcast_ref::<LabelElement>()?;

        Some((label.text.to_string(), node.layout().area.min_x() as f64))
    });

    let exact = shown.iter().find(|(shown, _)| shown == text);
    let loose = shown.iter().find(|(shown, _)| shown.contains(text));

    exact.or(loose).map(|(_, x)| *x)
}

// Where a label draws: its left edge, its top and its height, so a test can compare two parts.
// A part that took another token shows here as a height or an edge that does not match.
pub fn box_of(test: &mut Window, text: &str) -> Option<(f64, f64, f64)> {
    test.sync_and_update();

    let shown: Vec<(String, (f64, f64, f64))> = test.find_many(|node, element| {
        let label = (element as &dyn std::any::Any).downcast_ref::<LabelElement>()?;
        let area = node.layout().area;

        Some((
            label.text.to_string(),
            (
                area.min_x() as f64,
                area.min_y() as f64,
                area.height() as f64,
            ),
        ))
    });

    let exact = shown.iter().find(|(shown, _)| shown == text);
    let loose = shown.iter().find(|(shown, _)| shown.contains(text));

    exact.or(loose).map(|(_, at)| *at)
}

// Press on one row and let go over another, the way a person reorders a list.
pub fn drag(test: &mut Window, from: &str, to: &str, band: Band) {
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
pub fn point_by_label(test: &mut Window, text: &str) -> Option<(f64, f64)> {
    test.sync_and_update();

    test.find(|node, element| {
        let rect = (element as &dyn std::any::Any).downcast_ref::<RectElement>()?;

        let label = rect.accessibility.builder.label()?;

        if !reads_as(label, text) {
            return None;
        }

        let center = node.layout().area.center();

        Some((center.x as f64, center.y as f64))
    })
}

// A chord carries modifiers, so a plain press_key cannot stand in for one.
pub fn press_chord(test: &mut Window, action: Action) {
    let chord = action.chord();

    test.send_event(PlatformEvent::Keyboard {
        name: KeyboardEventName::KeyDown,
        key: chord.key,
        code: freya::prelude::Code::Unidentified,
        modifiers: chord.modifiers,
    });
    test.sync_and_update();
}

// A header icon adds its chord to the label, so a name finds the control it names and nothing looser.
fn reads_as(label: &str, text: &str) -> bool {
    label == text
        || label
            .strip_prefix(text)
            .is_some_and(|rest| rest.starts_with(" ("))
}

pub fn press_label(test: &mut Window, text: &str) {
    let at = point_by_label(test, text).unwrap_or_else(|| panic!("no control labelled {text}"));

    test.click_cursor(at);
}

pub fn click(test: &mut Window, text: &str) {
    let point = point(test, text).unwrap_or_else(|| panic!("no label reads {text}"));

    test.click_cursor(point);
}

// A few frames, so a field that just appeared has taken the keyboard.
pub fn settle(test: &mut Window) {
    test.poll_n(STEP, 5);
}

// Pumps the window while the server catches up, then answers what the check found.
pub fn until<T>(test: &mut Window, what: &str, mut check: impl FnMut() -> Option<T>) -> T {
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
pub fn poll_some(test: &mut Window) {
    test.poll(
        std::time::Duration::from_millis(20),
        std::time::Duration::from_millis(300),
    );
}

pub fn shows(text: &str) {
    let Some(dir) = flow_dir() else {
        return;
    };

    fs::create_dir_all(&dir).expect("the flow directory");
    fs::write(dir.join("shows.txt"), text).expect("the flow description");
}
