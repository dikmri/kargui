//! 外の絵を描く面（Ui::surface）。動画・ウェブページ・エミュレーターの画面のように、kargui の外で描いた画素を
//! 窓に出し、その上の入力（ポインター・ホイール・キー・日本語入力）を加工せずにアプリへ渡す。
//!
//! 画素は別のスレッドから書ける。書いた所は CELL 画素の升ごとに番号（version）を上げて覚え、変わった所だけ描く
//! 仕組み（damage.rs）は、窓のタイルに重なる升の番号を要約に入れる。だから書いていない所は描き直さない。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::geom::IRect;
use crate::input::{Key, Mods};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// 書いた所を覚える升の一辺（面の画素）
pub(crate) const CELL: u32 = 16;

pub(crate) struct SurfaceState {
    pub width: u32,
    pub height: u32,
    /// 乗算済みの 0xAARRGGBB（kargui の CPU の絵と同じ並び）。左上から行ごと
    pub pixels: Vec<u32>,
    /// 升ごとに、最後に書いた時の番号
    cells: Vec<u64>,
    cols: u32,
    version: u64,
    /// GPU の道で使う、ある番号の時の画素の写し
    snapshot: Option<(u64, crate::image::Image)>,
}

impl SurfaceState {
    fn resize(&mut self, width: u32, height: u32) {
        self.version += 1;
        self.width = width;
        self.height = height;
        self.pixels = vec![0; width as usize * height as usize];
        self.cols = width.div_ceil(CELL);
        let rows = height.div_ceil(CELL);
        self.cells = vec![self.version; self.cols as usize * rows as usize];
    }

    fn mark(&mut self, r: IRect) {
        let Some(r) = r.intersect(&IRect::new(0, 0, self.width as i32, self.height as i32)) else { return };
        self.version += 1;
        let c = CELL as i32;
        for cy in r.y / c..=(r.bottom() - 1) / c {
            for cx in r.x / c..=(r.right() - 1) / c {
                self.cells[(cy as u32 * self.cols + cx as u32) as usize] = self.version;
            }
        }
    }

    /// 面の画素の範囲 r に重なる升の、いちばん新しい番号（変わった所を見つける要約に入れる）
    pub fn version_in(&self, r: IRect) -> u64 {
        let Some(r) = r.intersect(&IRect::new(0, 0, self.width as i32, self.height as i32)) else { return 0 };
        let c = CELL as i32;
        let mut v = 0;
        for cy in r.y / c..=(r.bottom() - 1) / c {
            let row = (cy as u32 * self.cols) as usize;
            for cx in r.x / c..=(r.right() - 1) / c {
                v = v.max(self.cells[row + cx as usize]);
            }
        }
        v
    }

    /// GPU の道のための画像。左上から w × h（面より大きければ面の大きさ）を切り出す。番号と大きさが同じなら作り直さない
    pub fn snapshot(&mut self, w: u32, h: u32) -> Option<crate::image::Image> {
        let (w, h) = (w.min(self.width), h.min(self.height));
        if w == 0 || h == 0 {
            return None;
        }
        if let Some((v, img)) = &self.snapshot
            && *v == self.version
            && (img.width(), img.height()) == (w, h)
        {
            return Some(img.clone());
        }
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        for row in self.pixels.chunks_exact(self.width as usize).take(h as usize) {
            for &p in &row[..w as usize] {
                rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]);
            }
        }
        let img = crate::image::Image::premultiplied(w, h, rgba);
        self.snapshot = Some((self.version, img.clone()));
        Some(img)
    }
}

pub(crate) struct SurfaceInner {
    pub id: u64,
    state: Mutex<SurfaceState>,
}

/// Pixels drawn outside kargui — by a video decoder, a web engine, an emulator or a camera — shown
/// in a window with [`Ui::surface`](crate::Ui::surface). Cloning is cheap: clones share the pixels.
///
/// Write the pixels from any thread with [`Surface::update`] (or [`Surface::set`]), then call
/// [`Waker::wake`](crate::Waker::wake) so the window draws them. kargui redraws only the parts you
/// say you changed.
///
/// Pixels are `u32` values `0xAARRGGBB` with the color already multiplied by the alpha (the
/// order of Wayland's and X11's `ARGB8888` and of Windows' 32-bit bitmaps), rows from the top.
///
/// ```
/// use kargui::{IRect, Surface};
///
/// let screen = Surface::new();
/// // a 4 × 2 picture, all opaque red
/// screen.set(4, 2, &[0xffff0000; 8]);
/// // later: paint the top-left pixel blue and say which part changed
/// screen.update(4, 2, &[IRect::new(0, 0, 1, 1)], |pixels| pixels[0] = 0xff0000ff);
/// assert_eq!(screen.size(), (4, 2));
/// ```
#[derive(Clone)]
pub struct Surface(pub(crate) Arc<SurfaceInner>);

