use std::fmt::Write as _;
use std::hint::black_box;

use super::kit::{App, Size, Ui, ui::TableColumn};

pub(super) const WINDOW_WIDTH: i32 = 560;
pub(super) const WINDOW_HEIGHT: i32 = 360;
const RESULT_ROW_HEIGHT: f32 = 24.0;

const ROW_COUNT: usize = 50_000;
const DISPLAY_LIMIT: usize = 200;
// 生成する行はすべて同じ幅の ASCII。元の行と表の升で同じ文字列を使う。
const ROW_STRIDE: usize = "Item 00000 | Group 00 | Value 00000\n".len();

#[derive(Clone, Copy)]
pub(super) enum Design {
    Before,
    After,
}

#[derive(Clone, Copy)]
enum Action {
    Load,
    Filter,
    Compute,
}

pub(super) struct SearchDemo {
    design: Design,
    rows: String,
    shown: Vec<usize>,
    query: String,
    results_status: String,
    compute_status: String,
    columns: [TableColumn; 3],
}

impl SearchDemo {
    pub(super) fn new(design: Design) -> Self {
        let mut demo = Self {
            design,
            rows: String::with_capacity(ROW_COUNT * ROW_STRIDE),
            shown: Vec::with_capacity(DISPLAY_LIMIT),
            query: "Group 42".into(),
            results_status: String::new(),
            compute_status: String::new(),
            columns: [
                TableColumn::new("Item").fill(),
                TableColumn::new("Group").width(114.0).right(),
                TableColumn::new("Value").width(134.0).right(),
            ],
        };
        demo.load_corpus();
        demo.filter();
        demo
    }

    fn load_corpus(&mut self) {
        self.rows.clear();
        for i in 0..ROW_COUNT {
            let group = i % 100;
            let value = (i * 17 + 3) % 100_000;
            writeln!(self.rows, "Item {i:05} | Group {group:02} | Value {value:05}").unwrap();
        }
    }

    fn filter(&mut self) {
        self.shown.clear();
        let mut count = 0;
        for (i, row) in self.rows.lines().enumerate() {
            if row.contains(&self.query) {
                count += 1;
                if self.shown.len() < DISPLAY_LIMIT {
                    self.shown.push(i);
                }
            }
        }
        self.results_status.clear();
        write!(self.results_status, "Matched {count} rows; showing {}.", self.shown.len()).unwrap();
    }

    fn run(&mut self, action: Option<Action>) {
        let Some(action) = action else { return };
        self.compute_status.clear();
        match action {
            Action::Load => {
                self.load_corpus();
                self.shown.clear();
                self.shown.extend(0..DISPLAY_LIMIT.min(ROW_COUNT));
                self.results_status.clear();
                write!(self.results_status, "Loaded {ROW_COUNT} rows; showing {}.", self.shown.len()).unwrap();
            }
            Action::Filter => self.filter(),
            Action::Compute => {
                let mut x = black_box(0x1234_5678u32);
                for _ in 0..2_000_000 {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                }
                write!(self.compute_status, "Result: {x}").unwrap();
            }
        }
    }

    fn row(&self, index: usize) -> &str {
        let start = self.shown[index] * ROW_STRIDE;
        &self.rows[start..start + ROW_STRIDE - 1]
    }

    fn before(&mut self, ui: &mut Ui) {
        ui.column(|ui| {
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
            .gap(12.0)
            .height(Size::Fixed(34.0));
            self.run(action);
            ui.label(if self.compute_status.is_empty() { &self.results_status } else { &self.compute_status });
            ui.list(self.shown.len(), RESULT_ROW_HEIGHT).grow().show(|ui, index| {
                ui.label(self.row(index));
            });
        })
        .gap(14.0)
        .padding(12.0, 12.0)
        .grow();
    }

    fn after(&mut self, ui: &mut Ui) {
        ui.column(|ui| {
            ui.heading("Search items");
            let mut action = None;
            ui.row(|ui| {
                ui.text_input(&mut self.query).label("Filter text").grow();
                if ui.button("Filter").primary().width(Size::Fixed(76.0)).clicked() {
                    action = Some(Action::Filter);
                }
                ui.toolbar(|toolbar| {
                    if toolbar.ui().button("Load").width(Size::Fixed(56.0)).clicked() {
                        action = Some(Action::Load);
                    }
                    if toolbar.ui().button("Compute").width(Size::Fixed(76.0)).clicked() {
                        action = Some(Action::Compute);
                    }
                })
                .label("Data actions")
                .gap(4.0);
            })
            .gap(10.0)
            .height(Size::Fixed(34.0));
            self.run(action);
            ui.column(|ui| {
                ui.row(|ui| {
                    ui.label("Results").bold();
                    ui.label(self.results_status.as_str()).weak();
                    if !self.compute_status.is_empty() {
                        ui.fill();
                        ui.label(self.compute_status.as_str()).weak();
                    }
                });
                ui.table(&self.columns, self.shown.len(), RESULT_ROW_HEIGHT)
                    .label("Results table")
                    .grow()
                    .show(|row, index| {
                        let text = self.row(index);
                        row.text(&text[5..10]);
                        row.text(&text[19..21]);
                        row.text(&text[30..]);
                    });
            })
            .gap(4.0)
            .grow();
        })
        .gap(10.0)
        .padding(8.0, 6.0)
        .grow();
    }
}

impl App for SearchDemo {
    fn view(&mut self, ui: &mut Ui) {
        match self.design {
            Design::Before => self.before(ui),
            Design::After => self.after(ui),
        }
    }
}
