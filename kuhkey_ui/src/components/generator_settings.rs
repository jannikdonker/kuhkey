use crate::shared::{BackIcon, Button, Select, SelectOption};
use dioxus::prelude::*;
use kuhkey_core::generator::{
    MAXIMUM_PASSPHRASE_WORD_COUNT, MAXIMUM_PASSWORD_LENGTH, MAXIMUM_USERNAME_DIGITS,
    MAXIMUM_USERNAME_LENGTH, MAXIMUM_USERNAME_WORD_COUNT, PassphraseOptions, PasswordOptions,
    UsernameOptions, WordCase, generate_passphrase, generate_password, generate_username,
};

#[derive(Clone, Copy, PartialEq)]
pub enum SettingsKind {
    Username,
    Password,
    Passphrase,
}

#[component]
fn NumberField(
    text: String,
    value: usize,
    #[props(default = MAXIMUM_PASSWORD_LENGTH)] max: usize,
    on_change: EventHandler<usize>,
) -> Element {
    rsx! {
        label { class: "flex items-center gap-2",
            "{text}"
            input {
                class: "w-16 px-2 py-1 bg-transparent border border-line rounded outline-none focus:border-brand-udder-pink-hover",
                r#type: "number",
                min: "1",
                max: "{max}",
                value: "{value}",
                oninput: move |e| {
                    if let Ok(n) = e.value().parse() {
                        on_change.call(n);
                    }
                },
            }
        }
    }
}

#[component]
fn Checkbox(text: String, value: bool, on_change: EventHandler<bool>) -> Element {
    rsx! {
        label { class: "flex items-center gap-2 cursor-pointer",
            input {
                class: "accent-brand-udder-pink-hover",
                r#type: "checkbox",
                checked: value,
                onchange: move |e| on_change.call(e.checked()),
            }
            "{text}"
        }
    }
}

#[component]
fn CharField(text: String, value: Option<char>, on_change: EventHandler<Option<char>>) -> Element {
    rsx! {
        label { class: "flex items-center gap-2",
            "{text}"
            input {
                class: "w-[3ch] px-2 py-1 text-center bg-transparent border border-line rounded outline-none focus:border-brand-udder-pink-hover",
                r#type: "text",
                maxlength: "1",
                placeholder: "none",
                value: value.map(String::from).unwrap_or_default(),
                oninput: move |e| on_change.call(e.value().chars().last()),
            }
        }
    }
}

#[component]
fn CaseSelect(value: WordCase, on_change: EventHandler<WordCase>) -> Element {
    let value = match value {
        WordCase::Lower => "lower",
        WordCase::Capitalized => "capitalized",
        WordCase::Upper => "upper",
    };
    let options = vec![
        SelectOption {
            value: "lower".into(),
            label: "lowercase (kuhkey)".into(),
        },
        SelectOption {
            value: "capitalized".into(),
            label: "capitalized (Kuhkey)".into(),
        },
        SelectOption {
            value: "upper".into(),
            label: "uppercase (KUHKEY)".into(),
        },
    ];

    rsx! {
        Select {
            value,
            options,
            onchange: move |e: FormEvent| {
                on_change.call(match e.value().as_str() {
                    "lower" => WordCase::Lower,
                    "upper" => WordCase::Upper,
                    _ => WordCase::Capitalized,
                });
            },
        }
    }
}

