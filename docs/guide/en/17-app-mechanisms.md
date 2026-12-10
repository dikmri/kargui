<!-- source: ja/17-app-mechanisms.md fnv=821530b493422d12 -->
<!-- covers: Ui::file_dialog Ui::chosen_files Ui::chosen_file Ui::file_dialog_cancelled FileDialog::open FileDialog::save FileDialog::multiple FileDialog::title FileDialog::filter FileDialog::file_name FileDialog::folder FileDialog::is_save FileDialog::allows_multiple App::close_requested Ui::quit Harness::file_dialog_key Harness::file_dialog Harness::choose_files Harness::cancel_file_dialog Harness::request_close Harness::is_closed Ui::set_appearance Appearance::light_theme Appearance::dark_theme Appearance::border_width Appearance::corner_radius sig=fdd666c613227b1c -->
# App mechanisms

## Dialogs to open and save files

Shows the system's file dialog.

```rust
use kargui::FileDialog;
# let mut text = String::new();
# kargui::test::example(|ui| {
if ui.button("Open").clicked() {
    ui.file_dialog("open", FileDialog::open().title("Open a note").filter("Text", &["txt", "md"]));
}
if let Some(path) = ui.chosen_file("open") {
    text = std::fs::read_to_string(path).unwrap_or_default();
}
if ui.button("Save as").clicked() {
    ui.file_dialog("save", FileDialog::save().file_name("note.txt").filter("Text", &["txt"]));
}
if let Some(path) = ui.chosen_file("save") {
    let _ = std::fs::write(path, &text);
}
# });
```

`ui.file_dialog(key, ..)` shows the dialog after the frame is drawn. The chosen file arrives once, in a later frame, from `ui.chosen_file(key)`. When the user cancels, `ui.file_dialog_cancelled(key)` is true once, in the next frame. The app keeps running and drawing while the dialog is open.

- `FileDialog::open()` opens, `FileDialog::save()` saves (and asks before replacing a file with the same name)
- `.filter(name, &[extensions])` sets the kinds of files, `.title(..)` the title, `.file_name(..)` the starting name and `.folder(..)` the starting folder
- `.multiple()` lets the user choose several files; take all of them with `ui.chosen_files(key)`

