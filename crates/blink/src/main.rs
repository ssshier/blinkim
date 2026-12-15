//! `blink`: Minimal binary entrypoint initializing tracing and launching `blink-app`.

use blink_sdk::BlinkConfig;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = BlinkConfig::default();
    if let Err(err) = blink_app::run_desktop_app(config) {
        eprintln!("BlinkIM startup error: {err}");
        std::process::exit(1);
    }
}
