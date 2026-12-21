use dioxus::prelude::*;

// loading spinner ICON
#[component]
pub fn SpinnerIcon() -> Element {
    rsx! {
        svg {
            class: "animate-spin",
            width: "16",
            height: "16",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2.5",
            stroke_linecap: "round",
            circle {
                cx: "12",
                cy: "12",
                r: "10",
                stroke_opacity: "0.25",
            }
            path {
                d: "M12 2a10 10 0 0 1 10 10",
            }
        }
    }
}
