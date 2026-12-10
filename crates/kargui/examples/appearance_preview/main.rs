use std::{ffi::OsStr, process::ExitCode};

use kargui::{App, Appearance, Options, Size, Theme, Ui, rgb};

const TITLE: &str = "Appearance Preview";
const USAGE: &str = "Usage: appearance_preview [--style default|rounded|square|iced|slint] [--light|--dark] [--high-contrast] [--no-focus]";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Default,
    Rounded,
    Square,
    Iced,
    Slint,
}

impl Style {
    const CHOICES: [(Self, &str, &str); 5] = [
        (Self::Default, "default", "Default"),
        (Self::Rounded, "rounded", "Rounded"),
        (Self::Square, "square", "Square"),
        (Self::Iced, "iced", "Iced inspired"),
        (Self::Slint, "slint", "Slint inspired"),
    ];

    fn from_arg(value: &str) -> Option<Self> {
        Self::CHOICES
            .iter()
            .find_map(|&(style, arg, _)| (value == arg).then_some(style))
    }

    fn appearance(self) -> Appearance {
        let appearance = Appearance::default();
        match self {
            Self::Default => appearance,
            Self::Rounded => appearance
                .light_theme(light_palette())
                .dark_theme(dark_palette())
                .border_width(2.0)
                .corner_radius(10.0),
            // Keep the palette so the difference comes from the frames alone.
            Self::Square => appearance
                .light_theme(light_palette())
                .dark_theme(dark_palette())
                .border_width(0.0)
                .corner_radius(0.0),
            Self::Iced => appearance
                .light_theme(iced_palette(false))
                .dark_theme(iced_palette(true))
                .border_width(1.0)
                .corner_radius(2.0),
            Self::Slint => appearance
                .light_theme(slint_palette(false))
                .dark_theme(slint_palette(true))
                .border_width(1.0)
                .corner_radius(4.0),
        }
    }

    fn status(self) -> &'static str {
        match self {
            Self::Default => "Style: Default",
            Self::Rounded => "Style: Rounded",
            Self::Square => "Style: Square",
            Self::Iced => "Style: Iced inspired",
            Self::Slint => "Style: Slint inspired",
        }
    }
}

fn light_palette() -> Theme {
    Theme {
        background: rgb(0xf5f0fa),
        text: rgb(0x251832),
        weak_text: rgb(0x5e4d70),
        done_text: rgb(0x705c83),
        border: rgb(0x796689),
        separator: rgb(0xd6c8e3),
        accent: rgb(0x613b9c),
        on_accent: rgb(0xffffff),
        button: rgb(0xeae0f3),
        button_hover: rgb(0xe0d0ee),
        button_pressed: rgb(0xd4bce7),
        field: rgb(0xffffff),
        selection: rgb(0xdcc7f4),
        selected: rgb(0xdcc7f4),
    }
}

fn dark_palette() -> Theme {
    Theme {
        background: rgb(0x1b1524),
        text: rgb(0xf4ebff),
        weak_text: rgb(0xcab8de),
        done_text: rgb(0xae9abb),
        border: rgb(0x9a82b0),
        separator: rgb(0x51425e),
        accent: rgb(0xc8a9f9),
        on_accent: rgb(0x26133f),
        button: rgb(0x382b47),
        button_hover: rgb(0x483657),
        button_pressed: rgb(0x58426a),
        field: rgb(0x251d30),
        selection: rgb(0x5a4475),
        selected: rgb(0x5a4475),
    }
}

// Inspired by the Iced 0.14 light/dark palettes. Adjust the indigo for
// readable foregrounds and use kargui's own widgets in both modes.
fn iced_palette(dark: bool) -> Theme {
    if dark {
        Theme {
            background: rgb(0x2b2d31),
            text: rgb(0xe6e6e6),
            weak_text: rgb(0xc2c5d0),
            done_text: rgb(0xb3b7c5),
            border: rgb(0x696e7d),
            separator: rgb(0x454954),
            accent: rgb(0x9ba6ff),
            on_accent: rgb(0x181c3b),
            button: rgb(0x383b43),
            button_hover: rgb(0x434755),
            button_pressed: rgb(0x505569),
            field: rgb(0x24262c),
            selection: rgb(0x4a517d),
            selected: rgb(0x4a517d),
        }
    } else {
        Theme {
            background: rgb(0xffffff),
            text: rgb(0x171923),
            weak_text: rgb(0x505569),
            done_text: rgb(0x646a7f),
            border: rgb(0xb3b9cd),
            separator: rgb(0xe3e6ef),
            accent: rgb(0x4d57d9),
            on_accent: rgb(0xffffff),
            button: rgb(0xeff1f8),
            button_hover: rgb(0xe3e7f4),
            button_pressed: rgb(0xd6dcf1),
            field: rgb(0xf8f9fd),
            selection: rgb(0xdce1ff),
            selected: rgb(0xdce1ff),
        }
    }
}

