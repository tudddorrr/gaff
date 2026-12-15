#![allow(dead_code)]

use std::fs;
use std::io::Write;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use gaff::discovery;
use gaff::keys::Action;
use gaff::screen::Screen;
use gaff::ui::{self, Start};
use rune::{
    Chord, ChordKey, ChordMod, ElementInfo, Env, Key, KeyEvent, KeyPlatform, Mods, PointerButton,
    Runtime,
};

pub const SIZE: (f32, f32) = (1280., 720.);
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
    // A device the flow owns: the tour a server writes into a device with no documents goes
    // before the window opens, so a flow starts from the list it makes itself.
    pub fn spawn(dir: &Path) -> Self {
        Self::spawn_with(dir, &[])
    }

    // A server a flow points at a stub, so a connector reaches one instead of the internet.
    pub fn spawn_with(dir: &Path, env: &[(&str, String)]) -> Self {
        let server = Self::spawn_as_is_with(dir, env);

        gaff::sync::runtime().block_on(async {
            answers(dir).await;

            let published = discovery::resolve(None, dir).expect("the server published itself");
            let documents = gaff::http::documents::list(&published.http)
                .await
                .expect("the document list");

            for document in documents {
                gaff::http::documents::delete(&published.http, &document.id)
                    .await
                    .expect("a deleted document");
            }
        });

        server
    }

    // A device that already holds what the flow needs: the tour, or what a flow wrote before it
    // restarted the server.
    pub fn spawn_as_is(dir: &Path) -> Self {
        Self::spawn_as_is_with(dir, &[])
    }

    fn spawn_as_is_with(dir: &Path, env: &[(&str, String)]) -> Self {
        let mut command = Command::new("node");

        command
            .arg("src/main.ts")
            .current_dir(SERVER)
            .env("GAFF_DATA_DIR", dir)
            .env("GAFF_PORT", "0")
            .envs(env.iter().map(|(name, value)| (*name, value)))
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        Self {
            child: command
                .spawn()
                .expect("node on PATH, and pnpm -C server install has run"),
        }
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

// The committed blocks as markdown, mirroring the server's toMarkdown for flow assertions.
pub fn markdown(screen: &Screen) -> String {
    let blocks = screen.committed();
    let mut out = String::new();
    let mut numbered = 0usize;

    for (index, block) in blocks.iter().enumerate() {
        numbered = match block.kind == "numbered" {
            true => numbered + 1,
            false => 0,
        };

        if index > 0 {
            let list = |kind: &str| kind == "bullet" || kind == "numbered";

            out.push_str(match list(&block.kind) && list(&blocks[index - 1].kind) {
                true => "\n",
                false => "\n\n",
            });
        }

        let lines: Vec<&str> = block.text.split('\n').collect();

        match block.kind.as_str() {
            "heading1" => out.push_str(&format!("# {}", block.text)),
            "heading2" => out.push_str(&format!("## {}", block.text)),
            "heading3" => out.push_str(&format!("### {}", block.text)),
            "heading4" => out.push_str(&format!("#### {}", block.text)),
            "heading5" => out.push_str(&format!("##### {}", block.text)),
            "heading6" => out.push_str(&format!("###### {}", block.text)),
            "bullet" => {
                for (i, line) in lines.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }

                    match i {
                        0 => out.push_str(&format!("- {line}")),
                        _ => out.push_str(line),
                    }
                }
            }
            "numbered" => {
                for (i, line) in lines.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }

                    match i {
                        0 => out.push_str(&format!("{numbered}. {line}")),
                        _ => out.push_str(line),
                    }
                }
            }
            "quote" => {
                for (i, line) in lines.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }

                    match line.is_empty() {
                        true => out.push('>'),
                        false => out.push_str(&format!("> {line}")),
                    }
                }
            }
            "code" => {
                if block.text.is_empty() {
                    out.push_str("```\n```");
                } else {
                    out.push_str(&format!("```\n{}\n```", block.text));
                }
            }
            "image" => out.push_str(&format!(
                "![{}]({})",
                block.alt.as_deref().unwrap_or(""),
                block.text
            )),
            _ => out.push_str(&block.text),
        }
    }

    out
}

