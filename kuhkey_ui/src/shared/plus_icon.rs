use dioxus::prelude::*;

// plus ICON
#[component]
pub fn PlusIcon() -> Element {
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
            path { d: "M3.33333 8H12.6667" }
            path { d: "M8 3.33333V12.6667" }
        }
    }
}
