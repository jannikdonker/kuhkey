use crate::shared::{BackIcon, CopyIcon, IconButton, RefreshIcon, Toggle};
use dioxus::prelude::*;
use kuhkey_core::generator::{
    MAXIMUM_PASSPHRASE_WORD_COUNT, MAXIMUM_PASSWORD_LENGTH, MAXIMUM_USERNAME_DIGITS,
    MAXIMUM_USERNAME_LENGTH, MAXIMUM_USERNAME_WORD_COUNT, PassphraseOptions, PasswordOptions,
    UsernameOptions, WordCase, generate_passphrase, generate_password, generate_username,
};

const CARD: &str = "rounded-[14px] border border-neutral-300 bg-brand-white p-4";
const SEGMENTS: &str = "flex rounded-xl border border-neutral-300 bg-neutral-100 p-1";
const DIVIDER: &str = "my-2 border-t border-neutral-300";

#[derive(Clone, Copy, PartialEq)]
pub enum SettingsKind {
    Username,
    Password,
    Passphrase,
}

fn char_class(c: char) -> &'static str {
    if c.is_ascii_digit() {
        "text-focus"
    } else if c.is_alphabetic() {
        ""
    } else {
        "text-success"
    }
}

#[component]
fn SegmentButton(
    #[props(into)] label: String,
    active: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: if active {
                "px-3.5 py-1 rounded-lg bg-brand-white shadow-sm text-[13px] font-semibold cursor-pointer"
            } else {
                "px-3.5 py-1 rounded-lg text-[13px] text-muted hover:text-brand-ink cursor-pointer"
            },
            onclick: move |e| onclick.call(e),
            "{label}"
        }
    }
}

#[component]
fn SliderRow(
    text: String,
    value: usize,
    #[props(default = 1)] min: usize,
    max: usize,
    on_change: EventHandler<usize>,
) -> Element {
    let pct = value.clamp(min, max).saturating_sub(min) * 100 / max.saturating_sub(min).max(1);
    let mut draft = use_signal(|| None::<String>);
    let mut commit = move || {
        if let Some(text) = draft.take() {
            if let Ok(n) = text.parse::<usize>() {
                on_change.call(n.clamp(min, max));
            }
        }
    };
    rsx! {
        div { class: "flex items-center gap-4 py-1.5",
            span { class: "w-24 shrink-0 text-sm font-medium", "{text}" }
            input {
                class: "range-slider flex-1 min-w-0",
                r#type: "range",
                min: "{min}",
                max: "{max}",
                value: "{value}",
                style: "--fill: {pct}%",
                oninput: move |e| {
                    if let Ok(n) = e.value().parse() {
                        on_change.call(n);
                    }
                },
            }
            input {
                class: "no-spin w-12 rounded-lg bg-neutral-100 px-2 py-0.5 text-center text-[13px] font-semibold outline-none focus:ring-2 focus:ring-brand-udder-pink",
                r#type: "number",
                min: "{min}",
                max: "{max}",
                value: draft().unwrap_or_else(|| value.to_string()),
                oninput: move |e| {
                    let text = e.value();
                    if let Ok(n) = text.parse::<usize>() {
                        if (min..=max).contains(&n) {
                            on_change.call(n);
                        }
                    }
                    draft.set(Some(text));
                },
                onblur: move |_| commit(),
                onkeydown: move |e| {
                    if e.key() == Key::Enter {
                        commit();
                    }
                },
            }
        }
    }
}

#[component]
fn CaseSelect(value: WordCase, on_change: EventHandler<WordCase>) -> Element {
    rsx! {
        div { class: "flex items-center gap-4 py-1.5",
            span { class: "flex-1 text-sm font-medium", "Case" }
            div { class: SEGMENTS,
                for (case, label) in [
                    (WordCase::Lower, "kuhkey"),
                    (WordCase::Capitalized, "Kuhkey"),
                    (WordCase::Upper, "KUHKEY"),
                ] {
                    SegmentButton {
                        key: "{label}",
                        label,
                        active: value == case,
                        onclick: move |_| on_change.call(case),
                    }
                }
            }
        }
    }
}