On Linux, the dialog of xdg-desktop-portal opens (the desktop's own file chooser). On macOS, the system's NSOpenPanel or NSSavePanel opens.

## Asking before closing

When there are unsaved changes, the app can ask before the window closes.

```rust
use kargui::{App, Ui};

#[derive(Default)]
struct Notes {
    unsaved: bool,
    asking: bool,
}

impl App for Notes {
    fn view(&mut self, ui: &mut Ui) {
        let mut discard = false;
        ui.dialog(&mut self.asking, "Discard your changes?", |ui| {
            discard = ui.button("Discard and close").clicked();
        });
        if discard {
            ui.quit();
        }
    }

    fn close_requested(&mut self) -> bool {
        self.asking = self.unsaved;
        !self.unsaved
    }
}
# let mut h = kargui::test::Harness::new(Notes { unsaved: true, asking: false });
# h.request_close();
# assert!(!h.is_closed());
```

When the user clicks the window's close button (or presses Alt+F4), kargui calls the app's `close_requested`. Returning true closes the window; returning false keeps it open. To close after asking, call `ui.quit()`, which ends the app from anywhere.

## Window icon and minimum size

```rust
use kargui::{Image, Options};
# let png = Image::from_rgba(2, 2, vec![255; 16]).unwrap();
let mut options = Options::new("Notes");
options.icon = Some(png);
options.min_size = Some((360.0, 240.0));
# let _ = options;
```

`icon` is the icon in the title bar and the taskbar. Other windows use the main window's icon unless they have their own. `min_size` is the smallest size of the inside of the window, in logical pixels, that the user can make it.

Without an `icon`, kargui shows its own icon (a "k" drawn with lines of light on a dark rounded square). kargui doesn't read it from an image file; it draws it at each size it needs. For the system's plain icon, set `options.default_icon = false`. On Wayland the compositor takes the window's icon from the app's desktop file, so only the tray icon changes.

## Widgets in the title bar

With `options.custom_title_bar = true`, kargui draws the title bar on Windows too, and `ui.title_bar` in the view puts widgets in it, such as a menu, a search field or tabs.

```rust
use kargui::{App, Options, Ui};

struct Notes {
    search: String,
}

impl App for Notes {
    fn view(&mut self, ui: &mut Ui) {
        ui.title_bar(|ui| {
            ui.label("Notes").bold();
            ui.text_input(&mut self.search).hint("Search");
        });
        ui.label("Body");
    }
}

let mut options = Options::new("Notes");
options.custom_title_bar = true;
# let _ = (options, Notes { search: String::new() });
```

- kargui puts the minimize, maximize and close buttons at the bar's right end. On Windows 11, resting the pointer on the maximize button shows the snap layouts.
- The empty part of the bar (including text that cannot be pressed) works like the system's bar: dragging it moves the window, a double click maximizes it, a right click opens the window menu, and the window can be snapped to the screen's edges.
- When `ui.title_bar` adds nothing, the window's title is shown at the bar's left. When it adds widgets, the title is not shown; put it in yourself with `ui.label` if you want it.
- On GNOME (Wayland where the compositor draws no title bars), kargui always draws the bar and puts the `ui.title_bar` widgets in it, whatever `custom_title_bar` says.
- Where the system or compositor draws the bar (X11, Wayland compositors that draw bars, compositors with no bars) and on Windows with `custom_title_bar` false, the `ui.title_bar` widgets make the top row of the window. Call `ui.title_bar` first in the view so this works everywhere.
- On macOS with `custom_title_bar`, kargui draws the bar and keeps the system's window buttons (the red, yellow and green circles) at the left; the title is in the middle. Dragging an empty part of the bar moves the window, and a double click does what the system setting says (zoom by default).

## Tray (notification area icon)

While the main window's view calls `ui.tray`, the app has an icon in the notification area. The icon has a tooltip, a click, and a menu that opens with a right click. The system draws the menu, so it takes items, check items, separators and submenus.

```rust
use kargui::{App, Ui};

#[derive(Default)]
struct Notes {
    muted: bool,
    hide: bool,
}

impl App for Notes {
    fn view(&mut self, ui: &mut Ui) {
        let (mut show, mut quit) = (false, false);
        ui.tray(|t| {
            t.tooltip("Notes");
            show = t.clicked();
            t.menu(|m| {
                show |= m.item("Show window").clicked();
                m.check(&mut self.muted, "Mute");
                m.separator();
                quit = m.item("Quit").clicked();
            });
        });
        if std::mem::take(&mut self.hide) {
            ui.hide_window();
        }
        if show {
            ui.show_window();
        }
        if quit {
            ui.quit();
        }
        ui.label("Body");
    }

    // the close button hides the window to the tray instead of ending the app
    fn close_requested(&mut self) -> bool {
        self.hide = true;
        false
    }
}
# let _ = Notes::default();
```

- `ui` is in use inside `ui.tray`, so note what was clicked or chosen, and show the window or end the app after it.
- `t.clicked()` and `m.item(..).clicked()` are true only in the frame of the click or choice. `m.check` flips its value when chosen.
- Give the icon's picture with `t.icon(&image)`. Without one, the tray uses the window's icon (`Options::icon`), or a plain kargui icon. Keep the image in the app's state: the same image is not sent to the system again.
- When the view stops calling `ui.tray`, the icon goes away. Only the main window's view makes the tray (`App::window` views are ignored).
- `ui.hide_window()` takes the window off the screen and the taskbar, and `ui.show_window()` brings a hidden or minimized window back to the front. Call them when something happens (a click on the tray, a close), not every frame: calling `ui.show_window()` every frame would undo the user's minimizing.
- On Windows the icon is in the notification area of the taskbar. On Linux it uses the StatusNotifierItem protocol, which KDE, the bars of tiling compositors (Waybar, Quickshell and others) and GNOME with the AppIndicator extension show. Plain GNOME shows nothing. On macOS it is an item in the menu bar (NSStatusItem); with a menu, clicking it opens the menu.
- Wayland has no request to bring back a minimized window. There, `ui.show_window()` brings back only a window hidden with `ui.hide_window()`.

## Notifications

`ui.notify` shows a notification: on Windows a toast (it also stays in the notification center), on Linux through the desktop's notification service (org.freedesktop.Notifications), on macOS through the system's notification center (UNUserNotificationCenter). A notification has a title, a body and up to three buttons. Read what the user clicked with `ui.notification_clicked` and the same key.

```rust
use kargui::{App, Notification, NotificationAction, Ui};

#[derive(Default)]
struct Timer {
    snoozed: u32,
}

impl App for Timer {
    fn view(&mut self, ui: &mut Ui) {
        if ui.button("Remind me").clicked() {
            ui.notify("time", Notification::new("Time is up").body("The meeting starts").button("snooze", "In 5 minutes"));
        }
        match ui.notification_clicked("time") {
            Some(NotificationAction::Button(id)) if id == "snooze" => self.snoozed += 1,
            Some(_) => ui.show_window(),
            None => {}
        }
    }
}
# let _ = Timer::default();
```

- `ui.notify` shows the notification once, when called. Call it when something happens, such as a click. Showing again with the same key replaces the notification shown before.
- `ui.notification_clicked` returns the answer once when the user clicked the notification itself (`NotificationAction::Body`) or a button (`NotificationAction::Button(id)`). Closing it without a click returns nothing.
- `Notification::silent()` shows it without the sound.
- On Windows, the first notification registers the app's name (`Options::title`) for the user in the registry (`HKEY_CURRENT_USER\Software\Classes\AppUserModelId\<program file name>`); the toast shows this name. Clicks reach the app while it runs; clicking an old notification in the notification center after the app ended does nothing.
- On Linux, notifications show on desktops with org.freedesktop.Notifications, such as GNOME, KDE, mako and dunst. Whether buttons show depends on the notification service.
- On macOS, notifications need an `.app` bundle (an `Info.plist` with `CFBundleIdentifier`), and the first notification asks the user for permission. Run as a plain program (such as with `cargo run`), nothing is shown and the log says `notify.unavailable`.

## Widget appearance

Use `ui.set_appearance` to change the colors, border width and corner radius of standard widgets in that window. Call it at the start of the view, before adding widgets. This does not change their layout, size, clickable areas, or how they work with a keyboard or screen reader.

```rust
use kargui::{Appearance, Theme, rgb};

let appearance = Appearance::default()
    .light_theme(Theme { accent: rgb(0x613b9c), ..Theme::light() })
    .dark_theme(Theme { accent: rgb(0xc8a9f9), ..Theme::dark() })
    .border_width(2.0)
    .corner_radius(10.0);

# kargui::test::example(|ui| {
ui.set_appearance(&appearance);
ui.card(|ui| {
    ui.button("Save").primary();
});
# });
```

- Outside high contrast, the window uses the palette that matches its light or dark mode. If you do not set that palette, it uses kargui's palette. If you do not set a border width or corner radius, each widget keeps its default.
- Width and radius are in logical pixels. `border_width(0.0)` removes ordinary borders, not focus indicators. `corner_radius(0.0)` gives square corners. Negative values become zero; infinity and NaN leave the setting unspecified.
- While high contrast is on, whether from the system setting or `Options::high_contrast`, the high contrast palette, borders and corners take precedence.
- The appearance stays set across frames. To restore all defaults, call `ui.set_appearance(&Appearance::default())`. Other windows do not inherit it; set it in each window where you want it.
- This does not affect system-drawn title bars and dialogs or what you draw yourself with `Canvas` or `Surface`. To use the window's palette in your own drawing, read the colors from `ui.theme()`.

From the repository root, run `cargo run -p kargui --example appearance_preview` to compare the default, rounded, square, Iced-inspired, and Slint Fluent-inspired styles without losing the text you entered. The latter two are made with kargui widgets; they do not require Iced or Slint. Pass `-- --style slint --dark` to start in the dark Slint-inspired style, for example.

## High contrast

When the system uses high contrast, kargui draws the widgets with a high contrast palette. The setting is Settings > Accessibility > Contrast themes on Windows, the desktop portal's contrast setting on Linux (such as GNOME's High Contrast), and Increase contrast on macOS (System Settings > Accessibility > Display). On Windows kargui uses the colors of the system's theme as they are (such as cyan highlights on black, or purple highlights on white). On Linux and macOS it uses kargui's palette for light or dark mode (`Theme::high_contrast_dark`, `Theme::high_contrast_light`).

