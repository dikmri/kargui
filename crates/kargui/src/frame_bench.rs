//! Headless Runtime and CPU drawing microbenchmark.

#[path = "../examples/design_compare/screen.rs"]
mod search_screen;
mod workload;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate as kit;
use crate::cpu_frame::{self, CpuFrame};
use crate::damage::Summary;
use crate::runtime::Runtime;
use crate::text::Text;
use crate::ui::context::MemoryClipboard;
use workload::Scenario;

const SCALE: f32 = 1.0;
const WARMUP: usize = 32;
const DEFAULT_SAMPLES: usize = 128;
const MAX_SAMPLES: usize = 4096;
const TEXT_BACKEND: &str = if cfg!(all(windows, not(feature = "portable-text"))) {
    "directwrite"
} else {
    "parley-swash"
};

#[derive(Clone, Copy, Default)]
struct Allocations {
    calls: u64,
    bytes: u64,
}

thread_local! {
    static ALLOCATIONS: Cell<Option<Allocations>> = const { Cell::new(None) };
}

struct BenchAllocator;

#[global_allocator]
static BENCH_ALLOCATOR: BenchAllocator = BenchAllocator;

// System へ渡すポインターやレイアウトは変えず、要求だけ数える。
unsafe impl GlobalAlloc for BenchAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_allocation(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count_allocation(size);
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn count_allocation(bytes: usize) {
    let _ = ALLOCATIONS.try_with(|counter| {
        if let Some(mut totals) = counter.get() {
            totals.calls = totals.calls.saturating_add(1);
            totals.bytes = totals.bytes.saturating_add(bytes as u64);
            counter.set(Some(totals));
        }
    });
}

struct AllocationScope;

impl AllocationScope {
    fn start() -> Self {
        ALLOCATIONS.with(|counter| counter.set(Some(Allocations::default())));
        Self
    }

    fn totals(&self) -> Allocations {
        ALLOCATIONS.with(|counter| counter.get().unwrap())
    }
}

impl Drop for AllocationScope {
    fn drop(&mut self) {
        ALLOCATIONS.with(|counter| counter.set(None));
    }
}

fn measure<const TIMED: bool, T>(sample: bool, phase: impl FnOnce() -> T) -> (T, u64, Allocations) {
    if !sample {
        (phase(), 0, Allocations::default())
    } else if TIMED {
        let start = Instant::now();
        let result = phase();
        (result, u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX), Allocations::default())
    } else {
        let scope = AllocationScope::start();
        let result = phase();
        (result, 0, scope.totals())
    }
}

struct Samples {
    runtime_frame_ns: Vec<u64>,
    cpu_draw_ns: Vec<u64>,
    total_ns: Vec<u64>,
    allocation_calls: Vec<u64>,
    requested_bytes: Vec<u64>,
    repainted_pixels: Vec<u64>,
}