#[component]
fn SeparatorField(value: Option<char>, on_change: EventHandler<Option<char>>) -> Element {
    rsx! {
        div { class: "flex items-center gap-2",
            div { class: "flex-1 min-w-0",
                div { class: "text-sm font-medium", "Separator" }
                div { class: "text-xs text-muted", "Between words, empty = none" }
            }
            input {
                class: "w-10 rounded-lg bg-neutral-100 py-1 text-center font-mono text-sm outline-none focus:ring-2 focus:ring-brand-udder-pink",
                r#type: "text",
                maxlength: "1",
                value: value.map(String::from).unwrap_or_default(),
                oninput: move |e| on_change.call(e.value().chars().last()),
            }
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
    let show_tabs = home_gen || kind != SettingsKind::Username;
    let kind = if show_tabs { mode() } else { kind };
    let numbers_where = if user.numbers_front { "front" } else { "end" };

    let mut generated = use_signal(String::new);
    let mut generate_error = use_signal(|| None::<String>);
    let generate = move |_| {
        let result = match kind {
            SettingsKind::Password => generate_password(&password_options()),
            SettingsKind::Passphrase => generate_passphrase(&passphrase_options()),
            SettingsKind::Username => generate_username(&username_options()),
        };
        match result {
            Ok(s) => {
                generated.set(s);
                generate_error.set(None);
            }
            Err(e) => generate_error.set(Some(e.to_string())),
        }
    };

    let tabs = if home_gen {
        vec![
            (SettingsKind::Password, "Password"),
            (SettingsKind::Username, "Username"),
            (SettingsKind::Passphrase, "Passphrase"),
        ]
    } else {
        vec![
            (SettingsKind::Password, "Password"),
            (SettingsKind::Passphrase, "Passphrase"),
        ]
    };

    rsx! {
        div { class: "light-only min-h-screen flex flex-col gap-4 px-4 pb-4 bg-neutral-100 text-brand-ink",
            div { class: "flex h-14 shrink-0 items-center gap-2",
                IconButton { title: "Back", onclick: move |_| on_back.call(()), BackIcon {} }
                h1 { class: "text-xl font-bold", "Generator" }
                div { class: "flex-1" }
                if show_tabs {
                    div { class: SEGMENTS,
                        for (tab, label) in tabs {
                            SegmentButton {
                                key: "{label}",
                                label,
                                active: kind == tab,
                                onclick: move |_| mode.set(tab),
                            }
                        }
                    }
                }
            }

            if home_gen {
                section { class: CARD,
                    div { class: "flex items-center gap-3",
                        div { class: "flex-1 min-w-0 font-mono text-2xl font-medium break-all",
                            if generated().is_empty() {
                                span { class: "text-base text-muted", "Press \"Generate\"" }
                            }
                            for (i, c) in generated().chars().enumerate() {
                                span { key: "{i}", class: char_class(c), "{c}" }
                            }
                        }
                        button {
                            class: "flex size-[38px] shrink-0 items-center justify-center rounded-xl bg-neutral-100 hover:bg-neutral-300/40 cursor-pointer",
                            r#type: "button",
                            title: "Generate",
                            onclick: generate,
                            RefreshIcon {}
                        }
                        button {
                            class: "flex h-[38px] shrink-0 items-center justify-center gap-1.5 px-3.5 rounded-xl bg-brand-udder-pink hover:bg-brand-udder-pink-hover text-[13px] font-semibold cursor-pointer",
                            r#type: "button",
                            onclick: move |_| {
                                //TODO: copy to clipboard
                            },
                            CopyIcon {}
                            "Copy"
                        }
                    }
                    if let Some(msg) = generate_error() {
                        p { class: "mt-2 text-sm text-error", "{msg}" }
                    }
                }
            }

            section { class: "{CARD} flex flex-col",
                match kind {
                    SettingsKind::Password => rsx! {
                        SliderRow { text: "Length", value: pw.length, max: MAXIMUM_PASSWORD_LENGTH, on_change: move |v| password_options.write().length = v }
                        div { class: DIVIDER }
                        div { class: "grid grid-cols-2 gap-x-8 gap-y-3",
                            Toggle { text: "Uppercase", subtitle: "A–Z", value: pw.uppercase, on_change: move |v| password_options.write().uppercase = v }
                            Toggle { text: "Lowercase", subtitle: "a–z", value: pw.lowercase, on_change: move |v| password_options.write().lowercase = v }
                            Toggle { text: "Numbers", subtitle: "0–9", value: pw.numbers, on_change: move |v| password_options.write().numbers = v }
                            Toggle { text: "Symbols", subtitle: "!@#$%&*", value: pw.symbols, on_change: move |v| password_options.write().symbols = v }
                            Toggle { text: "Avoid look-alikes", subtitle: "0 O o 1 I l", value: pw.exclude_lookalikes, on_change: move |v| password_options.write().exclude_lookalikes = v }
                        }
                    },
                    SettingsKind::Username => rsx! {
                        SliderRow { text: "Words", value: user.word_count, max: MAXIMUM_USERNAME_WORD_COUNT, on_change: move |v| username_options.write().word_count = v }
                        SliderRow { text: "Max length", value: user.max_length, min: 4, max: MAXIMUM_USERNAME_LENGTH, on_change: move |v| username_options.write().max_length = v }
                        if user.numbers {
                            SliderRow { text: "Digits", value: user.numbers_len, max: MAXIMUM_USERNAME_DIGITS, on_change: move |v| username_options.write().numbers_len = v }
                        }
                        CaseSelect { value: user.case, on_change: move |v| username_options.write().case = v }
                        div { class: DIVIDER }
                        div { class: "grid grid-cols-2 gap-x-8 gap-y-3",
                            Toggle { text: "Separator", subtitle: "Put \"_\" between words", value: user.seperator, on_change: move |v| username_options.write().seperator = v }
                            Toggle { text: "Add numbers", subtitle: "{user.numbers_len} digits at the {numbers_where}", value: user.numbers, on_change: move |v| username_options.write().numbers = v }
                            if user.numbers {
                                Toggle { text: "Numbers in front", subtitle: "Instead of at the end", value: user.numbers_front, on_change: move |v| username_options.write().numbers_front = v }
                            }
                        }
                    },
                    SettingsKind::Passphrase => rsx! {
                        SliderRow { text: "Words", value: pp.word_count, max: MAXIMUM_PASSPHRASE_WORD_COUNT, on_change: move |v| passphrase_options.write().word_count = v }
                        CaseSelect { value: pp.case, on_change: move |v| passphrase_options.write().case = v }
                        div { class: DIVIDER }
                        div { class: "grid grid-cols-2 gap-x-8 gap-y-3",
                            Toggle { text: "Add number", subtitle: "1 digit after a random word", value: pp.number, on_change: move |v| passphrase_options.write().number = v }
                            SeparatorField { value: pp.seperator, on_change: move |v| passphrase_options.write().seperator = v }
                        }
                    },
                }
            }
        }
    }
}
