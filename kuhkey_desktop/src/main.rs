use dioxus::desktop::{Config, LogicalSize, WindowBuilder, icon_from_memory};
use dioxus::prelude::*;

const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");

fn main() {
    let icon = icon_from_memory(include_bytes!("../../assets/icons/icon-light-512.png"))
            .expect("kuhkey icon png is broken");
    let window = WindowBuilder::new()
        .with_title("KuhKey")
        .with_window_icon(Some(icon))
        .with_inner_size(LogicalSize::new(650.0, 650.0)) // initial size
        .with_min_inner_size(LogicalSize::new(250.0, 450.0)); // can't be resized below this

    dioxus::LaunchBuilder::desktop()
        .with_cfg(Config::new().with_window(window).with_menu(None)) //TODO: Menu ja nein?
        .launch(Root);
}

#[component]
fn Root() -> Element {
    rsx! {
        document::Stylesheet { href: TAILWIND_CSS }
        kuhkey_ui::App {}
    }
}
