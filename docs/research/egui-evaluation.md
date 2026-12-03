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

## Spike results

Built in #62: `simulator-egui/` (binary `bf-simulator-egui`, `eframe`/`egui` 0.38 from crates.io, no patches) reaches feature parity with the Svelte simulator: burn view (pan, zoom, burns by power or pass, playback, picking a line), protocol inspector (filters, search, copy, export), buffer graphs, fault panel (alarms, errors, door, hold, cable pull, stall, latency, RX buffer, scenarios, clear), speed, reset, port, settings, presets, PNG export and `--launched-by-app`. Both apps sit on `crates/bf-sim-host` (clock, TCP link, launch mode, burn and inspector stores), moved unchanged out of `simulator/src-tauri/src`; the Tauri simulator re-exports it and its tests pass as before. egui starts on `wgpu` and falls back to OpenGL (`glow`) if `wgpu` fails; `BF_SIM_RENDERER=glow` forces it, and the header and stderr name the backend that ran.

### Windows (2026-12-03)

Ryzen 9 5950X, RTX 3080 Ti, Windows 11, 3840×2160. Release builds with the workspace's default release profile (no LTO or strip), Rust 1.99.1.

| Measure                                                     | Tauri + Svelte                                                                         | egui                                                                                                                           |
| ----------------------------------------------------------- | -------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| Release binary                                              | 8.8 MB (`bf-simulator.exe`, frontend embedded; uses the system WebView2)               | 14.4 MB (`bf-simulator-egui.exe`: `wgpu` with Vulkan, DX12 and GL, plus `glow` and fonts); 14.9 MB with the design kit's fonts |
| Start to first frame (median of 5 after a first run)        | 870 ms                                                                                 | 585 ms on `wgpu` (picked Vulkan), 494 ms with `WGPU_BACKEND=dx12`, 315 ms on `glow`                                            |
| Idle CPU (window open, no client, 60 s)                     | 15.8% of one core, 7 processes                                                         | 4.0% of one core, 1 process                                                                                                    |
| Frame time, 10,100 segments, view zooming every frame       | 9.7 ms p50, 12.3 ms p95 (main thread; 9.0 ms of it in the burn view's render callback) | 6.4 ms p50, 7.3 ms p95 (whole window); 3.6 ms with the view still                                                              |
| Frame time, 162,505 segments (a 10k-line job), view zooming | 183 ms p50, 216 ms p95                                                                 | 77 ms p50, 85 ms p95; 31 ms with the view still                                                                                |
| Lines of UI code                                            | 2.3k Svelte/TS/CSS + 0.2k shadcn components + 0.17k Tauri commands; tests 0.5k         | 2.6k Rust (includes `main.rs` and the ported log and burn models); with the design kit 2.8k screens + 1.1k kit; tests 0.6k     |
| Graphics backend                                            | WebView2 (Chromium)                                                                    | `wgpu` on Vulkan (its default pick here, not DX12)                                                                             |

Reading the numbers: egui starts faster, idles at a quarter of the CPU (one process instead of a webview's seven) and draws a busy burn view in roughly two thirds of the time, more so as the trace grows. It is not smaller: the binary is larger than Tauri's, which leans on the system WebView2, and once the look is matched (below) the UI takes about 3.9k lines against Svelte's 2.7k. The gaps are real but modest for this app, and the Linux laptop's numbers are still missing, so the recommendation above stands.

#### How each was measured

Build both, then run the script from the repo root (`size`, `start`, `idle` or `frame`; `tauri`, `egui` or `both`):

```sh
npm ci
npm run sim:stage   # Tauri simulator, release, frontend embedded: target/release/bf-simulator
cargo build --release -p bf-simulator-egui --bin bf-simulator-egui --example stream_job
node simulator-egui/bench/measure.mjs all both
```

- **Binary size**: the file size of each release executable.
- **Start to first frame**: wall time from spawning the process to its first painted frame, 6 runs; the first (cold) run is reported apart and the median of the other 5 is in the table. Tauri: WebView2 started with `--remote-debugging-port` (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`), reading `performance.timeOrigin` plus the `first-contentful-paint` entry over the DevTools protocol. egui: `BF_SIM_REPORT_FIRST_FRAME=1` makes it print the wall clock when its second frame starts, so the first has been presented.
- **Idle CPU**: each app on a free port, window open, no client; after 10 s settling, the CPU time of the process and its descendants over 60 s (`Win32_Process` on Windows, `/proc/*/stat` on Linux). Both run the same emulator clock thread (5 ms tick). The Svelte window polls three commands every 100 ms; the egui window repaints every 100 ms to poll the host.
- **Frame time**: speed Instant, then `stream_job` sends a 620-line hatch job (10,100 trace segments; `BF_SIM_JOB_LINES=10000` for the 162k row) and the view zooms in and out by a hair every frame for 300 frames, which rebuilds every segment's drawing, as panning does. egui: `BF_SIM_BENCH_SEGMENTS` runs the benchmark inside the app and reports eframe's per-frame CPU time (UI, tessellation and render submission, not vsync waiting). Tauri: a script over the DevTools protocol wraps `requestAnimationFrame` and times the main thread from the frame's start until after it paints; rasterising the canvas happens in WebView2's GPU process and isn't counted. The two are close, not identical, so read them as indicative.
- **Lines of UI code**: `wc -l`. Svelte: `simulator/src` without bindings and tests, shadcn components counted apart, plus the Tauri commands in `simulator/src-tauri/src/lib.rs` without its tests. egui: `simulator-egui/src` without in-file tests and `bench.rs`, and `crates/bf-egui-kit/src` without in-file tests; tests are `simulator-egui/tests/ui.rs`, `crates/bf-egui-kit/tests/kit.rs` and the in-file ones.

Re-run after the design kit, both apps in the same session (the machine ran faster for both than in the table, so compare these with each other): start to first frame 736 ms (Tauri) against 482 ms (egui, `wgpu`) and 277 ms (`glow`); frame time at 10,100 segments zooming 7.5 ms against 4.8 ms p50 (2.7 ms still); idle 13.9% against 2.7% of a core. The ratios are unchanged: the kit costs egui 0.5 MB and no measurable time.

#### Memory and a second same-session run (Windows, 2026-12-03)

`node simulator-egui/bench/measure.mjs all both`, then `memory` and `idle` for egui with `WGPU_BACKEND=dx12` and with `BF_SIM_RENDERER=glow`, then `frame both` with `BF_SIM_JOB_LINES=10000`. Memory is summed over the process tree: the Tauri simulator runs as 7 processes (the app and WebView2's browser, GPU, renderer and utility processes), egui as 1. **Private** is commit charge (what the processes allocated, including memory a graphics driver reserves); **working set** is resident memory, which counts shared DLL pages once per process and so overstates a multi-process app. Each memory run starts fresh, waits 10 s, then streams a 620-line job (about 10k segments) and 9,380 more lines (about 160k in all), at Instant speed, with everything kept on screen.

| Measure                                  | Tauri + Svelte  | egui, wgpu Vulkan (default) | egui, wgpu DX12 | egui, glow (OpenGL) |
| ---------------------------------------- | --------------- | --------------------------- | --------------- | ------------------- |
| Start to first frame (median of 5)       | 764 ms          | 475 ms                      |                 |                     |
| Idle CPU, 60 s                           | 14.3% of a core | 2.9%                        | 2.8%            | 2.9%                |
| Frame, 10.1k segments, zooming (p50/p95) | 7.8 / 10.1 ms   | 4.8 / 5.4 ms (2.3 still)    |                 |                     |
| Frame, 162.5k segments, zooming          | 134 / 142 ms    | 60 / 63 ms (23 still)       |                 |                     |
| Memory idle: private / working set       | 344 / 417 MB    | 351 / 146 MB                | 344 / 186 MB    | 100 / 90 MB         |
| Memory, 10k segments                     | 434 / 479 MB    | 360 / 153 MB                | 353 / 192 MB    | 135 / 115 MB        |
| Memory, 160k segments                    | 395 / 519 MB    | 795 / 294 MB                | 592 / 395 MB    | 498 / 274 MB        |

- Idle, egui on OpenGL needs about a quarter of the Tauri app's memory. On `wgpu` most of egui's 350 MB private is reserved by the graphics driver and never made resident (working set 146-186 MB).
- With 160k segments egui's private memory grows past the Tauri app's (795 MB on Vulkan against 395 MB): the burn view keeps a CPU-side mesh of every segment (`burn_view.rs`) as well as the GPU buffers. The Svelte burn view bakes into a canvas bitmap instead, and its garbage collector gave memory back between the 10k and 160k samples. A bounded or GPU-only cache would be the fix if this mattered; it doesn't affect the main-app question beyond showing that egui leaves memory budgeting to us.
- CPU while streaming isn't comparable: each job finished in 0.1-0.6 s, too short to sample reliably.

#### What was hard in egui

- **Text input**: single- and multi-line fields work (the scenario editor uses `code_editor`). Commit-on-blur needs a buffer per field and a `lost_focus` check, and the settings table must not reload while a field has focus or the poll overwrites what is being typed. No numeric input mode; validation is by hand. IME was not tried.
- **Theming**: out of the box, egui's own look, and its default fonts have no play or pause glyphs (they drew as boxes). Matching the Svelte look took a design kit of our own, below.
- **Layout**: sizes come from the previous frame. A row that is too wide runs past the panel instead of wrapping (the fault panel's error row hid its Answer button; the inspector toolbar ran off the window), so those became one control per row. Floating scroll bars covered the sidebar's right-hand buttons until set to solid. Proportions (the burn view's 55% height) are computed by hand. Worse, an overflowing row widens the space every later row gets, so one bad row spreads; the kit pins the sidebar's width and lays right-aligned groups out right to left so they can't. A combo box's width is only a minimum: it grows to fit its text unless the space it is in is no wider.
- **Accessibility**: AccessKit exposes every control on Windows with its name and role (Orca's computer-use tree read them all, and the end-to-end check below clicked through it). `egui_kittest` fails a test if any input lacks a name, which caught several: each field needed a visible label and `labelled_by`, where Svelte used `aria-label`. There is no grouping like `role="group"`, so the header's `100x` speed and the playback `100x` rate shared a name; the kit's segmented control now names each option after its group ("Simulation speed: 100x", "Playback speed: 100x"), and the tests find every control by a unique name. Linux (AT-SPI) was not checked.
- **Painting**: egui re-tessellates every shape every frame, so the burn view keeps its own tessellated mesh of finished segments, extended as segments arrive and rebuilt on pan or zoom, as the Svelte canvas keeps an offscreen layer. Overlapping translucent strokes darken at joins, where the canvas strokes each style as one path.
- **API churn**: 0.38 renamed much (`App::ui` takes a `Ui`, `Panel::left`, `WidgetType` became `Role`, `ColorImage::size` became `resolution`), so most examples online are out of date.
- **Easy**: the window calls the host directly, with no commands, bindings or IPC adapter (the Svelte side has 300 lines of those); PNG export is a viewport screenshot; UI tests are plain Rust against a real emulator.

#### Design kit (`crates/bf-egui-kit`)

The first build drew everything in egui's default look, which isn't a like-for-like comparison with shadcn. The kit is the look-and-feel layer a real egui app needs, as SolidCraft's `crates/ui-kit` is for SolidCraft, sized to what the simulator uses. It is a crate rather than a module of the simulator so it cannot reach app state (its only dependency is `egui`) and so the main app could take it if it ever moved to egui.

- **Tokens** (`tokens.rs`): shadcn's colours for light and dark, written as the `oklch()` values in `layout.css` (the simulator's and the main app's are the same) and converted to sRGB at start-up, plus Tailwind's spacing unit, radii, type sizes and control heights. `install` applies them once to egui's `Style` and `Visuals` for both themes; egui then follows the system theme (`BF_SIM_THEME` forces one for screenshots).
- **Fonts and icons**: Geist (regular, medium, semibold; SIL OFL), the Svelte apps' font, and Lucide (ISC), the Svelte apps' icons, as a 9 KB subset of Lucide's icon font made by `assets/subset-lucide.py`. egui's own fonts stay as fallbacks for arrows and symbols. Together they add 0.5 MB to the binary.
- **Components**: `Button` (shadcn's default, outline, secondary, ghost and destructive variants, its xs, sm and default sizes, icons, toggles announced as pressed, icon-only buttons named by their tooltip), `badge`, `section` (a titled block with a trailing slot), `toolbar` (a bar whose right-hand group wraps to its own row when it doesn't fit, like `flex-wrap` with `ml-auto`), `segmented`, `TextField`, `text_area` and `select`, each named once through `FieldLabel` (visible label, hidden name like `aria-label`, or an existing label), `alert`, `separator`, `inset` and text styles. Components take plain data and return what the user did.
- **Screens on the kit**: the header, sidebar, fault panel, burn view bars and inspector use only kit controls; raw egui is left for the burn canvas, the graphs' contents, the log rows, the playback slider and layout containers (grids, frames, scroll areas).
- **Tests**: `crates/bf-egui-kit/tests/kit.rs` checks clicks and disabled buttons, that two segmented groups sharing labels have distinct names, that every way of labelling a field names it, that a select is cut to its width, and that every icon is in the installed fonts (the harness fails on a missing glyph). The simulator's 7 UI tests run with the kit installed and now find every control by a unique name.

| UI lines (without tests)   | Before the kit | With the kit |
| -------------------------- | -------------- | ------------ |
| Simulator screens (egui)   | 2.6k           | 2.8k         |
| Kit                        | none           | 1.1k         |
| egui total                 | 2.6k           | 3.9k         |
| Svelte + shadcn + commands | 2.7k           | 2.7k         |

The screens grew a little rather than shrinking: they now ask for icons, variants, badges and real labels, and rustfmt puts each builder call on its own line. The Svelte side's look-and-feel layer is mostly not in that count at all: Tailwind, `shadcn-svelte/tailwind.css` and bits-ui come from npm, and the 0.2k shadcn lines are thin wrappers. For a whole app the kit's 1.1k would grow towards SolidCraft's 92k as dialogs, menus, popovers, toasts and a command palette are added.

Effort: about half a working session in this spike. Writing the tokens, fonts and components was the smaller part; most of it went on layout: rows that overflowed and widened everything after them, a combo box that grows to fit its text, groups that reversed inside right-to-left layouts, and a field width that a grid cell overrode. Each fix now lives in the kit, so the next screen doesn't repeat it.

Screenshots, same job and alarm, 1280×820 at 150% scaling. The Svelte simulator has no dark mode of its own; its dark shot adds the theme's `dark` class over DevTools.

|       | Svelte                                                  | egui with the kit                                   |
| ----- | ------------------------------------------------------- | --------------------------------------------------- |
| Light | ![Svelte simulator, light](egui-spike/svelte-light.png) | ![egui simulator, light](egui-spike/egui-light.png) |
| Dark  | ![Svelte simulator, dark](egui-spike/svelte-dark.png)   | ![egui simulator, dark](egui-spike/egui-dark.png)   |

The finish now reasonably matches: the same colours, type, icons, button variants, badges and spacing, close enough that the two read as the same app. What still differs: no app logo in the header; egui's monospace font (Hack) where the webview uses the system's (Cascadia Mono); the playback slider is the theme's grey where Svelte's is amber, and its handle is egui's; the select's menu is egui's popup, not the native one; scroll bars look different; a clicked button keeps a focus ring until something else is focused; "Line N" in the burn view's status line is a ghost button rather than a link; the status line sits a little lower.

#### SolidCraft's ui-kit as a dependency (side note)

`crates/ui-kit` (`solidcraft-ui-kit`, tangency-labs/solidcraft at `48cd6043`, 2026-12-03) is not a realistic dependency for Beam Forge:

- **egui version**: it builds on egui 0.37 patched through `[patch.crates-io]` with SolidCraft's vendored copy (`vendor/egui`). A dependent would have to apply the same patch to its whole workspace and stay on 0.37; this spike is on stock 0.38.
- **Not on crates.io**: it is a workspace member with `version.workspace`, so it could only come from git, pinned to a commit, along with its sibling crates.
- **Dependencies**: `solidcraft-theme`, `-ui-registry`, `-ui-text`, `-panel-layout`, `-color`, `-icon-svg`, `-viewport-egui`, `-viewport-gpu`, `-window-gpu` and `-space-mouse`, plus `egui-wgpu` and `tiny-skia`: much of SolidCraft's UI stack comes with it.
- **Host data**: before the first frame a host installs its icon set, glyphs, tab table, navigation catalogue, message catalogs (text is looked up by id), built-in themes and fonts. Without them it still draws, but icons are blank and text shows message ids.
- **Licence**: the kit's code and design tokens are MIT OR Apache-2.0, which allows it. `LICENSE-BRAND` covers SolidCraft's name, logo, app icon and its interface icon SVGs, and using that icon artwork in another program needs the maintainers' written permission, so Beam Forge would have to bring its own icons (it already uses Lucide) and must not ship SolidCraft's.

Its patterns are worth borrowing (tokens installed once, components from plain data, names published for tests), and this kit follows them at a much smaller size.

#### Beam Forge's built-in simulator with the egui binary (Windows)

Built Beam Forge in release (`npx tauri build --no-bundle`), copied `beam-forge.exe` to a folder with `bf-simulator-egui.exe` renamed `bf-simulator.exe`, and ran it. Machine tab, port "Built-in simulator", Connect: Beam Forge started the egui binary with `--launched-by-app` and connected. Start job ran the open design at 1x: burns drew by power, the inspector paired each line with its `ok`, and laser and air showed on. Raise (ALARM:1) in the egui window failed the job in Beam Forge with "The machine raised an alarm: ALARM:1 (Hard limit)", and the inspector logged the fault, `State Run → Alarm` and `ALARM:1`. Disconnect closed stdin and the egui simulator exited within a second.

### Linux laser laptop (manual, to do)

On the laptop, from a checkout of this branch:

1. Build as above (Tauri's Linux packages from `docs/desktop-updates.md#linux` are enough for eframe too).
2. `node simulator-egui/bench/measure.mjs size both`, `idle both`, `start egui` and `frame egui`; then `BF_SIM_RENDERER=glow node simulator-egui/bench/measure.mjs start egui` and `frame egui` for OpenGL. For memory, `memory egui` (both backends) works as is; `memory tauri` needs the Instant click done by hand on Linux, so start `target/release/bf-simulator`, click Instant, and read PSS from `/proc/<pid>/smaps_rollup` summed over the app and its `WebKitWebProcess`/`WebKitNetworkProcess` children before and after `target/release/examples/stream_job 127.0.0.1:23232` (620, then 9380 lines). Linux reports PSS (shared pages split fairly) and RSS.
3. Tauri start and frame time by hand, as WebKitGTK has no DevTools protocol:
   - Start: `t=$(date +%s%3N); target/release/bf-simulator & xdotool search --sync --onlyvisible --name "Beam Forge Simulator" >/dev/null; echo $(( $(date +%s%3N) - t ))` five times. This is time to a mapped window, not to first paint; note it as such (and run the same for egui to compare like with like).
   - Frame: `npm run tauri -w simulator -- build --debug --no-bundle` (devtools on, production frontend), run `target/debug/bf-simulator`, click Instant, `target/release/examples/stream_job 127.0.0.1:23232`, open the inspector (right-click, Inspect Element) and paste the `tauriFrameScript` body from `measure.mjs` into its console.
4. Note which backend started: the egui header shows `egui · wgpu (Vulkan)` or `egui · glow (OpenGL)`, and stderr says the same; also whether `wgpu` failed first.
5. Built-in simulator: `npx tauri build --no-bundle`, copy `target/release/bf-simulator-egui` next to `target/release/beam-forge` as `bf-simulator`, then connect, run a job, raise an alarm and disconnect, as on Windows.

| Measure                                     | Tauri + Svelte | egui (wgpu) | egui (glow) |
| ------------------------------------------- | -------------- | ----------- | ----------- |
| Release binary                              | _todo_         | _todo_      | (same)      |
| Start to first frame (or to mapped window)  | _todo_         | _todo_      | _todo_      |
| Idle CPU                                    | _todo_         | _todo_      | _todo_      |
| Frame time, ~10k segments, zooming (p50/95) | _todo_         | _todo_      | _todo_      |
| Memory PSS: idle / 10k / 160k segments      | _todo_         | _todo_      | _todo_      |
| Graphics backend that started               | WebKitGTK      | _todo_      | _todo_      |
| Built-in simulator works with egui binary   | n/a            | _todo_      | _todo_      |