// Inspired by Slint's Fluent style. Use its fallback blues and approximate
// its translucent surfaces and gradients with solid colors.
fn slint_palette(dark: bool) -> Theme {
    if dark {
        Theme {
            background: rgb(0x1c1c1c),
            text: rgb(0xffffff),
            weak_text: rgb(0xcfcfcf),
            done_text: rgb(0xb3b3b3),
            border: rgb(0x595959),
            separator: rgb(0x343434),
            accent: rgb(0x60cdff),
            on_accent: rgb(0x000000),
            button: rgb(0x2a2a2a),
            button_hover: rgb(0x333333),
            button_pressed: rgb(0x383838),
            field: rgb(0x232323),
            selection: rgb(0x164d69),
            selected: rgb(0x164d69),
        }
    } else {
        Theme {
            background: rgb(0xfafafa),
            text: rgb(0x1a1a1a),
            weak_text: rgb(0x595959),
            done_text: rgb(0x6b6b6b),
            border: rgb(0xc5c5c5),
            separator: rgb(0xe6e6e6),
            accent: rgb(0x005fb8),
            on_accent: rgb(0xffffff),
            button: rgb(0xffffff),
            button_hover: rgb(0xf1f1f1),
            button_pressed: rgb(0xe8e8e8),
            field: rgb(0xffffff),
            selection: rgb(0xcfe8fb),
            selected: rgb(0xcfe8fb),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Category {
    General,
    Work,
    Personal,
}

const CATEGORIES: [(Category, &str); 3] = [
    (Category::General, "General"),
    (Category::Work, "Work"),
    (Category::Personal, "Personal"),
];

struct Preview {
    style: Style,
    appearance: Appearance,
    title: String,
    category: Category,
    pinned: bool,
    submissions: u32,
}

impl Preview {
    fn new(style: Style) -> Self {
        Self {
            style,
            appearance: style.appearance(),
            title: "Window appearance notes".into(),
            category: Category::General,
            pinned: false,
            submissions: 0,
        }
    }
}

impl App for Preview {
    fn view(&mut self, ui: &mut Ui) {
        ui.set_appearance(&self.appearance);
        ui.set_padding(22.0, 20.0);
        ui.set_gap(12.0);
        ui.heading(TITLE);
        ui.label(if ui.high_contrast() {
            "High contrast overrides custom styles."
        } else {
            "Switch styles without changing the draft below."
        })
        .weak();

        let mut next = self.style;
        ui.row(|ui| {
            for (style, _, label) in Style::CHOICES {
                if ui.button(label).width(Size::Fixed(94.0)).clicked() {
                    next = style;
                }
            }
            ui.fill();
            ui.label(self.style.status()).bold();
        })
        .gap(8.0);

        ui.card(|ui| {
            ui.heading("Draft note");
            let mut enter = false;
            ui.row(|ui| {
                ui.column(|ui| {
                    ui.label("Title").bold();
                    enter = ui
                        .text_input(&mut self.title)
                        .label("Title")
                        .hint("Enter a note title")
                        .width(Size::Fill(1.0))
                        .submitted();
                })
                .width(Size::Fill(1.0));
                ui.column(|ui| {
                    ui.label("Category").bold();
                    ui.dropdown(&mut self.category, &CATEGORIES)
                        .label("Category")
                        .width(Size::Fill(1.0));
                })
                .width(Size::Fixed(144.0));
            })
            .gap(16.0);
            ui.checkbox(&mut self.pinned, "Pin note");
            ui.row(|ui| {
                if ui.button("Clear title").clicked() {
                    self.title.clear();
                }
                let can_submit = !self.title.trim().is_empty();
                if (ui
                    .button("Submit note")
                    .primary()
                    .enabled(can_submit)
                    .clicked()
                    || enter)
                    && can_submit
                {
                    self.submissions += 1;
                }
                ui.fill();
                ui.label(format!("Submissions: {}", self.submissions))
                    .weak();
            });
        })
        .padding(18.0, 16.0)
        .gap(12.0);

        ui.label("Submissions are counted here only; the draft stays editable.")
            .weak();
        if next != self.style {
            self.style = next;
            self.appearance = next.appearance();
            // Start the next frame with the new appearance, including the style buttons.
            ui.request_frame();
        }
    }
}

fn main() -> ExitCode {
    let mut options = Options::new(TITLE);
    options.size = (710.0, 375.0);
    options.min_size = Some((700.0, 360.0));
    let mut style = Style::Default;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--no-focus") => options.activate = false,
            Some("--light") => options.dark = Some(false),
            Some("--dark") => options.dark = Some(true),
            Some("--high-contrast") => options.high_contrast = Some(true),
            Some("--style") => {
                let Some(requested) = args
                    .next()
                    .as_deref()
                    .and_then(OsStr::to_str)
                    .and_then(Style::from_arg)
                else {
                    eprintln!("Invalid or missing --style value.\n{USAGE}");
                    return ExitCode::from(2);
                };
                style = requested;
            }
            Some("-h" | "--help") => {
                println!(
                    "{USAGE}\n--style sets the starting style; --no-focus opens without taking keyboard focus."
                );
                return ExitCode::SUCCESS;
            }
            _ => {
                eprintln!("Unknown argument: {arg:?}\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }

    if let Err(error) = kargui::run(options, Preview::new(style)) {
        eprintln!("Could not open {TITLE}: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
