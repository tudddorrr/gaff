use std::sync::OnceLock;
use std::time::Duration;

const HEALTH: &str = "/health";
const TIMEOUT: Duration = Duration::from_secs(2);

static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

// One client, so each poll does not build a TLS backend.
fn client() -> &'static reqwest::Client {
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .unwrap_or_default()
    })
}

pub async fn health(base: &str) -> bool {
    match client().get(format!("{base}{HEALTH}")).send().await {
        Ok(response) => response.status().is_success(),
        Err(_) => false,
    }
}