```rust
use kargui::Options;

let mut options = Options::new("Notes");
// Always draw in high contrast (None follows the system; Some(false) never uses it)
options.high_contrast = Some(true);
# let _ = options;
```

- `Options::high_contrast` is `None` by default and follows the system. `Some(true)` always uses high contrast, and `Some(false)` never does.
- On Windows, switching the contrast theme while the app runs redraws the open windows at once. On Linux, kargui reads the setting when the app starts.
- In high contrast, kargui draws no shadows and no translucent fills, and shows edges with lines. Selected rows get a line in the highlight color, selected text is drawn again in the color for text on the highlight, and disabled widgets and hints are drawn in the gray text color (green in the dark palette).
- When you draw your own pictures on a `canvas`, check `ui.high_contrast()` and use only the colors of `ui.theme()`. Don't use colors of your own or light shades.

```rust
# kargui::test::example(|ui| {
let line = if ui.high_contrast() { ui.theme().text } else { ui.theme().border };
# let _ = line;
# });
```

## Language

The words kargui shows itself are in English or Japanese, following the system's display language: the title bar's buttons, the docking menu, the buttons of number fields, the date, time and color pickers, and the names screen readers hear for them. The system's language is the display language on Windows, and the environment (LANGUAGE, LC_ALL, LC_MESSAGES, LANG) on Linux. Any other language falls back to English.

