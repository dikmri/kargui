use std::ops::Range;

use super::search_screen::{Design, SearchDemo};
use crate::input::Event;
use crate::runtime::Runtime;
use crate::{App, IRect, Key, Mods, Size, Surface, Ui};

const LIST_ROWS: usize = 10_000;
const ROW_HEIGHT: f32 = 32.0;
const WHEEL_STEP: i32 = 32;
const WHEEL_HALF_CYCLE: usize = 8;

// 2 つの文字列の境目（size の数値の後ろ）で、1 文字だけ出し入れする。
const CODE_PREFIX: &str = "fn preview(width: usize, height: usize) -> Vec<u32> {
    let mut pixels = vec![0xff18_2028; width * height];
    let stride = width;
    let ink = 0xff80_b0ff;
    let left = 8;
    let top = 12;
    let size = 24";
const CODE_SUFFIX: &str = ";

    for y in top..(top + size).min(height) {
        let row = &mut pixels[y * stride..(y + 1) * stride];
        for (x, pixel) in row.iter_mut().enumerate().skip(left).take(size) {
            if (x + y) % 2 == 0 {
                *pixel = ink;
            }
        }
    }

    pixels
}

fn main() {
    let width = 96;
    let height = 64;
    let pixels = preview(width, height);
    assert_eq!(pixels.len(), width * height);
}
";
const CODE_CHAR: char = '0';

const SURFACE_WIDTH: u32 = 640;
const SURFACE_HEIGHT: u32 = 320;
const SURFACE_BACKGROUND: u32 = 0xff18_2028;
const PATCH: IRect = IRect::new(128, 96, 16, 16);
const PATCH_COLORS: [u32; 2] = [0xff80_b0ff, 0xff30_6080];

fn patch_rows() -> impl Iterator<Item = Range<usize>> {
    (PATCH.y..PATCH.bottom()).map(|y| {
        let start = y as usize * SURFACE_WIDTH as usize + PATCH.x as usize;
        start..start + PATCH.w as usize
    })
}

#[derive(Clone, Copy)]
pub(super) enum Scenario {
    ListScroll,
    CodeInput,
    SurfacePatch,
    SearchScroll(Design),
}

impl Scenario {
    pub(super) const ALL: [Self; 3] = [Self::ListScroll, Self::CodeInput, Self::SurfacePatch];
    pub(super) const DESIGNS: [Self; 2] = [Self::SearchScroll(Design::Before), Self::SearchScroll(Design::After)];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::ListScroll => "list_scroll",
            Self::CodeInput => "code_input",
            Self::SurfacePatch => "surface_patch",
            Self::SearchScroll(Design::Before) => "search_scroll_before",
            Self::SearchScroll(Design::After) => "search_scroll_after",
        }
    }

    pub(super) fn setup(self, rt: &mut Runtime) -> Workload {
        let mut workload = Workload(match self {
            Self::ListScroll => Fixture::List {
                rows: (0..LIST_ROWS).map(|i| format!("Item {i:05}")).collect(),
                pointer: (rt.cx.width / 2.0, rt.cx.height / 2.0),
            },
            Self::CodeInput => {
                let mut source = String::with_capacity(CODE_PREFIX.len() + CODE_SUFFIX.len() + CODE_CHAR.len_utf8());
                source.push_str(CODE_PREFIX);
                source.push_str(CODE_SUFFIX);
                Fixture::Code { source, focus_once: true }
            }
            Self::SurfacePatch => {
                let surface = Surface::new();
                let all = IRect::new(0, 0, SURFACE_WIDTH as i32, SURFACE_HEIGHT as i32);
                surface.update(SURFACE_WIDTH, SURFACE_HEIGHT, &[all], |pixels| {
                    pixels.fill(SURFACE_BACKGROUND);
                    for row in patch_rows() {
                        pixels[row].fill(PATCH_COLORS[1]);
                    }
                });
                Fixture::Surface(surface)
            }
            Self::SearchScroll(design) => Fixture::SearchScroll {
                app: SearchDemo::new(design),
                pointer: (rt.cx.width / 2.0, rt.cx.height * 0.75),
            },
        });
        rt.frame(&mut workload, Vec::new());
        if let Fixture::List { pointer: (x, y), .. } | Fixture::SearchScroll { pointer: (x, y), .. } = &workload.0 {
            assert!(rt.cx.prev.lists.iter().any(|list| list.rect.contains(*x, *y)), "wheel position missed the list");
        }
        workload
    }
}

