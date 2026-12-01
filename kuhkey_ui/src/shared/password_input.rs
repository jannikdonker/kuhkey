use dioxus::prelude::*;

// psw input with show /hide button

#[component]
pub fn PasswordInput(
    value: String,
    oninput: EventHandler<FormEvent>,
    show: bool,
    on_toggel: EventHandler<()>,
    #[props(default, into)] placeholder: String,
) -> Element {
    rsx! {
        div { class: "flex h-10 w-full items-center gap-2 border border-neutral-500 bg-neutral-100 px-3 rounded-xl focus-within:border-brand-udder-pink-hover",
            input {
                class: "flex-1 min-w-0 bg-transparent outline-none text-sm",
                r#type: if show { "text" } else { "password" },
                placeholder: "{placeholder}",
                value: "{value}",
                oninput: move |e| oninput.call(e),
            }
            
            button {
                class: "text-xs font-semibold cursor-pointer",
                r#type: "button", // so it doesnt submit the form
                onclick: move |_| on_toggel.call(()),
                if show { "Hide" } else { "Show" },
            }

        }
    } 
}