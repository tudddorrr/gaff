use freya::prelude::*;
use gaff::text::BRAND;
use gaff::ui;

const WINDOW: (f64, f64) = (1200., 820.);
const MIN_WINDOW: (f64, f64) = (720., 480.);

fn main() {
    let start = ui::start_from_env();
    let window = WindowConfig::new(move || ui::app(start.clone()))
        .with_title(BRAND)
        .with_size(WINDOW.0, WINDOW.1)
        .with_min_size(MIN_WINDOW.0, MIN_WINDOW.1);

    launch(LaunchConfig::new().with_window(window));
}