// A window that keeps every screen it shows, so a flow becomes a video.
pub struct Window {
    pub inner: Runtime<Screen>,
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
    type Target = Runtime<Screen>;

    fn deref(&self) -> &Runtime<Screen> {
        &self.inner
    }
}

impl DerefMut for Window {
    fn deref_mut(&mut self) -> &mut Runtime<Screen> {
        &mut self.inner
    }
}

impl Window {
    // Renders only when the demo has a directory and the screen differs from the last frame.
    fn capture(&mut self, polled: bool) {
        if self.flow.is_none() {
            return;
        }

        // The root carries the whole window, so its pixels are the screen the person sees.
        let Some(pixels) = self.inner.capture_subtree_pixels("window").ok() else {
            return;
        };
        let Some((width, height, rgba)) = pixels.to_rgba() else {
            return;
        };
        let Some(flow) = self.flow.as_mut() else {
            return;
        };

        if rgba == flow.last {
            return;
        }

        let now = Instant::now();

        if let Some((shown, was_polled)) = flow.shown {
            keep_hold(&flow.dir, shown, now, was_polled);
        }

        let path = flow.dir.join(format!("{:03}.png", flow.next));

        rune::render::write_png(&path, width, height, &rgba).expect("a frame on disk");
        flow.last = rgba;
        flow.next += 1;
        flow.shown = Some((now, polled));
    }

    pub fn sync_and_update(&mut self) {
        self.inner.frame(0.);
    }

    pub fn poll(&mut self, step: Duration, duration: Duration) {
        let started = Instant::now();

        while started.elapsed() < duration {
            self.poll_n(step, 1);
        }
    }

    // A poll waits the step it advances, so work on another thread lands between frames.
    pub fn poll_n(&mut self, step: Duration, times: u32) {
        for _ in 0..times {
            std::thread::sleep(step);
            self.inner.frame(step.as_secs_f64());
            self.capture(true);
        }
    }

    pub fn move_cursor(&mut self, at: (f64, f64)) {
        self.inner.pointer_move(at.0 as f32, at.1 as f32);
        self.capture(false);
    }

    pub fn press_cursor(&mut self, at: (f64, f64)) {
        self.inner.pointer_down(at.0 as f32, at.1 as f32);
        self.capture(false);
    }

    pub fn release_cursor(&mut self, at: (f64, f64)) {
        self.inner.pointer_up(at.0 as f32, at.1 as f32);
        self.capture(false);
    }

    pub fn click_cursor(&mut self, at: (f64, f64)) {
        self.press_cursor(at);
        self.release_cursor(at);
    }

    pub fn right_click_cursor(&mut self, at: (f64, f64)) {
        self.inner
            .button_down(at.0 as f32, at.1 as f32, PointerButton::Secondary);
        self.inner
            .button_up(at.0 as f32, at.1 as f32, PointerButton::Secondary);
        self.capture(false);
    }

    pub fn write_text(&mut self, text: impl AsRef<str>) {
        for ch in text.as_ref().chars() {
            let key = match ch {
                '\n' => Key::Enter,
                ch => Key::Text(ch.to_string()),
            };

            self.inner.key(KeyEvent {
                key,
                mods: Mods::default(),
            });
            self.inner.frame(0.);
        }

        self.capture(false);
    }

    pub fn press_key(&mut self, key: Key) {
        self.inner.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        self.inner.frame(0.);
        self.capture(false);
    }

    // A key with shift held, so a flow can grow a selection from the caret.
    pub fn press_shift(&mut self, key: Key) {
        let mods = Mods {
            shift: true,
            ..Default::default()
        };

        self.inner.key(KeyEvent { key, mods });
        self.inner.frame(0.);
        self.capture(false);
    }
}

