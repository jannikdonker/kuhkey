use dioxus::prelude::*;

// 32px square button with only an icon inside
// title = text when you hover it, onclick can be left out for now
#[component]
pub fn IconButton(
    #[props(into)] title: String,
    onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    rsx! {
        button {
            class: "flex size-8 shrink-0 items-center justify-center rounded-[10px] hover:bg-neutral-100 cursor-pointer",
            r#type: "button",
            title: "{title}",
            onclick: move |e| {
                if let Some(onclick) = onclick {
                    onclick.call(e);
                }
            },
            {children}
        }
    }
}