```rust
use kargui::{Locale, Options};

let mut options = Options::new("Notes");
// Always Japanese (None follows the system)
options.locale = Some(Locale::Japanese);
# let _ = options;
```

Check `ui.locale()` to show your own words in the same language.

```rust
# kargui::test::example(|ui| {
let save = match ui.locale() {
    kargui::Locale::Japanese => "保存",
    _ => "Save",
};
ui.button(save);
# });
```

- An app can still choose the words of the date, time and color pickers with `ui.set_date_text` and `ui.set_color_text`.
- `Locale` needs a `_` arm in a `match`, so that more languages can come later.
- The language is chosen when the app starts. Changing the system's language while the app runs takes effect at the next start.

## Tests

In the test harness, read the requested dialog with `h.file_dialog_key()` and `h.file_dialog()`, and answer it with `h.choose_files(&[..])` or `h.cancel_file_dialog()`. `h.request_close()` acts as if the close button was clicked, and `h.is_closed()` tells whether the app closed. Read the tray with `h.tray_shown()`, `h.tray_tooltip()` and `h.tray_menu()` (one line per item), click it with `h.tray_click()`, and choose an item with `h.tray_choose("Quit")`. `h.window_shown()` tells whether the window is hidden. Read the notifications with `h.notifications()` (one line each), and click one with `h.click_notification("time", Some("snooze"))` for a button or `None` for its body. `h.set_high_contrast(true)` acts as if the system turned high contrast on. The harness starts in English, so that tests do not depend on the computer's language; `h.set_locale(Locale::Japanese)` changes it.
