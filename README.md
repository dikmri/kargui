# kargui

A light native GUI framework for Rust (Windows 10/11, Linux and macOS; version 0.7). The name comes from
the Japanese word *karui* (light), Rust and GUI. [日本語の README](README.ja.md) (the original; this is
a translation).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/dikmri/kargui/main/docs/readme/gallery-dark.png">
    <img src="https://raw.githubusercontent.com/dikmri/kargui/main/docs/readme/gallery-light.png" alt="The widget gallery written with kargui, on its docking page: a list of widget pages on the left, and Files, Editor, Notes and Output panels in tabbed groups on the right" width="720">
  </picture>
</p>

<p align="center"><sub>The widget gallery (<code>examples/gallery</code>) on Windows 11: its title bar, the docking panels
and every widget are drawn by kargui. It follows the system's light or dark mode.</sub></p>

| Expenses (`examples/expenses`) | Card board (`examples/board`) | Settings (`examples/settings`) |
|:---:|:---:|:---:|
| <img src="https://raw.githubusercontent.com/dikmri/kargui/main/docs/readme/expenses.png" alt="An expenses app: a form with date, category, amount and note, a total, and a sortable table of expenses" width="260"> | <img src="https://raw.githubusercontent.com/dikmri/kargui/main/docs/readme/board.png" alt="A card board with three columns (to do, doing, done) of cards that can be moved" width="260"> | <img src="https://raw.githubusercontent.com/dikmri/kargui/main/docs/readme/settings.png" alt="A settings window in dark mode: text inputs, segmented choices, sliders, a color picker and a switch" width="260"> |

