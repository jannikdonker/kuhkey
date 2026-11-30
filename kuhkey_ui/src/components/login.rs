use dioxus::prelude::*;

#[component]
pub fn Login(on_login: EventHandler<()>) -> Element {
    //let mut user = use_signal(String::new);
    let mut password = use_signal(String::new);

    rsx! {
        div { class: "min-h-screen bg-white dark:bg-[#242424] text-black dark:text-white flex items-center justify-center",
        form {
            class: "flex flex-col items-center gap-5 w-73 m-5",
            onsubmit: move |evt| {
                evt.prevent_default();
                //TODO: kuhkey_core
                on_login.call(());
            },

                img {
                    src: asset!("/assets/icon-accent-512.png"),
                    class: "w-30 h-30 rounded flex items-center justify-center",
                    alt: "KuhKey logo",
                }

                h1 { class: "text-3xl tracking-tight",
                    span { class: "font-bold", "Kuh" }
                    span { class: "font-semibold", "Key" }
                }

                //TODO: vault drop down menu

                input {
                    class: "w-full px-3 py-2 bg-transparent border border-black dark:border-white rounded outline-none focus:border-[#FA8DAD]",
                    r#type: "password",
                    placeholder: "password",
                    value: "{password}",
                    oninput: move |e| password.set(e.value()),
                }

                button {
                    class: "w-full py-2 bg-[#F7A8B8] rounded hover:bg-[#FA8DAD] text-black cursor-pointer",
                    r#type: "submit",
                    "Login"
                }
            }
        }
    }
}