pub(super) struct Workload(Fixture);

enum Fixture {
    List { rows: Vec<String>, pointer: (f32, f32) },
    Code { source: String, focus_once: bool },
    Surface(Surface),
    SearchScroll { app: SearchDemo, pointer: (f32, f32) },
}

impl Workload {
    pub(super) fn step(&mut self, index: usize) -> Vec<Event> {
        match &self.0 {
            Fixture::List { pointer: (x, y), .. } | Fixture::SearchScroll { pointer: (x, y), .. } => {
                let down = index % (2 * WHEEL_HALF_CYCLE) < WHEEL_HALF_CYCLE;
                let dy = if down { WHEEL_STEP } else { -WHEEL_STEP };
                vec![Event::Wheel { x: *x, y: *y, dy: dy as f32 }]
            }
            Fixture::Code { .. } => vec![if index % 2 == 0 { Event::Char(CODE_CHAR) } else { Event::Key { key: Key::Backspace, mods: Mods::NONE } }],
            Fixture::Surface(surface) => {
                surface.update(SURFACE_WIDTH, SURFACE_HEIGHT, &[PATCH], |pixels| {
                    for row in patch_rows() {
                        pixels[row].fill(PATCH_COLORS[index % PATCH_COLORS.len()]);
                    }
                });
                Vec::new()
            }
        }
    }

    pub(super) fn validate(&self, rt: &Runtime, index: usize) {
        match &self.0 {
            Fixture::List { .. } | Fixture::SearchScroll { .. } => {
                let cycle = 2 * WHEEL_HALF_CYCLE;
                let phase = index % cycle + 1;
                let expected = phase.min(cycle - phase) as i32 * WHEEL_STEP;
                let list = &rt.cx.prev.lists[0];
                let drawn_offset = rt.draw.layers.iter().filter_map(|layer| layer.scroll).find(|scroll| scroll.id == list.id.0).map(|scroll| scroll.offset);
                assert_eq!(drawn_offset, Some(expected), "list offset after step {index}");
            }
            Fixture::Code { source, .. } => {
                let inserted = index % 2 == 0;
                let tail = if inserted { source.strip_prefix(CODE_PREFIX).and_then(|s| s.strip_prefix(CODE_CHAR)) } else { source.strip_prefix(CODE_PREFIX) };
                assert!(tail == Some(CODE_SUFFIX), "unexpected code editor text after step {index}");
                let focus = rt.cx.focus.filter(|id| rt.cx.prev.code_fields.contains(id)).expect("code editor lost focus");
                let edit = &rt.cx.edits[&focus];
                let expected = CODE_PREFIX.len() + if inserted { CODE_CHAR.len_utf8() } else { 0 };
                assert_eq!((edit.cursor, edit.anchor), (expected, expected), "code editor caret after step {index}");
            }
            Fixture::Surface(surface) => {
                let drawn = rt.draw.quads.iter().find(|q| q.surface_index().is_some_and(|i| rt.draw.surfaces[i] == *surface)).expect("surface not drawn");
                assert_eq!((drawn.rect[2], drawn.rect[3]), (SURFACE_WIDTH as f32, SURFACE_HEIGHT as f32));
                let pixels = surface.lock();
                let color = PATCH_COLORS[index % PATCH_COLORS.len()];
                assert!(patch_rows().all(|row| pixels.pixels[row].iter().all(|&p| p == color)), "unexpected surface patch after step {index}");
            }
        }
    }
}

impl App for Workload {
    fn view(&mut self, ui: &mut Ui) {
        match &mut self.0 {
            Fixture::List { rows, .. } => {
                ui.heading("Items");
                ui.list(rows.len(), ROW_HEIGHT).grow().show(|ui, i| {
                    ui.label(rows[i].as_str());
                });
            }
            Fixture::Code { source, focus_once } => {
                ui.heading("Source");
                let editor = ui.code_editor(source).grow();
                if std::mem::take(focus_once) {
                    let at = CODE_PREFIX.len();
                    editor.select(at..at).focus();
                }
            }
            Fixture::Surface(surface) => {
                ui.heading("Preview");
                ui.surface(surface).width(Size::Fixed(SURFACE_WIDTH as f32)).height(Size::Fixed(SURFACE_HEIGHT as f32));
            }
            Fixture::SearchScroll { app, .. } => app.view(ui),
        }
    }
}