#[component]
pub fn GeneratorSettings(
    kind: SettingsKind,
    mut password_options: Signal<PasswordOptions>,
    mut username_options: Signal<UsernameOptions>,
    mut passphrase_options: Signal<PassphraseOptions>,
    mut mode: Signal<SettingsKind>,
    on_back: EventHandler<()>,
    #[props(default)] home_gen: bool,
) -> Element {
    let pw = password_options();
    let user = username_options();
    let pp = passphrase_options();
    let kind = if home_gen || kind != SettingsKind::Username {
        mode()
    } else {
        kind
    };
    let mut generated = use_signal(String::new);
    let mut generate_error = use_signal(|| None::<String>);
    let generate = move |_| {
        let result = match kind {
            SettingsKind::Password => {
                generate_password(&password_options()).map_err(|e| e.to_string())
            }
            SettingsKind::Passphrase => {
                generate_passphrase(&passphrase_options()).map_err(|e| e.to_string())
            }
            SettingsKind::Username => {
                generate_username(&username_options()).map_err(|e| e.to_string())
            }
        };
        match result {
            Ok(s) => {
                generated.set(s);
                generate_error.set(None);
            }
            Err(e) => generate_error.set(Some(e)),
        }
    };

    rsx! {
        div { class: "min-h-screen p-4 flex flex-col gap-3 bg-page text-fg",
            div { class: "flex items-center justify-between",
                Button { onclick: move |_| on_back.call(()), BackIcon {} }
                if home_gen || kind != SettingsKind::Username {
                    div { class: "flex gap-3",
                        Button {
                            class: if kind == SettingsKind::Password { "border-brand-udder-pink-hover" } else { "" },
                            onclick: move |_| mode.set(SettingsKind::Password),
                            "Password"
                        }
                        Button {
                            class: if kind == SettingsKind::Passphrase { "border-brand-udder-pink-hover" } else { "" },
                            onclick: move |_| mode.set(SettingsKind::Passphrase),
                            "Passphrase"
                        }
                        if home_gen {
                            Button {
                                class: if kind == SettingsKind::Username { "border-brand-udder-pink-hover" } else { "" },
                                onclick: move |_| mode.set(SettingsKind::Username),
                                "Username"
                            }
                        }
                    }
                }
            }
            if home_gen {
                div { class: "flex gap-3",
                    input {
                        class: "flex-1 min-w-0 px-3 py-2 bg-transparent border border-line rounded outline-none font-mono",
                        readonly: true,
                        placeholder: "Press \"Generate\"",
                        value: "{generated}",
                    }
                    Button {
                        onclick: move |_| {
                            //TODO: copy to clipboard
                        },
                        "⧉"
                    }
                    Button { onclick: generate, "Generate" }
                }
                if let Some(msg) = generate_error() {
                    p { class: "text-sm text-error", "{msg}" }
                }
            }
            match kind {
                SettingsKind::Password => rsx! {
                    div { class: "flex flex-col gap-3 p-3 border border-line rounded outline-none",
                        NumberField { text: "Length", value: pw.length, on_change: move |v| password_options.write().length = v }
                        Checkbox { text: "A-Z", value: pw.uppercase, on_change: move |v| password_options.write().uppercase = v }
                        Checkbox { text: "a-z", value: pw.lowercase, on_change: move |v| password_options.write().lowercase = v }
                        Checkbox { text: "0-9", value: pw.numbers, on_change: move |v| password_options.write().numbers = v }
                        Checkbox { text: "!&@%#", value: pw.symbols, on_change: move |v| password_options.write().symbols = v }
                        Checkbox { text: "Exclude lookalikes", value: pw.exclude_lookalikes, on_change: move |v| password_options.write().exclude_lookalikes = v }
                    }
                },
                SettingsKind::Username => rsx! {
                    div { class: "flex flex-col gap-3 p-3 border border-line rounded outline-none",
                        NumberField { text: "Max length", value: user.max_length, max: MAXIMUM_USERNAME_LENGTH, on_change: move |v| username_options.write().max_length = v }
                        NumberField { text: "Words", value: user.word_count, max: MAXIMUM_USERNAME_WORD_COUNT, on_change: move |v| username_options.write().word_count = v }
                        CaseSelect { value: user.case, on_change: move |v| username_options.write().case = v }
                        Checkbox { text: "Separator \"_\"", value: user.seperator, on_change: move |v| username_options.write().seperator = v }
                        Checkbox { text: "Numbers", value: user.numbers, on_change: move |v| username_options.write().numbers = v }
                        Checkbox { text: "Numbers in front", value: user.numbers_front, on_change: move |v| username_options.write().numbers_front = v }
                        NumberField { text: "Digits", value: user.numbers_len, max: MAXIMUM_USERNAME_DIGITS, on_change: move |v| username_options.write().numbers_len = v }
                    }
                },
                SettingsKind::Passphrase => rsx!{
                    div { class: "flex flex-col gap-3 p-3 border border-line rounded outline-none",
                        NumberField { text: "Words", value: pp.word_count, max: MAXIMUM_PASSPHRASE_WORD_COUNT, on_change: move |v| passphrase_options.write().word_count = v }
                        CaseSelect { value: pp.case, on_change: move |v| passphrase_options.write().case = v }
                        Checkbox { text: "Number", value: pp.number, on_change: move |v| passphrase_options.write().number = v }
                        CharField { text: "Separator", value: pp.seperator, on_change: move |v| passphrase_options.write().seperator = v }
                    }
                }
            }
        }
    }
}
