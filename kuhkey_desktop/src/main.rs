mod native_host;
mod register;

use dioxus::desktop::{Config, LogicalSize, WindowBuilder, icon_from_memory};
use dioxus::prelude::*;

const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");

fn main() {
    // Chrome starts us with the address of the extension as first argument.
    // Then we only answer its message and don't open a window.
    let first_arg = std::env::args().nth(1).unwrap_or_default();
    if first_arg.starts_with("chrome-extension://") {
        if let Err(error) = native_host::run() {
            eprintln!("Could not answer the extension: {error}");
        }
        return;
    }

    // Not important enough to stop the app from starting
    if let Err(error) = register::register() {
        eprintln!("Could not connect the browser extension: {error}");
    }

    let icon = icon_from_memory(include_bytes!("../../assets/icons/icon-light-512.png"))
        .expect("kuhkey icon png is broken");
    let window = WindowBuilder::new()
        .with_title("KuhKey")
        .with_window_icon(Some(icon))
        .with_inner_size(LogicalSize::new(650.0, 650.0)) // initial size
        .with_min_inner_size(LogicalSize::new(250.0, 450.0)); // can't be resized below this

    let cfg = Config::new().with_window(window).with_menu(None); //TODO: Menu ja nein?

    // e2e tests: KUHKEY_DEBUG_PORT=9222 opens the webview debug port so playwright can connect
    // only in debug builds, release shouldnt be remote controllable
    #[cfg(debug_assertions)]
    let cfg = match std::env::var("KUHKEY_DEBUG_PORT") {
        Ok(port) => cfg.with_windows_browser_args(format!(
            // first part is wrys default, our args replace it so we keep it
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={port}"
        )),
        Err(_) => cfg,
    };

    dioxus::LaunchBuilder::desktop().with_cfg(cfg).launch(Root);
}

#[component]
fn Root() -> Element {
    rsx! {
        document::Stylesheet { href: TAILWIND_CSS }
        kuhkey_ui::App {}
    }
}
