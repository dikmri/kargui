#![cfg_attr(windows, windows_subsystem = "windows")]

use std::ffi::OsStr;
use std::path::PathBuf;
use std::time::Instant;

use kargui as kit;
use kit::{App, Frame, Options, Ui};

mod screen;
use screen::{Design, SearchDemo, WINDOW_HEIGHT, WINDOW_WIDTH};

struct NativeDemo {
    screen: SearchDemo,
    ready: Option<(PathBuf, Instant)>,
}

impl App for NativeDemo {
    fn view(&mut self, ui: &mut Ui) {
        self.screen.view(ui);
    }

    fn presented(&mut self, _frame: &Frame) {
        if let Some((path, started)) = self.ready.take()
            && let Err(error) = std::fs::write(&path, format!("{}\n", started.elapsed().as_micros()))
        {
            eprintln!("Could not write --ready file {}: {error}", path.display());
            std::process::exit(1);
        }
    }
}

fn parse_position(value: &OsStr) -> Option<(f32, f32)> {
    let (x, y) = value.to_str()?.split_once(',')?;
    let (x, y) = (x.parse::<f32>().ok()?, y.parse::<f32>().ok()?);
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let mut design = Design::After;
    let mut ready = None;
    let mut options = Options::new("GUI Lab");
    options.size = (WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32);
    options.dark = Some(false);
    options.high_contrast = Some(false);
    options.activate = false;
    options.custom_title_bar = false;

    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--design") => {
                design = match args.next().as_deref().and_then(OsStr::to_str) {
                    Some("before") => Design::Before,
                    Some("after") => Design::After,
                    _ => return Err("--design requires before or after".into()),
                };
            }
            Some("--ready") => {
                let path = args.next().ok_or("--ready requires a file path")?;
                ready = Some((PathBuf::from(path), started));
            }
            Some("--position") => {
                options.position = Some(
                    args.next().as_deref().and_then(parse_position)
                        .ok_or("--position requires finite X,Y coordinates")?,
                );
            }
            _ => return Err(format!("Unknown argument: {arg:?}").into()),
        }
    }

    kit::run(options, NativeDemo { screen: SearchDemo::new(design), ready })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kit::{Key, Mods, test::Harness};

    #[test]
    fn both_layouts_have_the_same_result_row_pitch() {
        for (design, first, second) in [
            (Design::Before, "Item 00042 | Group 42 | Value 00717", "Item 00142 | Group 42 | Value 02417"),
            (Design::After, "00042", "00142"),
        ] {
            let window = Harness::with_size(
                SearchDemo::new(design), WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32, 1.0,
            );
            assert_eq!(window.find(second).unwrap().y - window.find(first).unwrap().y, 24.0);
        }
    }

    #[test]
    fn both_layouts_filter_and_reload_the_same_rows() {
        for design in [Design::Before, Design::After] {
            let mut window = Harness::with_size(
                SearchDemo::new(design), WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32, 1.0,
            );
            let check = |window: &Harness<SearchDemo>, status, text, cells: [&str; 3]| {
                assert!(window.find(status).is_some(), "missing {status:?}");
                match design {
                    Design::Before => assert!(window.find(text).is_some(), "missing {text:?}"),
                    Design::After => {
                        for cell in cells {
                            assert!(window.find(cell).is_some(), "missing cell {cell:?}");
                        }
                    }
                }
            };
            check(&window, "Matched 500 rows; showing 200.",
                "Item 00042 | Group 42 | Value 00717", ["00042", "42", "00717"]);

            window.click("Filter text")
                .press_with(Key::A, Mods { ctrl: true, ..Mods::default() })
                .type_text("Item 00315")
                .click("Filter");
            check(&window, "Matched 1 rows; showing 1.",
                "Item 00315 | Group 15 | Value 05358", ["00315", "15", "05358"]);

            window.click("Load");
            check(&window, "Loaded 50000 rows; showing 200.",
                "Item 00000 | Group 00 | Value 00003", ["00000", "00", "00003"]);
        }
    }
}
