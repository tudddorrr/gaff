#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use freya_core::elements::label::LabelElement;
use freya_testing::TestingRunner;
use gaff::ui::{self, Start};

const SIZE: (f32, f32) = (1280., 720.);

pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gaff-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn runner(server: Option<String>, data_dir: &Path) -> TestingRunner {
    let start = Start {
        server,
        data_dir: data_dir.to_path_buf(),
    };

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