type ScenarioReport = [(&'static str, (u64, u64)); 6];

impl Samples {
    fn new(count: usize) -> Self {
        let frames = || Vec::with_capacity(count);
        Self {
            runtime_frame_ns: frames(),
            cpu_draw_ns: frames(),
            total_ns: frames(),
            allocation_calls: frames(),
            requested_bytes: frames(),
            repainted_pixels: frames(),
        }
    }

    fn report(mut self) -> ScenarioReport {
        [
            ("runtime_frame_ns", &mut self.runtime_frame_ns),
            ("cpu_draw_ns", &mut self.cpu_draw_ns),
            ("total_ns", &mut self.total_ns),
            ("allocation_calls", &mut self.allocation_calls),
            ("requested_bytes", &mut self.requested_bytes),
            ("repainted_pixels", &mut self.repainted_pixels),
        ]
        .map(|(name, values)| (name, percentiles(values)))
    }
}

fn percentiles(values: &mut [u64]) -> (u64, u64) {
    values.sort_unstable();
    let rank = |percent: usize| values[(values.len() * percent).div_ceil(100) - 1];
    (rank(50), rank(95))
}

fn draw(rt: &Runtime, pixels: &mut [u32], (width, height): (i32, i32), prev: &Summary, full: bool) -> CpuFrame {
    cpu_frame::draw(pixels, width, height, &rt.draw, &rt.cx.text.atlas, rt.cx.theme.background, prev, full)
}

fn run_pass<const TIMED: bool>(scenario: Scenario, viewport: (i32, i32), count: usize, samples: &mut Samples) {
    let name = scenario.name();
    let text = Text::new().expect("the benchmark text engine starts");
    let mut rt = Runtime::new(text, false, Box::new(MemoryClipboard::default()), "Frame benchmark".into());
    let (width, height) = viewport;
    rt.resize(width as f32, height as f32, SCALE);
    rt.cx.frozen = Some(Duration::ZERO);
    rt.cx.reduce_motion = true;
    let mut app = scenario.setup(&mut rt);
    let mut pixels = vec![0; (width * height) as usize];
    let mut summary = draw(&rt, &mut pixels, viewport, &Summary::default(), true).summary;
    let mut reference = pixels.clone();

    for index in 0..WARMUP + count {
        let sample = index >= WARMUP;
        let events = app.step(index);
        let (_, runtime_ns, runtime_allocations) = measure::<TIMED, _>(sample, || rt.frame(&mut app, events));
        let (frame, cpu_ns, cpu_allocations) = measure::<TIMED, _>(sample, || draw(&rt, &mut pixels, viewport, &summary, false));
        summary = frame.summary;

        app.validate(&rt, index);
        if index == 0 {
            assert!(pixels != reference, "{name}: the first workload step did not visibly change the frame");
        }
        if sample {
            if TIMED {
                samples.runtime_frame_ns.push(runtime_ns);
                samples.cpu_draw_ns.push(cpu_ns);
                samples.total_ns.push(runtime_ns.saturating_add(cpu_ns));
                samples.repainted_pixels.push(frame.repainted_pixels);
            } else {
                samples.allocation_calls.push(runtime_allocations.calls.saturating_add(cpu_allocations.calls));
                samples.requested_bytes.push(runtime_allocations.bytes.saturating_add(cpu_allocations.bytes));
            }
        }
    }

    draw(&rt, &mut reference, viewport, &summary, true);
    if let Some(index) = pixels.iter().zip(&reference).position(|(actual, expected)| actual != expected) {
        panic!(
            "{name}: terminal incremental frame differs from a full redraw at ({}, {}): {:08x} != {:08x}",
            index % width as usize,
            index / width as usize,
            pixels[index],
            reference[index],
        );
    }
}

fn sample_count() -> usize {
    let Some(value) = std::env::var_os("KARGUI_BENCH_SAMPLES") else { return DEFAULT_SAMPLES };
    value
        .to_str()
        .and_then(|text| text.parse().ok())
        .filter(|count| (1..=MAX_SAMPLES).contains(count))
        .unwrap_or_else(|| panic!("KARGUI_BENCH_SAMPLES must be an integer in 1..={MAX_SAMPLES}, got {value:?}"))
}

fn output_path(default_path: &str) -> PathBuf {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = crate_dir.parent().unwrap().parent().unwrap();
    match std::env::var_os("KARGUI_BENCH_OUTPUT") {
        Some(value) => {
            assert!(!value.is_empty(), "KARGUI_BENCH_OUTPUT must not be empty");
            root.join(value)
        }
        None => root.join(default_path),
    }
}

fn write_report(path: &Path, (width, height): (i32, i32), count: usize, scenarios: &[(&str, ScenarioReport)]) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let mut file = BufWriter::new(File::create(path)?);
    writeln!(
        file,
        r#"{{
  "schema_version": 1,
  "os": "{}",
  "arch": "{}",
  "text_backend": "{TEXT_BACKEND}",
  "debug_assertions": {},
  "viewport": {{"width": {width}, "height": {height}, "scale": {SCALE}}},
  "warmup_frames": {WARMUP},
  "samples": {count},
  "scenarios": {{"#,
        std::env::consts::OS,
        std::env::consts::ARCH,
        cfg!(debug_assertions),
    )?;
    for (i, (name, metrics)) in scenarios.iter().enumerate() {
        writeln!(file, "    \"{name}\": {{")?;
        for (j, (metric, (p50, p95))) in metrics.iter().enumerate() {
            let comma = if j + 1 == metrics.len() { "" } else { "," };
            writeln!(file, "      \"{metric}\": {{\"p50\": {p50}, \"p95\": {p95}}}{comma}")?;
        }
        let comma = if i + 1 == scenarios.len() { "" } else { "," };
        writeln!(file, "    }}{comma}")?;
    }
    writeln!(file, "  }}\n}}")?;
    file.flush()
}

fn run_comparison<const N: usize>(scenarios: [Scenario; N], viewport: (i32, i32), default_path: &str) {
    let count = sample_count();
    let path = output_path(default_path);
    let reports = scenarios.map(|scenario| {
        let mut samples = Samples::new(count);
        run_pass::<true>(scenario, viewport, count, &mut samples);
        run_pass::<false>(scenario, viewport, count, &mut samples);
        (scenario.name(), samples.report())
    });
    write_report(&path, viewport, count, &reports)
        .unwrap_or_else(|error| panic!("could not write frame benchmark report to {}: {error}", path.display()));
    println!("Frame benchmark report: {}", path.display());
}

#[test]
#[ignore = "writes a headless frame benchmark report"]
fn frame_workloads() {
    run_comparison(Scenario::ALL, (800, 480), "target/kargui-frame-bench.json");
}

#[test]
#[ignore = "compares scrolling the original and redesigned search screens"]
fn design_comparison() {
    use search_screen::{WINDOW_HEIGHT, WINDOW_WIDTH};
    run_comparison(Scenario::DESIGNS, (WINDOW_WIDTH, WINDOW_HEIGHT), "target/kargui-design-bench.json");
}

#[test]
fn percentiles_use_nearest_rank() {
    assert_eq!(percentiles(&mut [7]), (7, 7));
    assert_eq!(percentiles(&mut [50, 10, 40, 20, 30]), (30, 50));
    let mut twenty: [u64; 20] = std::array::from_fn(|index| (20 - index) as u64);
    assert_eq!(percentiles(&mut twenty), (10, 19));
}
