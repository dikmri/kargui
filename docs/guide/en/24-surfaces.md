<!-- source: ja/24-surfaces.md fnv=57a5f3c37a21f72a -->
<!-- covers: Ui::surface Surface Surface::new Surface::size Surface::set Surface::update SurfaceView::events SurfaceView::size SurfaceView::pixel_size SurfaceView::scale SurfaceView::has_focus SurfaceView::cursor SurfaceView::ime SurfaceView::height SurfaceEvent PointerButton Cursor Harness::move_to Harness::click_button Ui::set_fullscreen Ui::is_fullscreen Ui::clipboard_text Ui::set_clipboard_text sig=b8f8f0fe5d3d274e -->
# Surfaces, full screen and the clipboard

## Pixels drawn outside kargui

To show pixels made outside kargui — a video, a web page, an emulator's screen — use
`ui.surface(&surface)`. A `Surface` holds the pixels; clones share them. It can be written from
any thread: give a clone to the thread that makes the pictures, and wake the window with
`Waker::wake` after writing.

```rust
use kargui::{App, IRect, Surface, Ui};

struct Player {
    screen: Surface,
}

impl App for Player {
    fn view(&mut self, ui: &mut Ui) {
        let view = ui.surface(&self.screen).label("Video");
        if let Some((w, h)) = view.pixel_size() {
            // make the next picture at w × h pixels (here: just gray)
            self.screen.update(w, h, &[IRect::new(0, 0, w as i32, h as i32)], |px| px.fill(0xff30_3030));
        }
    }
}
# let mut h = kargui::test::Harness::new(Player { screen: Surface::new() });
# h.frame();
# assert!(h.app().screen.size().0 > 0);
```

- Pixels are `u32` values `0xAARRGGBB` with the color multiplied by the alpha, rows from the top.
  That is the order of Wayland's and X11's `ARGB8888` and of Windows' 32-bit bitmaps.
- A surface is drawn one to one with the window's pixels, from its top left corner.
  `pixel_size()` is the size to draw at (screen pixels), `size()` the size in logical pixels and
  `scale()` the scale. They are `None` until the surface is first drawn. When the place changes
  (the window opens or is resized), kargui runs one more frame, so the next view has the new size
  even without input.
- `update(width, height, &[changed rectangles], |pixels| …)` redraws only the rectangles you
  changed: a blinking caret redraws only around the caret. When the size changes, the pixels are
  cleared to transparent and everything is redrawn. `set(width, height, &pixels)` replaces the
  whole picture.
- A surface takes the rest of the space. Set its size with `.width(..)` and `.height(..)`.

## Input over a surface

The input over a surface comes as the system gave it, in `events()`. Positions are in logical
pixels from the surface's top left corner.

```rust
use kargui::{PointerButton, SurfaceEvent};
# let screen = kargui::Surface::new();
# kargui::test::example(|ui| {
let view = ui.surface(&screen).label("Game");
for e in view.events() {
    match e {
        SurfaceEvent::PointerDown { x, y, button: PointerButton::Middle, .. } => println!("middle press at {x},{y}"),
        SurfaceEvent::Wheel { dy, notches, .. } => println!("wheel {dy} ({notches:?} notches)"),
        SurfaceEvent::KeyDown { code, text, .. } => println!("key {code} typed {text:?}"),
        SurfaceEvent::KeyUp { code, .. } => println!("released {code}"),
        _ => {}
    }
}
# });
```

- The pointer: moves while over the surface (`PointerMove`), leaving it (`PointerLeave`), and
  every button pressed and released (`PointerDown`, `PointerUp`: left, middle, right, back and
  forward). Until a button pressed on the surface is released, the input keeps coming even outside
  it.
- The wheel: `dx` and `dy` in logical pixels, positive down and to the right. A wheel with steps
  also gives `notches`. Shift does not turn it sideways (that is for what is in the surface to decide).
- Keys: while the surface has the focus, both the press (`KeyDown`) and the release (`KeyUp`).
  `code` is the physical key's number (evdev on Linux, the scan code on Windows, the virtual key
  code on macOS) and `text` what it types. The same keys also reach `Ui::shortcut`: leave out the
  shortcuts your app uses instead of passing them on.
- Clicking the surface gives it the focus (`FocusIn`); the focus moving elsewhere, or the window
  going to the background, gives `FocusOut`. A surface takes Tab itself; as in a code editor, Tab
  right after Escape moves the focus on.
- While a pop-up such as a menu is over the surface, a click outside it only closes the pop-up and
  does not reach the surface. While a dialog is open, the surface gets no input.

Choose the pointer's shape with `.cursor(Cursor::Pointer)` and the like. The names are CSS's
(`Text`, `Grab`, `NotAllowed`, `Hidden`…).

When the surface has a text field of its own, pass `.ime(Some(caret rectangle))`: while the surface
has the focus the input method is on, and its window appears next to the caret. The text being
composed comes as `ImePreedit` and the finished text as `ImeCommit`; draw them in the surface. Pass
`None` outside text fields.

```rust
use kargui::Rect;
# let screen = kargui::Surface::new();
# let editing = true;
# kargui::test::example(|ui| {
let caret = editing.then(|| Rect::new(40.0, 12.0, 1.0, 18.0));
ui.surface(&screen).cursor(kargui::Cursor::Text).ime(caret);
# });
```

In tests, `h.move_to(x, y)` moves the pointer and `h.click_button(name, PointerButton::Middle)`
presses buttons other than the left one. `h.click`, `h.press`, `h.type_text` and `h.scroll` also
reach surfaces in the form the system would give them.

```rust
use kargui::{App, PointerButton, Surface, SurfaceEvent, Ui};
use kargui::test::Harness;

struct Page {
    screen: Surface,
    middle: usize,
}

impl App for Page {
    fn view(&mut self, ui: &mut Ui) {
        for e in ui.surface(&self.screen).label("Page").events() {
            if let SurfaceEvent::PointerDown { button: PointerButton::Middle, .. } = e {
                self.middle += 1;
            }
        }
    }
}

let mut h = Harness::new(Page { screen: Surface::new(), middle: 0 });
h.click_button("Page", PointerButton::Middle);
assert_eq!(h.app().middle, 1);
```

## Full screen

`ui.set_fullscreen(true)` makes the window fill the screen (without its frame) and `false` brings
it back. Ask `ui.is_fullscreen()` for the current state; it also follows the user entering or
leaving full screen through the system.

```rust
# kargui::test::example(|ui| {
if ui.button("Full screen").clicked() {
    let on = !ui.is_fullscreen();
    ui.set_fullscreen(on);
}
# });
```

## The clipboard

Text fields copy and paste by themselves. For content kargui does not see, such as a surface's,
copy with `ui.set_clipboard_text(text)` and read with `ui.clipboard_text()`.

```rust
# kargui::test::example(|ui| {
if ui.button("Copy link").clicked() {
    ui.set_clipboard_text("https://example.com/");
}
let pasted = ui.clipboard_text();
# let _ = pasted;
# });
```
