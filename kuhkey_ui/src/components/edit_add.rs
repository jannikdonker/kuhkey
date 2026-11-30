use dioxus::prelude::*;
use kuhkey_core::Entry;
use kuhkey_core::generator::{MAXIMUM_PASSWORD_LENGTH, PasswordOptions, generate_password};

#[component]
fn NumberField(text: String, mut state: Signal<usize>) -> Element {
    rsx! {
        label { class: "flex items-center gap-2",
            "{text}"
            input {
                class: "w-16 px-2 py-1 bg-transparent border border-black dark:border-white rounded outline-none focus:border-[#FA8DAD]",
                r#type: "number",
                min: "1",
                max: "{MAXIMUM_PASSWORD_LENGTH}",
                value: "{state}",
                oninput: move |e| {
                    if let Ok(n) = e.value().parse() {
                        state.set(n);
                    }
                },
            }
        }
    }
}

#[component]
fn Checkbox(text: String, mut state: Signal<bool>) -> Element {
    rsx! {
        label { class: "flex items-center gap-2 cursor-pointer",
            input {
                class: "accent-[#FA8DAD]",
                r#type: "checkbox",
                checked: state(),
                onchange: move |e| state.set(e.checked()),
            }
            "{text}"
        }
    }
}

#[component]
pub fn EditAdd(
    entry: Entry,
    on_save: EventHandler<Entry>,
    on_cancel: EventHandler<()>,
    //TODO: new: bool, (differentiate between add and edit)
) -> Element {
    let mut name = use_signal(|| entry.get_name().to_owned());
    let mut username = use_signal(|| entry.get_username().to_owned());
    let mut password = use_signal(|| entry.get_password().to_owned());
    let mut url = use_signal(|| entry.get_url().to_owned());
    let mut notes = use_signal(|| entry.get_notes().to_owned());
    let length = use_signal(|| 20usize);
    let uppercase = use_signal(|| true);
    let lowercase = use_signal(|| true);
    let numbers = use_signal(|| true);
    let symbols = use_signal(|| true);
    let exclude_lookalikes = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let input_class = "w-full px-3 py-2 bg-transparent border border-black dark:border-white rounded outline-none focus:border-[#FA8DAD]";

    //TODO: design
    rsx! {
      div { class: "min-h-screen p-4 flex flex-col gap-3 bg-white dark:bg-[#242424] text-black dark:text-white",
            div { class: "flex flex-col gap-3 w-full px-3 py-2 border border-black dark:border-white rounded outline-none focus:border-[#FA8DAD]",
                input { class: input_class, value: "{name}", oninput: move |e| name.set(e.value()) }
                input { class: input_class, value: "{url}", oninput: move |e| url.set(e.value()) }
                input { class: input_class, value: "{username}", oninput: move |e| username.set(e.value()) }
                div {
                    input { class: input_class, value: "{password}", oninput: move |e| password.set(e.value()) }
                    div { class: "flex flex-wrap gap-4 mt-2",
                        NumberField { text: "Length", state: length }
                        Checkbox { text: "A-Z", state: uppercase }
                        Checkbox { text: "a-z", state: lowercase }
                        Checkbox { text: "0-9", state: numbers }
                        Checkbox { text: "!&@%#", state: symbols }
                        Checkbox { text: "Exclude lookalikes", state: exclude_lookalikes }
                    }
                    button {
                        class: "mt-2 px-2 py-1 border border-black dark:border-white rounded hover:border-[#FA8DAD] cursor-pointer",
                        onclick: move |_| {
                            let options = PasswordOptions {
                                length: length(),
                                uppercase: uppercase(),
                                lowercase: lowercase(),
                                numbers: numbers(),
                                symbols: symbols(),
                                exclude_lookalikes: exclude_lookalikes(),
                            };
                            match generate_password(&options) {
                                Ok(pw) => {
                                    password.set(pw);
                                    error.set(None);
                                }
                                Err(e) => error.set(Some(e.to_string())),
                            }
                        },
                        "Generate"
                    }
                    if let Some(msg) = error() {
                        p { class: "mt-1 text-sm text-red-500", "{msg}" }
                    }
                }
                textarea { class: "resize-y min-h-24 px-3 py-2 bg-transparent border border-black dark:border-white rounded outline-none focus:border-[#FA8DAD]", value: "{notes}", oninput: move |e| notes.set(e.value()) }
            }

            div { class: "flex gap-3",
                button {
                    class: "px-2 py-1 border border-black dark:border-white rounded hover:border-[#FA8DAD] cursor-pointer",
                    onclick: move |_| {
                        let mut updated = entry.clone();
                        updated.set_name(&name.read());
                        updated.set_url(&url.read());
                        updated.set_username(&username.read());
                        updated.set_password(&password.read());
                        updated.set_notes(&notes.read());
                        on_save.call(updated);
                    },
                    "Save"
                }
                button {
                    class: "px-2 py-1 border border-black dark:border-white rounded hover:border-[#FA8DAD] cursor-pointer",
                    onclick: move |_| {
                        //TODO: Delete password placeholder incase of new password
                        on_cancel.call(());
                    },
                    "Cancel"
                }
            }
        }
    }
}
