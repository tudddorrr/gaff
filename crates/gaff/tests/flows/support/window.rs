use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use gaff::headless::Recorder;
pub use gaff::headless::Window;
use gaff::ui;
use gaff::ui::Start;
use rune::{ElementInfo, Env};

use super::SIZE;

struct Flow {
    dir: PathBuf,
    last: Vec<u8>,
    next: usize,
    // When the frame now on screen arrived and whether a poll drew it, so its hold and its
    // kind can be written when it leaves.
    shown: Option<(Instant, bool)>,
}

impl Recorder for Flow {
    fn frame(&mut self, width: u32, height: u32, rgba: &[u8], polled: bool) {
        if rgba == self.last.as_slice() {
            return;
        }

        let now = Instant::now();

        if let Some((shown, was_polled)) = self.shown {
            keep_hold(&self.dir, shown, now, was_polled);
        }

        let path = self.dir.join(format!("{:03}.png", self.next));

        rune::render::write_png(&path, width, height, rgba).expect("a frame on disk");
        self.last = rgba.to_vec();
        self.next += 1;
        self.shown = Some((now, polled));
    }

    fn finish(&mut self) {
        if let Some((shown, polled)) = self.shown {
            keep_hold(&self.dir, shown, Instant::now(), polled);
        }
    }
}

/// A window at the flow's usual size.
pub fn runner(start: Start) -> Window {
    sized(start, SIZE)
}

/// A window of the given size, so a flow can stand in a window too short for what it holds.
pub fn sized(start: Start, size: (f32, f32)) -> Window {
    let inner = ui::app(start).headless_runtime(size, Env::new(true, 1.0));
    let mut window = Window::new(inner);

    if let Some(flow) = flow_dir().map(Flow::open) {
        window.record(flow);
    }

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

/// One line per frame, in order: how many milliseconds it stayed on screen, and whether a
/// poll drew it. A poll draws an animation step; an event draws a new state.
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

/// Writes the sentence the gallery shows under this flow's video.
pub fn shows(text: &str) {
    let Some(dir) = flow_dir() else {
        return;
    };

    fs::create_dir_all(&dir).expect("the flow directory");
    fs::write(dir.join("shows.txt"), text).expect("the flow description");
}

/// Every word the window draws, in the order it is drawn.
pub fn texts(test: &mut Window) -> Vec<String> {
    test.sync_and_update();

    shown(test)
        .into_iter()
        .filter_map(|(_, word, _)| word)
        .collect()
}

/// Everything on screen that carries words, with where it stands.
pub(super) fn all_shown(test: &mut Window) -> Vec<(ElementInfo, Option<String>, (f64, f64))> {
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

/// The words below the top bar. A document's name stands in the tree and in its tab; a helper
/// that wants the row asks for the row.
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

/// The words the sidebar draws. A note the pane shows in its bar is not a row.
pub fn tree_labels(test: &mut Window) -> Vec<String> {
    test.sync_and_update();

    shown(test)
        .into_iter()
        .filter(|(_, _, (x, _))| *x < gaff::theme::SIDEBAR as f64)
        .filter(|(info, _, _)| info.role != "textbox")
        .filter_map(|(_, word, _)| word)
        .collect()
}

/// Whether the sidebar draws a row with this name.
pub fn tree_shows(test: &mut Window, name: &str) -> bool {
    tree_labels(test).iter().any(|label| label == name)
}

/// Every label the window shows plus every document line, as one string.
pub fn screen(test: &mut Window) -> String {
    let mut all = texts(test);

    all.extend(paragraphs(test));

    all.join("\n")
}

/// The middle of the element that reads this text, exactly or with a mark in front of it.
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

/// The left edge of the words this text is drawn with, exactly or with a mark in front of it.
pub fn left_of(test: &mut Window, text: &str) -> Option<f64> {
    test.sync_and_update();

    drawn(test, text).map(|(x, _, _)| x)
}

/// The box the words are drawn in: left edge, top and height. A row's group carries the
/// accessible name while its label carries the ink, so a measurement of words takes the label.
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

/// Where an element draws: its left edge, its top and its height, so a test can compare two parts.
pub fn box_of(test: &mut Window, text: &str) -> Option<(f64, f64, f64)> {
    test.sync_and_update();

    drawn(test, text)
}

/// Every box an element names, in drawing order, so a test can measure one of a repeated part.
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

/// The boxes the read texts stand in, sorted top to bottom. Fails when no read text stands.
pub fn read_boxes(test: &mut Window) -> Vec<[f32; 4]> {
    test.sync_and_update();

    let mut boxes: Vec<[f32; 4]> = test
        .inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .filter(|info| {
            info.key
                .as_deref()
                .is_some_and(|key| key.starts_with("read-"))
        })
        .map(|info| info.rect)
        .collect();
    boxes.sort_by(|one, other| one[1].total_cmp(&other[1]));

    assert!(
        !boxes.is_empty(),
        "no read text stands on screen for the blocks"
    );

    boxes
}

/// The box a tree row draws in, so a test can measure the row rather than its words.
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

/// The box a named element draws in, so a flow can tell where a label stands against the text.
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

/// The line the caret stands on, as the field reports it: left, top, width and height in points.
pub fn caret_box(test: &mut Window) -> Option<[f32; 4]> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .find_map(|info| info.caret)
}

/// The box a field draws in: left edge, top and width, wherever its pane has scrolled to.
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

/// A header icon adds its chord to the label, so a name finds the control it names and nothing
/// looser.
pub(super) fn reads_as(label: &str, text: &str) -> bool {
    label == text
        || label
            .strip_prefix(text)
            .is_some_and(|rest| rest.starts_with(" ("))
}

/// Every textbox labelled this name, in the order they are drawn.
pub fn fields_named(test: &mut Window, name: &str) -> Vec<[f32; 4]> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .filter(|info| info.role == "textbox" && info.accessible_name.as_deref() == Some(name))
        .map(|info| info.rect)
        .collect()
}

/// The box a block's read text draws in, found by the visible words it shows.
pub fn block_text_box(test: &mut Window, words: &str) -> Option<[f32; 4]> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .filter(|info| info.role == "text" && info.path.contains("/blocks/"))
        .find(|info| {
            info.text
                .as_deref()
                .is_some_and(|text| text.contains(words))
        })
        .map(|info| info.rect)
}

/// The words a field labelled this name holds, as a person reads them on screen.
pub fn field_text(test: &mut Window, name: &str) -> Option<String> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .find(|info| info.role == "textbox" && info.accessible_name.as_deref() == Some(name))
        .and_then(|info| info.text)
}