impl Default for Surface {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for Surface {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Surface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (w, h) = self.size();
        write!(f, "Surface({} {w}x{h})", self.0.id)
    }
}

impl Surface {
    /// An empty surface (0 × 0 pixels: nothing is drawn until you write pixels).
    ///
    /// ```
    /// let screen = kargui::Surface::new();
    /// assert_eq!(screen.size(), (0, 0));
    /// ```
    pub fn new() -> Surface {
        let state = SurfaceState { width: 0, height: 0, pixels: Vec::new(), cells: Vec::new(), cols: 0, version: 0, snapshot: None };
        Surface(Arc::new(SurfaceInner { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), state: Mutex::new(state) }))
    }

    /// The size of the pixels in pixels.
    ///
    /// ```
    /// let screen = kargui::Surface::new();
    /// screen.set(3, 2, &[0xff000000; 6]);
    /// assert_eq!(screen.size(), (3, 2));
    /// ```
    pub fn size(&self) -> (u32, u32) {
        let s = self.lock();
        (s.width, s.height)
    }

    /// Replaces the whole picture with `pixels` (`width × height` values, see [`Surface`] for the
    /// format). Does nothing if `pixels` has another length.
    ///
    /// ```
    /// let screen = kargui::Surface::new();
    /// screen.set(2, 1, &[0xffffffff, 0xff000000]);
    /// assert_eq!(screen.size(), (2, 1));
    /// ```
    pub fn set(&self, width: u32, height: u32, pixels: &[u32]) {
        if pixels.len() != width as usize * height as usize {
            return;
        }
        let all = IRect::new(0, 0, width as i32, height as i32);
        self.update(width, height, &[all], |px| px.copy_from_slice(pixels));
    }

    /// Lets `f` change the pixels in place, and redraws the rectangles in `changed` (in pixels,
    /// from the top left). If the size is not `width × height`, the pixels are first resized
    /// (cleared to transparent) and everything is redrawn. Changes outside `changed` are kept but
    /// may not show until those parts are redrawn for another reason.
    ///
    /// ```
    /// use kargui::{IRect, Surface};
    ///
    /// let screen = Surface::new();
    /// screen.update(64, 64, &[IRect::new(0, 0, 64, 64)], |px| px.fill(0xff202020));
    /// // a moving dot: only its old and new places are redrawn
    /// screen.update(64, 64, &[IRect::new(10, 10, 4, 4), IRect::new(12, 10, 4, 4)], |px| {
    ///     for y in 10..14 {
    ///         px[y * 64 + 10..y * 64 + 14].fill(0xff202020);
    ///         px[y * 64 + 12..y * 64 + 16].fill(0xffffffff);
    ///     }
    /// });
    /// ```
    pub fn update(&self, width: u32, height: u32, changed: &[IRect], f: impl FnOnce(&mut [u32])) {
        let mut s = self.lock();
        if (s.width, s.height) != (width, height) {
            s.resize(width, height);
        }
        f(&mut s.pixels);
        for r in changed {
            s.mark(*r);
        }
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, SurfaceState> {
        // 書く側が慌てて落ちても、画素は読める（壊れた所は次に書かれた時に直る）
        self.0.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// A mouse (or touchpad) button, for [`SurfaceEvent`].
///
/// ```
/// let b = kargui::PointerButton::Middle;
/// assert_ne!(b, kargui::PointerButton::Left);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PointerButton {
    /// The main button.
    Left,
    /// The wheel button.
    Middle,
    /// The secondary button.
    Right,
    /// The side button that goes back.
    Back,
    /// The side button that goes forward.
    Forward,
}

/// What happened over a [`Surface`] shown with [`Ui::surface`](crate::Ui::surface): input as it
/// came from the system, for a program that handles input itself (a web page, a game, a remote
/// desktop). Positions are in logical pixels from the surface's top left corner.
///
/// ```
/// use kargui::{PointerButton, SurfaceEvent};
///
/// fn describe(e: &SurfaceEvent) -> String {
///     match e {
///         SurfaceEvent::PointerDown { button: PointerButton::Middle, .. } => "middle click".into(),
///         SurfaceEvent::KeyDown { text, .. } if !text.is_empty() => format!("typed {text}"),
///         _ => String::new(),
///     }
/// }
/// assert_eq!(describe(&SurfaceEvent::FocusIn), "");
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SurfaceEvent {
    /// The pointer moved over the surface, or anywhere while a button pressed on the surface is
    /// held (then `x` and `y` can be outside it).
    PointerMove {
        /// From the left edge.
        x: f32,
        /// From the top edge.
        y: f32,
        /// The modifier keys held.
        mods: Mods,
    },
    /// The pointer left the surface (or something was put over it, such as a menu).
    PointerLeave,
    /// A button was pressed over the surface. `count` is 2 for the second press of a double
    /// click and 3 for a triple click.
    PointerDown {
        /// From the left edge.
        x: f32,
        /// From the top edge.
        y: f32,
        /// Which button.
        button: PointerButton,
        /// 1, 2 or 3.
        count: u8,
        /// The modifier keys held.
        mods: Mods,
    },
    /// A button was released (over the surface, or anywhere if it was pressed on the surface).
    PointerUp {
        /// From the left edge.
        x: f32,
        /// From the top edge.
        y: f32,
        /// Which button.
        button: PointerButton,
        /// The modifier keys held.
        mods: Mods,
    },
    /// The wheel turned or the touchpad scrolled over the surface. `dx` and `dy` are in logical
    /// pixels; positive `dy` scrolls down (towards the end) and positive `dx` to the right.
    /// `notches` is the number of wheel steps when a wheel with steps turned (each `1.0`), and
    /// `None` for smooth scrolling.
    Wheel {
        /// Where the pointer is, from the left edge.
        x: f32,
        /// Where the pointer is, from the top edge.
        y: f32,
        /// Horizontal amount.
        dx: f32,
        /// Vertical amount.
        dy: f32,
        /// Wheel steps (horizontal, vertical), if the wheel has steps.
        notches: Option<(f32, f32)>,
        /// The modifier keys held.
        mods: Mods,
    },
    /// A key was pressed (or repeats) while the surface has the keyboard focus. The key also reaches
    /// [`Ui::shortcut`](crate::Ui::shortcut): leave out the ones your app uses itself.
    KeyDown {
        /// The key, if kargui has a name for it.
        key: Option<Key>,
        /// The physical key's number on this system: the evdev code on Linux, the scan code on
        /// Windows and the virtual key code on macOS.
        code: u32,
        /// What the key types (empty for keys that type nothing, and while Ctrl or Alt is held).
        text: String,
        /// Whether it is a repeat from holding the key down.
        repeat: bool,
        /// The modifier keys held.
        mods: Mods,
    },
    /// A key was released while the surface has the keyboard focus.
    KeyUp {
        /// The key, if kargui has a name for it.
        key: Option<Key>,
        /// The physical key's number (see [`SurfaceEvent::KeyDown`]).
        code: u32,
        /// The modifier keys still held.
        mods: Mods,
    },
    /// The input method's text while composing (empty when the composition ended without text).
    /// Only while [`SurfaceView::ime`](crate::ui::SurfaceView::ime) is on.
    ImePreedit {
        /// The text being composed.
        text: String,
        /// Where the input method puts the caret, in bytes from the start of `text`.
        cursor: Option<usize>,
    },
    /// The input method finished text. Only while [`SurfaceView::ime`](crate::ui::SurfaceView::ime) is on.
    ImeCommit {
        /// The finished text.
        text: String,
    },
    /// The surface got the keyboard focus.
    FocusIn,
    /// The surface lost the keyboard focus (to another widget or because the window lost it).
    FocusOut,
}

/// The shape of the mouse pointer over a [`Surface`]
/// (see [`SurfaceView::cursor`](crate::ui::SurfaceView::cursor)). The names are those of CSS.
/// Systems without a shape show the nearest one they have.
///
/// ```
/// let c = kargui::Cursor::Pointer;
/// assert_ne!(c, kargui::Cursor::Default);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Cursor {
    /// The usual arrow.
    #[default]
    Default,
    /// A hand, for links.
    Pointer,
    /// An I-beam, for text.
    Text,
    /// For text written top to bottom.
    VerticalText,
    /// A cross.
    Crosshair,
    /// Something can be moved.
    Move,
    /// Something can be grabbed.
    Grab,
    /// Something is grabbed.
    Grabbing,
    /// Not allowed.
    NotAllowed,
    /// Busy: nothing can be done.
    Wait,
    /// Busy, but things can still be done.
    Progress,
    /// Help is available.
    Help,
    /// A context menu is available.
    ContextMenu,
    /// A table cell.
    Cell,
    /// A shortcut or alias will be made.
    Alias,
    /// Something will be copied.
    Copy,
    /// Cannot be dropped here.
    NoDrop,
    /// Scrolls in any direction.
    AllScroll,
    /// Resizes left and right.
    EwResize,
    /// Resizes up and down.
    NsResize,
    /// Resizes to the top right and bottom left.
    NeswResize,
    /// Resizes to the top left and bottom right.
    NwseResize,
    /// Moves the edge of a column.
    ColResize,
    /// Moves the edge of a row.
    RowResize,
    /// Zooms in.
    ZoomIn,
    /// Zooms out.
    ZoomOut,
    /// No pointer is shown.
    Hidden,
}

