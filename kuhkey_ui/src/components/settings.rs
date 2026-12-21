use crate::shared::{BackIcon, Button, Checkbox, Select, SelectOption};
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Theme {
    Light,
    Dark,
    Auto,
}

static THEME: GlobalSignal<Theme> = Signal::global(|| Theme::Auto);

fn set_theme(theme: Theme) {
    *THEME.write() = theme;
    document::eval(match theme {
        Theme::Light => r#"document.documentElement.dataset.theme = "light";"#,
        Theme::Dark => r#"document.documentElement.dataset.theme = "dark";"#,
        Theme::Auto => "delete document.documentElement.dataset.theme;",
    });
}

fn option(label: &str) -> SelectOption {
    SelectOption {
        label: label.into(),
        value: label.into(),
    }
}

//TODO: design & functionality
#[component]
pub fn Settings(on_back: EventHandler<()>) -> Element {
    rsx! {
        div { class: "min-h-screen p-4 flex flex-col gap-3 bg-page text-fg",
            div { class: "flex items-center gap-3",
                Button { onclick: move |_| on_back.call(()), BackIcon {} }
                h1 { "Settings" }
            }

            h2 { "Security" }
            label { "Auto-lock"
                Select { value: "15 min", options: vec![option("5 min"), option("15 min"), option("30 min")], onchange: move |_| {} }
            }
            label { "Clear clipboard"
                Select { value: "30 sec", options: vec![option("30 sec"), option("60 sec")], onchange: move |_| {} }
            }
            Checkbox { text: "Lock on browser close", value: true, on_change: move |_| {} }
            Checkbox { text: "Reveal on hover", value: true, on_change: move |_| {} }

            h2 { "Appearance" }
            div { class: "flex items-center gap-3",
                "Theme"
                for (theme, name) in [(Theme::Light, "Light"), (Theme::Dark, "Dark"), (Theme::Auto, "Auto")] {
                    Button {
                        key: "{name}",
                        class: if THEME() == theme { "border-brand-udder-pink-hover" } else { "" },
                        onclick: move |_| set_theme(theme),
                        "{name}"
                    }
                }
            }
            Checkbox { text: "Autofill suggestions", value: true, on_change: move |_| {} }

            h2 { "Vault" }
            div { class: "flex gap-3",
                Button { onclick: move |_| {}, "Export" }
                Button { onclick: move |_| {}, "Change master password" }
            }
        }
    }
}
