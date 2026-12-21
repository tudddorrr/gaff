use std::ops::{Deref, DerefMut};
use std::time::Duration;

use rune::{Key, KeyEvent, Mods, PointerButton, Runtime};

use crate::screen::Screen;

/// Receives each changed frame and the last hold when the window closes.
pub trait Recorder {
    fn frame(&mut self, width: u32, height: u32, rgba: &[u8], polled: bool);
    fn finish(&mut self);
}

pub struct Window {
    pub inner: Runtime<Screen>,
    recorder: Option<Box<dyn Recorder>>,
}

impl Drop for Window {
    fn drop(&mut self) {
        if let Some(recorder) = self.recorder.as_mut() {
            recorder.finish();
        }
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
    pub fn new(inner: Runtime<Screen>) -> Self {
        Self {
            inner,
            recorder: None,
        }
    }

    pub fn record(&mut self, recorder: impl Recorder + 'static) {
        self.recorder = Some(Box::new(recorder));
    }

    // Renders only when a recorder is attached and the screen differs from the last frame.
    pub fn capture(&mut self, polled: bool) {
        if self.recorder.is_none() {
            return;
        }

        // The root carries the whole window, so its pixels are the screen the person sees.
        let Some(pixels) = self.inner.capture_subtree_pixels("window").ok() else {
            return;
        };
        let Some((width, height, rgba)) = pixels.to_rgba() else {
            return;
        };
        let Some(recorder) = self.recorder.as_mut() else {
            return;
        };

        recorder.frame(width, height, &rgba, polled);
    }

    pub fn sync_and_update(&mut self) {
        self.inner.frame(0.);
    }

    pub fn poll(&mut self, step: Duration, duration: Duration) {
        let started = std::time::Instant::now();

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
