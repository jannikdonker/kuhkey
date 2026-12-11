use dioxus::prelude::*;

// dice ICON for the psw generator
#[component]
pub fn GeneratorIcon() -> Element {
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
            path { d: "M2.66667 6.66667H8C8.73638 6.66667 9.33333 7.26362 9.33333 8V13.3333C9.33333 14.0697 8.73638 14.6667 8 14.6667H2.66667C1.93029 14.6667 1.33333 14.0697 1.33333 13.3333V8C1.33333 7.26362 1.93029 6.66667 2.66667 6.66667Z" }
            path { d: "M11.9467 9.33333L14.28 7C14.5274 6.72566 14.6643 6.36939 14.6643 6C14.6643 5.63061 14.5274 5.27434 14.28 5L10.9467 1.72C10.6723 1.47264 10.3161 1.33574 9.94667 1.33574C9.57728 1.33574 9.221 1.47264 8.94667 1.72L6.66667 4" }
            path { d: "M4 12H4.00667" }
            path { d: "M6.66667 9.33333H6.67333" }
            path { d: "M10 4H10.0067" }
            path { d: "M12 6H12.0067" }
        }
    }
}
