use crate::shared::{FieldLable, Input, PasswordInput};
use dioxus::prelude::*;

// text next to the bar
fn strength_text(points: i32) -> String {
    if points == 4 {
        "Very strong".to_string()
    } else if points == 3 {
        "Strong".to_string()
    } else if points == 2 {
        "Okay".to_string()
    } else {
        "Weak".to_string()
    }
}

// class for one piece of the bar
fn bar_class(piece: i32, points: i32) -> String {
    if piece >= points {
        "h-1 flex-1 rounded-[2px] bg-neutral-500/30".to_string() // empty piece
    } else if points >= 3 {
        "h-1 flex-1 rounded-[2px] bg-success".to_string()
    } else {
        "h-1 flex-1 rounded-[2px] bg-error".to_string()
    }
}

// arrow left ICON
#[component]
fn BackIcon() -> Element {
    rsx! {
        svg {
            width: "16",
            height: "16",
            view_box: "0 0 16 16",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.33333",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M8 12.6667L3.33333 8L8 3.33333" }
            path { d: "M12.6667 8H3.33333" }
        }
    }
}

// check mark ICON 
#[component]
fn CheckIcon() -> Element {
    rsx! {
        svg {
            width: "16",
            height: "16",
            view_box: "0 0 16 16",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.33333",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M13.3333 4L6 11.3333L2.66667 8" }
        }
    }
}


#[component]
pub fn CreateVault(on_back: EventHandler<()>) -> Element {
    let mut name = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut confirm = use_signal(String::new);
    let mut shown = use_signal(|| 0);

    // TODO: real psw strength
    let points = 2;
    let text = strength_text(points);
    let text_color = if points >= 3 {
        "text-success"
    } else {
        "text-error"
    };

    // both psw fields are the same
    let same = !confirm().is_empty() && confirm() == password();

    // only with a name and the same psw twice
    let can_create = !name().is_empty() && same;

    rsx! {
        div { class: "min-h-screen bg-cow-spots flex flex-col items-center justify-center p-5",
            //card
            form {
                class: "flex w-[300px] flex-col items-start gap-3.5 bg-brand-white text-brand-ink shadow-card p-6 rounded-[20px]",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    if can_create {
                        //TODO: kuhkey_core, create and save the vault
                        on_back.call(());
                    }
                },

                //header with back button
                div { class: "flex w-full items-center gap-2.5",
                    button {
                        class: "flex size-8 shrink-0 items-center justify-center rounded-[10px] hover:bg-neutral-100 cursor-pointer",
                        r#type: "button", // so it doesnt submit the form
                        onclick: move |_| on_back.call(()),
                        BackIcon {}
                    }
                    div { class: "flex flex-col gap-0.5",
                        h2 { class: "text-lg font-bold", "Create a new vault" }
                        p { class: "text-xs text-neutral-600", "Name it and set a master password." }
                    }
                }

                //vault name
                div { class: "flex w-full flex-col gap-1.5",
                    FieldLable { text: "Vault name" }
                    Input {
                        value: "{name}",
                        placeholder: "e.g. Work",
                        oninput: move |e: FormEvent| name.set(e.value()),
                    }
                }

                //master psw + strength bar
                div { class: "flex w-full flex-col gap-1.5",
                    FieldLable { text: "Master password" }
                    PasswordInput {
                        value: "{password}",
                        placeholder: "Enter master password",
                        oninput: move |e: FormEvent| password.set(e.value()),
                        show: shown() == 1,
                        on_toggel: move |_| {
                            if shown() == 1 {
                                shown.set(0); 
                            } else {
                                shown.set(1); 
                            }
                        },
                    
                    }
                    div { class: "flex w-full items-center gap-2.5",
                        div { class: "flex flex-1 gap-1",
                            for piece in 0..4 {
                                div { class: bar_class(piece, points) }
                            }
                        }
                        span { class: "text-xs font-semibold {text_color}", "{text}" }
                    }
                }

                //confirm psw
                div { class: "flex w-full flex-col gap-1.5",
                    FieldLable { text: "Confirm password" }
                    PasswordInput {
                        value: "{confirm}",
                        placeholder: "Repeat master password",
                        oninput: move |e: FormEvent| confirm.set(e.value()),
                        show: shown() == 2,
                        on_toggel: move |_| {
                            if shown() == 2 {
                                shown.set(0); 
                            } else {
                                shown.set(2); 
                        }
                    },
                }
                    if same {
                        div { class: "flex items-center gap-1.5 text-success",
                            CheckIcon {}
                            span { class: "text-xs font-medium", "Passwords match" }
                        }
                    } else if !confirm().is_empty() {
                        span { class: "text-xs font-medium text-error", "Passwords don't match" }
                    }
                }

                button {
                    class: "flex h-[42px] w-full justify-center items-center bg-brand-udder-pink hover:bg-brand-udder-pink-hover text-brand-ink font-semibold rounded-xl cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed",
                    r#type: "submit",
                    disabled: !can_create,
                    "Create vault"
                }
            }
        }
    }
}