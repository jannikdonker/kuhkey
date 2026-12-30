# kuhkey_ext – Setup

## How it works

The popup UI is a Dioxus app written in Rust. WXT only provides the extension shell (manifest, background, content script, bundling).

```
kuhkey_core     Rust logic (crypto, vault, generator)
kuhkey_ui       the whole UI (same as the desktop app)
kuhkey_ext      only src/lib.rs, mounts kuhkey_ui::App with #[wasm_bindgen(start)]
  ↓ wasm-pack build
web/wasm/       .wasm + JS wrapper
  ↓ main.ts only calls init()
web/            WXT project → .output/chrome-mv3/
```

- The popup shows the same UI as the desktop app. Change the UI in `kuhkey_ui/src/`, not here.
- `src/lib.rs`: starts Dioxus with `kuhkey_ui::App` and mounts it into `<div id="main">` in `entrypoints/popup/index.html`.
- Styling comes from `entrypoints/popup/style.css`. It loads Tailwind and the shared design file `kuhkey_ui/assets/theme.css` (the same file desktop uses), and only sets the popup size.
- Images used by `kuhkey_ui` (e.g. the logo) are copied into `web/public/`, see `kuhkey_ui/src/images.rs`.

Things to keep in mind (MV3 CSP allows no `eval`):
- Don't use `document::eval`, `document::Title` & co. from Dioxus, they need `eval`.
- Don't use `asset!()` (that only works with `dx`). Put static files in `web/public/`, they are served from the extension root (e.g. `/cow.jpeg`).

## First-time setup

Prerequisites: Rust ([rustup.rs](https://rustup.rs), on Windows with the C++ Build Tools) and Node.js ≥ 18.

Once per machine:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
```

Then reopen your terminal.

Build the project:

```bash
# in kuhkey_ext/web/
npm install
npm run wasm   # = wasm-pack build --target web --out-dir web/wasm (in kuhkey_ext/)
npm run dev
```

`web/wasm/`, `node_modules/` and `.output/` are not in Git and have to be generated on every machine.

## Connect to the desktop app

The extension shows the same vaults as the desktop app and the CLI. It can't open files itself, so it asks the desktop app for them (Chrome calls this [native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging)).

Start the desktop app once, it then registers itself with Chrome. It doesn't have to stay open. This only works in Google Chrome for now.

- Extension side: `kuhkey_ui/src/storage/browser.rs`
- Desktop side: `kuhkey_desktop/src/native_host.rs` (answers the messages) and `register.rs` (tells Chrome where the app is)

## Workflow

- Changes in `web/`: reload automatically.
- Changes to the Rust code (the whole UI): run `npm run wasm` again.
- `npm run build` creates the finished extension in `web/.output/chrome-mv3/`; load it via `chrome://extensions` → "Load unpacked".

## Troubleshooting

- **`Open the KuhKey desktop app once to connect`**: start the desktop app once, then open the popup again. If it still shows up, check that the ID in `chrome://extensions` is the `EXTENSION_ID` from `kuhkey_desktop/src/register.rs`.
- **`can't find library`**: `src/lib.rs` is missing.
- **`command not found` / `not recognized`**: tool not installed, or terminal not reopened.
- **`Could not read package.json`**: `npm` run in the wrong folder; it must run in `web/`.
- **`Permission denied` on `node_modules/.bin/wxt`**: cloud-sync folder. Delete `node_modules`, run `npm install`, and preferably keep the repo outside of Nextcloud/OneDrive.
- **CSP error when loading the WASM**: add this under `manifest` in `wxt.config.ts`:
  ```ts
  content_security_policy: {
    extension_pages: "script-src 'self' 'wasm-unsafe-eval'; object-src 'self';",
  },
  ```