impl Cursor {
    /// CSS の名前（X のカーソルの組の名前でもある。x11.rs が使う）
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub(crate) fn css_name(self) -> &'static str {
        match self {
            Cursor::Default => "default",
            Cursor::Pointer => "pointer",
            Cursor::Text => "text",
            Cursor::VerticalText => "vertical-text",
            Cursor::Crosshair => "crosshair",
            Cursor::Move => "move",
            Cursor::Grab => "grab",
            Cursor::Grabbing => "grabbing",
            Cursor::NotAllowed => "not-allowed",
            Cursor::Wait => "wait",
            Cursor::Progress => "progress",
            Cursor::Help => "help",
            Cursor::ContextMenu => "context-menu",
            Cursor::Cell => "cell",
            Cursor::Alias => "alias",
            Cursor::Copy => "copy",
            Cursor::NoDrop => "no-drop",
            Cursor::AllScroll => "all-scroll",
            Cursor::EwResize => "ew-resize",
            Cursor::NsResize => "ns-resize",
            Cursor::NeswResize => "nesw-resize",
            Cursor::NwseResize => "nwse-resize",
            Cursor::ColResize => "col-resize",
            Cursor::RowResize => "row-resize",
            Cursor::ZoomIn => "zoom-in",
            Cursor::ZoomOut => "zoom-out",
            Cursor::Hidden => "none",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_marks_only_the_cells_it_touches() {
        let s = Surface::new();
        s.set(64, 64, &[0xff000000; 64 * 64]);
        let before_far = s.lock().version_in(IRect::new(48, 48, 16, 16));
        let before_near = s.lock().version_in(IRect::new(0, 0, 16, 16));
        s.update(64, 64, &[IRect::new(2, 2, 3, 3)], |px| px[2 * 64 + 2] = 0xffffffff);
        assert_eq!(s.lock().version_in(IRect::new(48, 48, 16, 16)), before_far);
        assert!(s.lock().version_in(IRect::new(0, 0, 16, 16)) > before_near);
    }

    #[test]
    fn resizing_clears_and_marks_everything() {
        let s = Surface::new();
        s.set(2, 2, &[0xffffffff; 4]);
        let v = s.lock().version_in(IRect::new(0, 0, 2, 2));
        s.update(3, 3, &[], |_| {});
        assert_eq!(s.size(), (3, 3));
        assert!(s.lock().pixels.iter().all(|&p| p == 0));
        assert!(s.lock().version_in(IRect::new(0, 0, 3, 3)) > v);
    }

    #[test]
    fn a_wrong_length_is_ignored() {
        let s = Surface::new();
        s.set(2, 2, &[0; 3]);
        assert_eq!(s.size(), (0, 0));
    }

    #[test]
    fn the_snapshot_is_rgba_and_follows_the_version() {
        let s = Surface::new();
        s.set(1, 1, &[0x80402010]);
        let a = s.lock().snapshot(9, 9).unwrap();
        assert_eq!(a.0.pixels, vec![0x40, 0x20, 0x10, 0x80]);
        let b = s.lock().snapshot(1, 1).unwrap();
        assert_eq!(a.0.id, b.0.id);
        s.set(1, 1, &[0xff000000]);
        assert_ne!(s.lock().snapshot(1, 1).unwrap().0.id, a.0.id);
        s.set(2, 2, &[0xff000001, 0xff000002, 0xff000003, 0xff000004]);
        assert_eq!(s.lock().snapshot(1, 2).unwrap().0.pixels, vec![0, 0, 1, 255, 0, 0, 3, 255]);
    }
}
