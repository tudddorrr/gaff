use freya::prelude::*;
use gaff::ui;

fn main() {
    let start = ui::start_from_env();

    launch(LaunchConfig::new().with_window(WindowConfig::new(move || ui::app(start.clone()))));
}
