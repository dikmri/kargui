#![windows_subsystem = "windows"]

use std::fmt::Write as _;
use std::hint::black_box;
use std::ops::Range;
use std::process::ExitCode;
use std::time::Instant;

use kargui::{Align, App, Appearance, Options, Size, Theme, Ui, rgb};

const DISPLAY_LIMIT: usize = 200;
const USAGE: &str = "Usage: gui_lab [--style default|tauri] [--wheel immediate|smooth] [--scrollbar overlay|track|arrows]";

#[derive(Clone, Copy)]
enum Action {
    Load,
    Filter,
    Compute,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scrollbar {
    Overlay,
    Track,
    Arrows,
}

struct Lab {
    appearance: Option<Appearance>,
    smooth_wheel: bool,
    scrollbar: Scrollbar,
    row_count: usize,
    rows: String,
    shown: Vec<Range<usize>>,
    query: String,
    status: String,
}

impl Lab {
    fn select(&mut self, filter: bool) -> usize {
        self.shown.clear();
        let mut offset = 0;
        let mut count = 0;
        for row in self.rows.lines() {
            let start = offset;
            offset += row.len() + 1;
            if filter && !row.contains(self.query.as_str()) {
                continue;
            }
            if count < DISPLAY_LIMIT {
                self.shown.push(start..start + row.len());
            }
            count += 1;
            if !filter && count == DISPLAY_LIMIT {
                break;
            }
        }
        count
    }

    fn run(&mut self, action: Action) -> (&'static str, u64) {
        let (name, label, count) = match action {
            Action::Load => {
                self.rows.clear();
                self.rows.reserve(self.row_count.saturating_mul(36));
                for i in 0..self.row_count {
                    let group = i % 100;
                    let value = (i * 17 + 3) % 100_000;
                    writeln!(
                        self.rows,
                        "Item {i:05} | Group {group:02} | Value {value:05}"
                    )
                    .unwrap();
                }
                self.select(false);
                ("load", "Loaded", self.row_count as u64)
            }
            Action::Filter => ("filter", "Matched", self.select(true) as u64),
            Action::Compute => {
                let mut x = black_box(0x1234_5678u32);
                for _ in 0..2_000_000 {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                }
                ("compute", "Checksum", u64::from(x))
            }
        };
        self.status.clear();
        write!(self.status, "{label}: {count}").unwrap();
        (name, count)
    }
}

impl App for Lab {
    fn view(&mut self, ui: &mut Ui) {
        if let Some(appearance) = &self.appearance {
            ui.set_appearance(appearance);
        }
        ui.set_padding(12.0, 12.0);
        ui.set_gap(12.0);

        let mut action = None;
        ui.row(|ui| {
            ui.text_input(&mut self.query)
                .label("Filter text")
                .width(Size::Fixed(168.0));
            for (label, candidate) in [
                ("Load", Action::Load),
                ("Filter", Action::Filter),
                ("Compute", Action::Compute),
            ] {
                if ui.button(label).width(Size::Fixed(90.0)).clicked() {
                    action = Some(candidate);
                }
            }
        })
        .align(Align::Stretch)
        .gap(12.0)
        .height(Size::Fixed(34.0));

        let result = action.map(|action| (Instant::now(), self.run(action)));
        ui.row(|ui| {
            ui.label(self.status.as_str());
        })
        .height(Size::Fixed(20.0));

        let reset_scroll = matches!(action, Some(Action::Load | Action::Filter));
        let tauri = self.appearance.is_some();
        let list_view = |ui: &mut Ui| {
            let striped = tauri && !ui.high_contrast();
            let mut list = ui.list(self.shown.len(), 25.0).grow().smooth_wheel(self.smooth_wheel);
            if striped {
                list = list.alternate_row_color(rgb(0xf3f3f3)).separators(false);
            }
            if self.scrollbar != Scrollbar::Overlay {
                list = list.scrollbar_track(rgb(0xf2f2f2)).scrollbar_arrows(self.scrollbar == Scrollbar::Arrows);
            }
            if reset_scroll {
                list = list.scroll_to(0.0);
            }
            list.show(|ui, index| {
                ui.label(&self.rows[self.shown[index].clone()]);
            });
        };
        // Reserve the same frame inset in both modes so only the painting changes.
        if tauri {
            ui.card(list_view)
        } else {
            ui.column(list_view)
        }
        .padding(1.0, 1.0)
        .grow();

        if let Some((started, (name, count))) = result {
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            ui.set_title(format!("GUI Lab | {name} | {count} | {ms:.4}"));
        }
    }
}

fn tauri_appearance() -> Appearance {
    let light = Theme {
        background: rgb(0xffffff),
        text: rgb(0x000000),
        border: rgb(0xaaaaaa),
        button: rgb(0xefefef),
        button_hover: rgb(0xe5e5e5),
        button_pressed: rgb(0xd8d8d8),
        field: rgb(0xffffff),
        ..Theme::light()
    };
    Appearance::default()
        .light_theme(light)
        .border_width(1.0)
        .corner_radius(2.0)
}

fn main() -> ExitCode {
    let mut tauri = false;
    let mut smooth_wheel = None;
    let mut scrollbar = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(flag) = args.next() {
        let read_choice = |arg: Option<std::ffi::OsString>, off: &str, on: &str| match arg.as_deref().and_then(std::ffi::OsStr::to_str) {
            Some(value) if value == off => Some(false),
            Some(value) if value == on => Some(true),
            _ => None,
        };
        let valid = match flag.to_str() {
            Some("--style") => read_choice(args.next(), "default", "tauri").map(|v| tauri = v).is_some(),
            Some("--wheel") => read_choice(args.next(), "immediate", "smooth").map(|v| smooth_wheel = Some(v)).is_some(),
            Some("--scrollbar") => match args.next().as_deref().and_then(std::ffi::OsStr::to_str) {
                Some("overlay") => { scrollbar = Some(Scrollbar::Overlay); true }
                Some("track") => { scrollbar = Some(Scrollbar::Track); true }
                Some("arrows") => { scrollbar = Some(Scrollbar::Arrows); true }
                _ => false,
            },
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ => false,
        };
        if !valid {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    }
    let mut options = Options::new("GUI Lab | ready");
    options.size = (560.0, 360.0);
    options.dark = Some(false);
    let row_count = std::env::var("GUI_LAB_ROWS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(50_000);
    let lab = Lab {
        appearance: tauri.then(tauri_appearance),
        smooth_wheel: smooth_wheel.unwrap_or(tauri),
        scrollbar: scrollbar.unwrap_or(if tauri { Scrollbar::Arrows } else { Scrollbar::Overlay }),
        row_count,
        rows: String::new(),
        shown: Vec::with_capacity(DISPLAY_LIMIT),
        query: "Group 42".into(),
        status: "Ready".into(),
    };
    match kargui::run(options, lab) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Could not open GUI Lab: {error}");
            ExitCode::FAILURE
        }
    }
}