pub fn runner(start: Start) -> Window {
    sized(start, SIZE)
}

// A window of the given size, so a flow can stand in a window too short for what it holds.
pub fn sized(start: Start, size: (f32, f32)) -> Window {
    let inner = ui::app(start).headless_runtime(size, Env::new(true, 1.0));
    let mut window = Window {
        flow: flow_dir().map(Flow::open),
        inner,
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
    let thread = std::thread::current();
    let full = thread.name().unwrap_or("flow");
    // A test thread is named after its module path, so a video keeps the flow's own name.
    let name = full.rsplit("::").next().unwrap_or(full);

    Some(PathBuf::from(root).join(name))
}

/// Every word the window draws, in the order it is drawn.
pub fn texts(test: &mut Window) -> Vec<String> {
    test.sync_and_update();

    shown(test)
        .into_iter()
        .filter_map(|(_, word, _)| word)
        .collect()
}

// Everything on screen that carries words, with where it stands.
fn all_shown(test: &mut Window) -> Vec<(ElementInfo, Option<String>, (f64, f64))> {
    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .map(|info| {
            let (x, y, w, h) = (info.rect[0], info.rect[1], info.rect[2], info.rect[3]);
            let center = ((x + w / 2.) as f64, (y + h / 2.) as f64);
            // An empty field reports an empty word, so the label is what the row reads as.
            let word = info
                .text
                .clone()
                .filter(|word| !word.is_empty())
                .or_else(|| info.label.clone());

            (info, word, center)
        })
        .collect()
}

// The words below the top bar. A document's name stands in the tree and in its tab, and a helper
// that means the row wants the row.
fn shown(test: &mut Window) -> Vec<(ElementInfo, Option<String>, (f64, f64))> {
    all_shown(test)
        .into_iter()
        .filter(|(info, _, _)| info.rect[1] >= gaff::theme::TOPBAR)
        .collect()
}

/// The words the pane shows, one entry per line, so a caller reads what a person reads.
pub fn paragraphs(test: &mut Window) -> Vec<String> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| info.path.contains("/blocks/"))
        .filter(|info| {
            info.role == "textbox"
                || (info.role == "text" && info.text_color.is_none_or(|color| color.a >= 0.5))
        })
        .filter_map(|info| info.text)
        .flat_map(|text| text.split('\n').map(str::to_string).collect::<Vec<_>>())
        .collect()
}

// The words the sidebar draws. A note the pane shows in its bar is not a row.
pub fn tree_labels(test: &mut Window) -> Vec<String> {
    test.sync_and_update();

    shown(test)
        .into_iter()
        .filter(|(_, _, (x, _))| *x < gaff::theme::SIDEBAR as f64)
        .filter(|(info, _, _)| info.role != "textbox")
        .filter_map(|(_, word, _)| word)
        .collect()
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

// The middle of the element that reads this text, exactly or with a mark in front of it.
pub fn point(test: &mut Window, text: &str) -> Option<(f64, f64)> {
    test.sync_and_update();

    let shown: Vec<(String, (f64, f64))> = shown(test)
        .into_iter()
        .filter_map(|(_, word, center)| word.map(|word| (word, center)))
        .collect();
    let exact = shown.iter().find(|(shown, _)| shown == text);
    let loose = shown.iter().find(|(shown, _)| shown.contains(text));

    exact.or(loose).map(|(_, at)| *at)
}

// The left edge of the words this text is drawn with, exactly or with a mark in front of it.
pub fn left_of(test: &mut Window, text: &str) -> Option<f64> {
    test.sync_and_update();

    drawn(test, text).map(|(x, _, _)| x)
}

// The box the words are drawn in: left edge, top and height. A row's group carries the accessible
// name while its label carries the ink, so a measurement of words takes the label.
fn drawn(test: &mut Window, text: &str) -> Option<(f64, f64, f64)> {
    let found: Vec<(String, (f64, f64, f64), bool)> = test
        .inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .filter(|info| info.rect[1] >= gaff::theme::TOPBAR)
        .filter_map(|info| {
            let ink = info.text.clone();
            let word = ink.clone().or_else(|| info.label.clone())?;
            let rect = info.rect;

            Some((
                word,
                (rect[0] as f64, rect[1] as f64, rect[3] as f64),
                ink.is_some(),
            ))
        })
        .collect();
    let take = |same: &dyn Fn(&str) -> bool| {
        found
            .iter()
            .find(|(word, _, ink)| *ink && same(word))
            .or_else(|| found.iter().find(|(word, _, _)| same(word)))
            .map(|(_, at, _)| *at)
    };

    take(&|word| word == text).or_else(|| take(&|word| word.contains(text)))
}

// Where an element draws: its left edge, its top and its height, so a test can compare two parts.
pub fn box_of(test: &mut Window, text: &str) -> Option<(f64, f64, f64)> {
    test.sync_and_update();

    drawn(test, text)
}

// Every box an element names, in drawing order, so a test can measure one of a repeated part.
pub fn boxes_by_key(test: &mut Window, key: &str) -> Vec<(f64, f64, f64, f64)> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting && info.key.as_deref() == Some(key))
        .map(|info| {
            (
                info.rect[0] as f64,
                info.rect[1] as f64,
                info.rect[2] as f64,
                info.rect[3] as f64,
            )
        })
        .collect()
}

