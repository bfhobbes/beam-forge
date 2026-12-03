# egui instead of Svelte for the UI: evaluation

Status: evaluated 2026-12-02. Recommendation: don't switch the main app now; run the simulator spike (#62) first.

## The question

Should Beam Forge replace its UI layer (SvelteKit + Svelte 5 + shadcn-svelte in a Tauri webview) with egui, a pure-Rust UI?

egui is not "native" in the OS-widget sense: it is an immediate-mode library that draws every widget itself on the GPU (through `eframe`, with `wgpu` or OpenGL) and redraws the UI each frame. It is "native" in the sense of pure Rust with no webview. Peers in that class: iced, Slint, gpui.

## Evidence from SolidCraft

`tangency-labs/solidcraft` (Rust CAD app; `bfhobbes/solidcraft` is a fork), read at commit `ba0189f9` (2026-12-03):

- egui 0.37 through eframe on `wgpu`, with AccessKit, Wayland and X11 features.
- About 630k lines of Rust in `crates/ui-egui`, plus a 92k-line in-house component kit (`crates/ui-kit`): tokenised controls, windows, menus, docking panels, preferences, theme files. egui provides primitives; a designed product needs its own kit.
- They vendor a patched egui 0.37 (`vendor/egui`, see `vendor/README.md`): a context-lock deadlock that froze the window, repaint-on-pointer-move control, atomic settings saves (two windows corrupted the file), an event-loop hook, and graphics fixes.
- `docs/design/graphics.md` decision log (2026-11-24..28): remove vendored graphics patches, stock egui-wgpu, D3D12 by default on Windows, a software fallback, a crash probe, "never crash because of graphics". wgpu start-up on varied hardware was a real cost.

## What a switch would replace in Beam Forge

Measured on `main` at v0.2.7:

| Area                                                       | Size                                                                                     |
| ---------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| Svelte + TS UI code (`src/`, excluding bindings and tests) | about 18k lines; largest: `machine/` 4.5k, `canvas/` 3k, `document/` 1.8k, `shell/` 1.5k |
| Frontend tests                                             | 56 files, 8.3k lines, 480 tests                                                          |
| shadcn components + Tailwind styling                       | 1.8k lines                                                                               |
| Simulator frontend                                         | 2.9k lines                                                                               |
| Rust for comparison                                        | `bf-core` 24k, `src-tauri` 4.9k, `bf-sim` 4.8k                                           |

Tauri also provides: the command/IPC layer and 57 `ts-rs` bindings, installers (NSIS, MSI, AppImage, `.deb`) with the simulator sidecar, the signed updater (`tauri-plugin-updater` and the `updates` branch manifest), dialog/clipboard/process plugins, the browser preview, and the web smoke test.

## Pros

- **One language, one process.** The design document, selection and undo/redo would live in Rust next to `bf-core`: no IPC serialisation, no bindings drift, no TypeScript copies of geometry logic.
- **No WebKitGTK on the Linux laser laptop.** The Linux webview is Tauri's weakest platform; a GPU-drawn UI behaves the same on Windows and Linux. (No WebKitGTK problems are logged yet, so this is prevention, not a fix.)
- **Canvas and live toolpath preview.** Drawing paths with `wgpu` directly (as SolidCraft's viewport does) scales better for large designs than a canvas element in the webview, if geometry is cached on the GPU. egui's own painter re-tessellates shapes every frame.
- **Smaller binary, faster start**, and no npm toolchain in CI.
- **UI tests in Rust**: `egui_kittest` drives widgets through their accessibility labels.

## Cons

- **Rewrite cost.** Roughly 20-25k lines including tests, with feature work paused meanwhile.
- **A design system of our own.** shadcn and Tailwind give a polished look for free; in egui every dialog, dropdown, command palette, tooltip and toast is built by hand. That is SolidCraft's 92k-line kit.
- **Packaging and updates.** Installers, the sidecar and the signed updater all come from Tauri. `cargo-packager` (from the Tauri maintainers) covers bundling and has an updater crate; whether the current signing key and manifest carry over is unverified.
- **Text input.** egui's text editing and IME are less mature than a browser's; its text rendering is basic. (Design text is already outlined by `rustybuzz`, so this affects UI text only.)
- **GPU start-up risk on Linux.** Likely needs the OpenGL backend or a software fallback on the laptop.
- **Slower UI iteration.** No hot module reload; every tweak is a Rust rebuild.
- **Linux accessibility.** AccessKit is strong on Windows and macOS, less complete on Linux than WebKitGTK.

## Options

1. **Stay on Svelte + Tauri** (current recommendation for the main app).
2. **Simulator spike** (#62): rebuild the separate, small simulator app in egui and measure it on the Linux laptop before deciding anything for the main app.
3. **Hybrid**: keep Svelte for panels and dialogs, move only the canvas to `wgpu`. Tauri doesn't make embedding a `wgpu` surface in the webview window easy; needs its own spike.
4. **Full switch**: only if the spike's numbers and the effort of building widgets justify it.
