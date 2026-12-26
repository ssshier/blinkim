//! `blink`: Minimal binary entrypoint initializing tracing and launching `blink-app`.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use blink_sdk::BlinkConfig;

fn report_startup_error(message: &str) {
    eprintln!("{message}");

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

        let message: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        let title: Vec<u16> = "BlinkIM".encode_utf16().chain(std::iter::once(0)).collect();
        // The GUI subsystem has no console to show startup errors on a normal launch.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                message.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = BlinkConfig::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(err) = blink_app::run_desktop_app_with_args(config, &args) {
        report_startup_error(&format!("BlinkIM startup error: {err}"));
        std::process::exit(1);
    }
}