// The box a tree row draws in, so a test can measure the row rather than its words.
pub fn row_of(test: &mut Window, name: &str) -> Option<(f64, f64, f64, f64)> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .find(|info| info.role == "listitem" && info.accessible_name.as_deref() == Some(name))
        .map(|info| {
            (
                info.rect[0] as f64,
                info.rect[1] as f64,
                info.rect[2] as f64,
                info.rect[3] as f64,
            )
        })
}

// The box a named element draws in, so a flow can tell where a label stands against the text.
pub fn label_box(test: &mut Window, name: &str) -> Option<[f32; 4]> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .find(|info| {
            info.accessible_name
                .as_deref()
                .is_some_and(|found| reads_as(found, name))
        })
        .map(|info| info.rect)
}

// The line the caret stands on, as the field reports it: left, top, width and height in points.
pub fn caret_box(test: &mut Window) -> Option<[f32; 4]> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .find_map(|info| info.caret)
}

// The box a field draws in: left edge, top and width, wherever its pane has scrolled to.
pub fn field_box(test: &mut Window, name: &str) -> Option<(f64, f64, f64)> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .find(|info| info.role == "textbox" && info.accessible_name.as_deref() == Some(name))
        .map(|info| {
            (
                info.rect[0] as f64,
                info.rect[1] as f64,
                info.rect[2] as f64,
            )
        })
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

// Press on a row and let go over a point, for a landing that carries no words of its own.
pub fn drag_to(test: &mut Window, from: &str, to: (f64, f64)) {
    let start = point(test, from).unwrap_or_else(|| panic!("no label reads {from}"));

    test.press_cursor(start);
    test.move_cursor(to);
    test.release_cursor(to);
}

// Clicks a field, which is the box a person types in and not the label over it.
pub fn click_field(test: &mut Window, name: &str) {
    test.sync_and_update();

    let at = test
        .inner
        .elements()
        .into_iter()
        .find(|info| info.role == "textbox" && info.accessible_name.as_deref() == Some(name))
        .map(|info| {
            let r = info.rect;

            ((r[0] + r[2] / 2.) as f64, (r[1] + r[3] / 2.) as f64)
        })
        .unwrap_or_else(|| panic!("no field reads {name}"));

    test.click_cursor(at);
}