kargui grew out of an experiment that built the same app (a task book) with Tauri, egui and GPUI and
measured them ([report, in Japanese](https://dikmri.github.io/ai-coding-notes/reports/rust-gui/)). Each
of the three does something well: egui is easy to write, GPUI uses little memory, and Tauri draws
smoothly even on a PC without a GPU. kargui aims to bring those together, and it is measured with the
same tools and conditions as it grows. How it was built is written up in
[a second report (in Japanese)](https://dikmri.github.io/ai-coding-notes/reports/kargui/). kargui
learned a lot from the three frameworks and from their authors and contributors.

## Features

- **Immediate-mode code.** Keep your state in your own struct and describe the whole screen in
  `view` every time (as easy to write as egui).
- **Redraws only what changed.** kargui compares with the previous screen and, on the default CPU
  renderer, redraws only the changed parts. It uses no CPU while idle and is fast without a GPU.
- **Input methods (IME).** The Enter that commits a composition does not submit, the value does not
  change while composing, each clause is underlined, the candidate window appears right below the
  text, and moving focus never loses the composed text.
- **Screen readers and the keyboard.** Every widget is given to UI Automation through AccessKit;
  widgets without a name are reported in the log; Tab reaches everything.
- **Documentation that stays current.** Every public item has a doc comment and a runnable example,
  the guide's code runs as tests, and the checks fail when the API changes without the guide being
  updated.

## Widgets

Heading, label (wrapping, size, right alignment), button, check box, switch, dark mode switch,
segmented choice, text input, slider, list (builds only the visible rows, row selection, rows keyed by
your ids) and scroll container. Layout: row, column, stack, and sharing the remaining space (two-pass
layout). Pictures: [docs/widgets.md](docs/widgets.md).

```rust,no_run
use kargui::{App, Options, Ui};

struct Counter {
    count: u32,
}

impl App for Counter {
    fn view(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            ui.label(format!("Count: {}", self.count));
            if ui.button("Add 1").clicked() {
                self.count += 1;
            }
        });
    }
}

fn main() {
    kargui::run(Options::new("Counter"), Counter { count: 0 }).unwrap();
}
```

## Measured (task book, same tools and PC as the earlier comparison)

| Axis | kargui (CPU renderer) | Best of Tauri, egui, GPUI | Target |
|---|---|---|---|
| Startup (empty list) | 42 ms | 344 ms (egui, glow) | 330 ms |
| Memory (10,000 items, idle) | 5.4 MB | 17.9 MB (GPUI) | 12.5 MB |
| CPU per frame while scrolling (measuring tool) | 0.36 ms | 1.97 ms (egui) | 1.2 ms |
| Idle CPU | 0 | 0 (egui) | 0.16% |
| Executable size | 1.0 MB | 6.7 MB (egui) | 4.5 MB |
| Task book UI code | 198 lines | 316 lines (egui) | 220 lines |

The measuring tool counts CPU time in 15.6 ms ticks, so per-frame values of about 1 ms vary between
runs; kargui's own timer reports about 0.58 ms of work per scrolling frame.

## Use it in your app

```powershell
cargo add kargui
```

To write a first app, see [chapter 1 of the guide](docs/guide/en/01-first-app.md). Building on Linux
needs `libfontconfig1-dev` and `pkg-config` (see "Linux and macOS" below).

## Run the examples

```powershell
cargo run --release -p taskbook-kargui -- --items 10000   # the task book (same app as the comparison)
cargo run --release -p settings-kargui                    # a settings screen
cargo run --release -p reader-kargui                      # a long-text reader
cargo run --release -p table-kargui                       # a 10,000-row table
cargo run --release -p notepad-kargui                     # a text editor (menus, file dialogs, asking before closing)
cargo run --release -p expenses-kargui                    # a household budget (form, table, tabs, chart)
cargo run --release -p files-kargui                       # a file browser (tree, split panes, another window)
cargo run --release -p board-kargui                       # a card board (drag and drop, with a "Move" menu too)
cargo run --release -p gallery-kargui                     # every widget, one page each (`-- --renderer gpu` for Direct3D 11)
```

Each app writes one line per event to `logs/<app>.log` (time, event, arguments, result).

```text
2026-11-21T12:17:48.204Z t_ms=1795263468204 app=kargui-table event=ready args="app=table items=10000" result="since_main_ms=34"
```

## Documentation

- Guide: [English](docs/guide/en/README.md) (translation), [日本語](docs/guide/ja/README.md) (original)
- API: `cargo doc -p kargui --open`
- For AI: [docs/llms.txt](docs/llms.txt)
- Working on kargui: [AGENTS.md](AGENTS.md)

## Checks

```powershell
cargo test --workspace --exclude kargui-spike   # unit tests and the examples in the docs, guide and README
cargo run -p xtask -- check                      # doc and example coverage, widget pictures, the AI index, guide freshness
```

The input method checks type into the foreground window, so they run only while the author is away
(`tools/away-run.ps1`).

### Platform quality checks

The shared harness checks Tab traversal, the distinction between IME preedit and committed text,
and accessibility focus when a dialog closes at scale factors 1.25, 1.5, and 2. It does not drive
native IMEs or screen readers.

| Environment | Check and scope |
|---|---|
| Windows | Run `cargo build --locked -p taskbook-kargui`, then run `tools/ci/windows-uia.ps1` in Windows PowerShell. It checks the exposed edit and button, and whether a UIA action updates the app and accessibility tree. It does not send keystrokes or check NVDA speech. |
| Linux / WSLg | Build Taskbook on Linux with a working Wayland or X11 display and run `bash tools/ci/linux-window.sh wayland target/debug/taskbook-kargui logs/wayland.log`. Use `x11` for X11. The script verifies the backend, presentation, and scrolling. CI runs under Weston at 2× and Xvfb at 1.5×. |
| macOS | Run `bash tools/ci/check-macos-window.sh <extracted-artifact-directory>` on the `macos-window` artifacts from [CI](.github/workflows/ci.yml). It verifies AX operations and the secondary window lifecycle, and reports observed native IME and backing scales. A virtual runner is not a Retina hardware check. |

On physical systems at 125%, 150% and 200% where available, tab into the field and compose Japanese
text. Check that the first Enter commits only the composition and the next submits once, and that
the candidate window does not cover the composition. With NVDA, Orca or VoiceOver, check widget
names and roles, focus traversal within the dialog, and focus restoration on close.

### Frame regression benchmark

From the repository root, run `cargo frame-bench`. It scrolls a 10,000-row list back and forth
in 32 px steps, inserts and deletes one character in 26 lines of code, and updates a 16×16 px
region of a 640×320 external surface. No native window, external tools, or separate checkout is
needed. The viewport is 800×480 at scale 1; each workload uses 32 warm-up frames and 128 measured frames.

The report is `target/kargui-frame-bench.json`. Set `KARGUI_BENCH_OUTPUT` to keep before and after
reports separate (relative paths are resolved from the repository root). Set `KARGUI_BENCH_SAMPLES`
to a value from 1 to 4096 for a smoke run. For comparisons, use the same machine, Rust toolchain,
fonts and sample count, and match the OS and text backend recorded in the report.

- Times are in nanoseconds. `runtime_frame_ns` covers input, view building, layout, and draw list
  generation. `cpu_draw_ns` covers damage planning and CPU rasterization. `total_ns` adds both
  intervals for each frame before calculating percentiles.
- `allocation_calls` and `requested_bytes` count the same two intervals in a separate pass.
  Reallocations count the entire requested size. This is not resident memory.
- `repainted_pixels` adds the areas of rasterized rectangles, counting overlaps once per repaint
  and excluding pixel copies during scrolling. `p50` and `p95` are the nearest-rank percentiles
  (`ceil(sample count × percentile)`, counting from one).

The command uses a dedicated optimized profile. It does not measure OS presentation, waiting, GPU
rendering, or external pixel production. It does not measure app startup or end-to-end latency and
is not directly comparable to the real-window numbers above.

To compare a recreation of the original search screen (`before`) with the redesign (`after`):

```sh
cargo run --locked --profile frame-bench -p kargui --example design_compare -- --design before
cargo run --locked --profile frame-bench -p kargui --example design_compare -- --design after
cargo design-bench
```

Both layouts use a 560×360 client area and a 24-logical-pixel row height, with up to the first 200
of the 500 `Group 42` matches in the same 50,000 records. The headers and controls take up different
amounts of space, so the number of rows visible at once can differ.
`cargo design-bench` drives the same scroll sequence and records results in `target/kargui-design-bench.json`.
On Windows, build the example in the same profile and run `tools/design-compare.ps1` in Windows
PowerShell for screenshots, time to first presentation, and idle private bytes. Startup timing
runs from app entry to the first presentation callback,
not to display scan-out.

## Status and next steps

0.1 was the first release. 0.2 added the widgets and mechanisms most everyday desktop apps need,
0.3 brought apps to Linux, 0.4 added docking panels, the title bar, a tray icon,
notifications, high contrast and a default app icon, 0.5 brought apps to macOS, showed kargui's
own words in English or Japanese, and made long text fast, and 0.6 adds what two real apps (a code
editor and a web browser) found missing: a field for source code, tabs with close buttons, surfaces
for pixels drawn outside kargui (video, web pages), full screen and shortcuts with punctuation keys.
Version 0.7 adds per-window appearance settings and list styling, and improves scrolling and table
rendering (changes and how to upgrade: [CHANGELOG.md](CHANGELOG.md)). As a check,
three ordinary apps were written with kargui alone: a text editor, a household budget and a file
browser (`examples/notepad`, `examples/expenses`, `examples/files`); what they showed was fixed in
kargui. `examples/gallery` shows every widget on its own page. Each addition is measured with the
same tools to keep kargui light.

Not there yet:

- **Widgets:** editing rich text (showing it, `ui.rich_text`, is there).
- **App mechanisms:** support for translating an app's own words (the words kargui shows itself
  are in English or Japanese, following the system).
- **Platforms:** macOS has only been checked on GitHub's Mac runners (Apple Silicon, scale 1), not
  by hand, and not on Retina (2x) screens. The Direct3D 11 renderer
  (not the default) occasionally stalls for a long frame. Screen reading has been checked with
  Narrator and Orca but not with NVDA. Apps cannot start a reconversion themselves.

### Linux and macOS

Everything that depends on the operating system is kept in a few files: on Windows `platform.rs`,
`gdi.rs`, `gpu.rs`, `text/dwrite.rs` and `wic.rs` (reading image files); on Linux `wayland.rs`,
`x11.rs`, `linux.rs` (what both share), `portal.rs` (xdg-desktop-portal), and `ime_dbus.rs`,
`fcitx.rs` and `ibus.rs` (the input method on X11); on macOS `macos.rs`, `mac_keys.rs` and
`mac_notify.rs` (notifications). The rest (widgets, layout, drawing, the test
harness) is the same everywhere, with text laid out and drawn by parley and swash outside Windows.
On Linux, building needs the fontconfig development files (`libfontconfig1-dev` and `pkg-config` on
Debian and Ubuntu); fontique, inside parley, uses fontconfig to find the system fonts.
Every push runs the tests on Windows, Linux and macOS (GitHub Actions).

On Linux, apps open a Wayland window, or an X11 window when there is no Wayland compositor (or with
`KARGUI_BACKEND=x11`). Both have the CPU picture through shared memory, fractional scaling
(Wayland) or `Xft.dpi` (X11), the mouse (double and triple clicks, wheel, right click, pointer
shapes), the keyboard (the system key map through libxkbcommon, loaded at run time, and key
repeat), the system clipboard (text), the local date and time, the input method (text-input-v3 on
Wayland, fcitx5 or IBus through D-Bus on X11: the composition with its clause being converted, and
the candidate window under the caret; checked with fcitx5 and Mozc, and with IBus and Mozc), screen
readers (AT-SPI through accesskit_unix, with the same tree as on Windows; checked with Orca), file
dialogs and the system dark mode (xdg-desktop-portal), more than one window (`ui.window`), files
dragged in from other apps, and a title bar drawn by kargui where the compositor draws none
(GNOME). They are checked on Hyprland, GNOME, XWayland, and on X11 servers without Wayland (Xvfb
and Xorg, with openbox).

On macOS (Apple Silicon), apps open an AppKit window with the CPU picture shown through Core
Animation, the mouse and trackpad, the keyboard, the input method (NSTextInputClient: the
composition and the candidate window, checked with the Japanese input of macOS), the clipboard, file
dialogs (NSOpenPanel and NSSavePanel), screen readers (accesskit_macos), more than one window, files
dragged in from other apps, the system language, dark mode and contrast settings, the app menu
(Hide, Quit), a menu bar item for the tray (NSStatusItem), notifications (UNUserNotificationCenter;
the app must be an `.app` bundle), and a title bar drawn by kargui that keeps the system's window
buttons (`Options::custom_title_bar`). It is checked on GitHub's Mac runners, which drive the
examples with real mouse and keyboard events.

The API may change during 0.x; changes are listed in [CHANGELOG.md](CHANGELOG.md).

## License

MIT ([LICENSE](LICENSE)).
