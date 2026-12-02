use dioxus::prelude::*;

// arrow left ICON
#[component]
pub fn BackIcon() -> Element {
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
