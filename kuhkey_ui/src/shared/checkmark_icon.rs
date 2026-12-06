use dioxus::prelude::*;

// check mark ICON
#[component]
pub fn CheckIcon() -> Element {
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