// The middle of the control whose accessible name reads this, for controls that carry an icon only.
pub fn point_by_label(test: &mut Window, text: &str) -> Option<(f64, f64)> {
    test.sync_and_update();

    let found: Vec<(ElementInfo, (f64, f64))> = all_shown(test)
        .into_iter()
        .filter(|(info, _, _)| {
            let name = info
                .accessible_name
                .clone()
                .filter(|name| !name.is_empty())
                .or_else(|| info.label.clone());

            name.is_some_and(|name| reads_as(&name, text))
        })
        .map(|(info, _, center)| (info, center))
        .collect();

    // A word and the control that carries it read the same, so the control answers the press.
    found
        .iter()
        .find(|(info, _)| !info.role.is_empty())
        .or_else(|| found.first())
        .map(|(_, center)| *center)
}

// A chord carries modifiers, so a plain press_key cannot stand in for one.
pub fn press_chord(test: &mut Window, action: Action) {
    press_keys(test, action.chord());
}

// A chord that answers no row action, such as the gear's, is pressed by its own entry.
pub fn press_keys(test: &mut Window, chord: Chord) {
    let mut mods = Mods::default();

    for modifier in chord.mods_on(KeyPlatform::current()) {
        match modifier {
            ChordMod::Primary => mods.cmd = true,
            ChordMod::Ctrl => mods.ctrl = true,
            ChordMod::Alt => mods.alt = true,
            ChordMod::Shift => mods.shift = true,
            ChordMod::Super => mods.logo = true,
            _ => {}
        }
    }

    let key = match chord.key() {
        ChordKey::Char(ch) => Key::Command(ch),
        ChordKey::Function(n) => Key::Function(n),
        ChordKey::Backspace => Key::Backspace,
        ChordKey::Delete => Key::Delete,
        other => panic!("the chord names a key this test does not know: {other:?}"),
    };

    test.inner.key(KeyEvent { key, mods });
    test.inner.frame(0.);
    test.capture(false);
}

// A header icon adds its chord to the label, so a name finds the control it names and nothing looser.
fn reads_as(label: &str, text: &str) -> bool {
    label == text
        || label
            .strip_prefix(text)
            .is_some_and(|rest| rest.starts_with(" ("))
}

// The links the window asked the system to open, in order, which headless runs record instead of
// opening.
pub fn opened_links(test: &mut Window) -> Vec<String> {
    test.inner.take_url_requests()
}

pub fn press_label(test: &mut Window, text: &str) {
    let at = point_by_label(test, text).unwrap_or_else(|| panic!("no control labelled {text}"));

    test.click_cursor(at);
}

pub fn click(test: &mut Window, text: &str) {
    let point = point(test, text).unwrap_or_else(|| panic!("no label reads {text}"));

    test.click_cursor(point);
}

pub fn right_click(test: &mut Window, text: &str) {
    let point = point(test, text).unwrap_or_else(|| panic!("no label reads {text}"));

    test.right_click_cursor(point);
}

// A wheel notch over a point, then the frames its glide needs.
pub fn wheel(test: &mut Window, at: (f64, f64), dy: f32) {
    test.inner.wheel(at.0 as f32, at.1 as f32, dy);
    test.poll_n(STEP, 15);
}

// A few frames, so a field that just appeared has taken the keyboard.
pub fn settle(test: &mut Window) {
    test.poll_n(STEP, 5);
}

// Waits for a field to hold the keyboard, so a flow that types into it never types into nothing.
pub fn keyboard(test: &mut Window, what: &str) -> String {
    let deadline = Instant::now() + PATIENCE;

    while test.inner.presented_focus_key().is_none() {
        if Instant::now() > deadline {
            panic!("{what} never took the keyboard");
        }

        test.poll_n(STEP, 1);
    }

    test.inner
        .presented_focus_key()
        .unwrap_or_default()
        .to_owned()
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
    test.poll(Duration::from_millis(20), Duration::from_millis(300));
}

pub fn shows(text: &str) {
    let Some(dir) = flow_dir() else {
        return;
    };

    fs::create_dir_all(&dir).expect("the flow directory");
    fs::write(dir.join("shows.txt"), text).expect("the flow description");
}
