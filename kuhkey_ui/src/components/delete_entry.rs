use crate::shared::TrashIcon;
use dioxus::prelude::*;

// "are you sure?" popup before an entry gets deleted
#[component]
pub fn DeleteEntry(
    name: String,
    vault: String,
    on_cancel: EventHandler<()>,
    on_delete: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "fixed inset-0 z-10 flex items-center justify-center bg-brand-ink/45",
            div {
                class: "flex w-[320px] flex-col gap-3.5 rounded-[20px] bg-brand-white p-6 text-brand-ink shadow-dialog",
                role: "dialog",
                aria_modal: "true",

                div { class: "flex size-10 items-center justify-center rounded-full bg-danger/12 text-danger",
                    TrashIcon { size: 20 }
                }

                div { class: "flex flex-col gap-1",
                    h2 { class: "text-lg leading-[normal] font-bold break-words", "Delete {name}?" }
                    p { class: "text-[13px] leading-[19px] text-neutral-600 break-words",
                        "This removes the login from your {vault} vault. You can’t undo this."
                    }
                }

                div { class: "flex gap-2",
                    button {
                        class: "flex h-[38px] flex-1 items-center justify-center rounded-xl border border-neutral-500 bg-brand-white hover:bg-neutral-100 text-[13px] font-semibold cursor-pointer",
                        r#type: "button",
                        onclick: move |_| on_cancel.call(()),
                        "Cancel"
                    }
                    button {
                        class: "flex h-[38px] flex-1 items-center justify-center gap-1.5 rounded-xl bg-danger hover:bg-danger/90 text-[13px] font-semibold text-brand-white cursor-pointer",
                        r#type: "button",
                        onclick: move |_| on_delete.call(()),
                        TrashIcon {}
                        "Delete"
                    }
                }
            }
        }
    }
}
