use std::env;
use std::path::PathBuf;

use crate::discovery;
use crate::ids::UserId;

#[derive(Clone)]
pub struct Start {
    pub server: Option<String>,
    pub user: Option<UserId>,
    pub data_dir: PathBuf,
}

pub fn start_from_env() -> Start {
    Start {
        server: env::var("GAFF_SERVER")
            .ok()
            .filter(|url| !url.trim().is_empty()),
        user: env::var("GAFF_USER")
            .ok()
            .and_then(|raw| raw.trim().parse().ok()),
        data_dir: discovery::data_dir(),
    }
}
