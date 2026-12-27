//! Deterministic performance and allocation harness.
//!
//! Every performance change must be justified with numbers from this binary:
//!
//! ```text
//! cargo run -p mango_bench --release -- tests/fixtures/perf/cards.html --iters 10
//! cargo run -p mango_bench --release -- --gen tests/fixtures/perf
//! cargo run -p mango_bench --release -- <page.html> --save baseline.tsv
//! cargo run -p mango_bench --release -- <page.html> --gate baseline.tsv
//! ```
//!
//! The allocator wrapper counts allocations and requested bytes so memory churn
//! is treated as a first-class regression, not an afterthought.

#[cfg(target_env = "msvc")]
use std::alloc::System;
use std::alloc::{GlobalAlloc, Layout};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use mango_browser::browser::BrowserChrome;

struct Counting;

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

/// Allocation-size buckets, grouped so the dominant object type is obvious from
/// the histogram (e.g. a 1.6 KiB bucket is a `ComputedStyle`, 16 B a small Vec).
const BUCKETS: [usize; 20] = [
    1,
    2,
    4,
    8,
    12,
    16,
    24,
    32,
    48,
    64,
    96,
    128,
    256,
    512,
    1024,
    2048,
    4096,
    8192,
    16384,
    usize::MAX,
];
static HIST: [AtomicU64; 20] = [const { AtomicU64::new(0) }; 20];
static HIST_ON: AtomicU64 = AtomicU64::new(0);

fn bucket_index(size: usize) -> Option<usize> {
    BUCKETS.iter().position(|limit| size <= *limit)
}

macro_rules! record {
    ($size:expr) => {{
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add($size as u64, Ordering::Relaxed);
        if HIST_ON.load(Ordering::Relaxed) == 1
            && let Some(index) = bucket_index($size)
        {
            HIST[index].fetch_add(1, Ordering::Relaxed);
        }
    }};
}

fn print_histogram(label: &str) {
    let mut parts = Vec::new();
    for (index, count) in HIST.iter().enumerate() {
        let count = count.load(Ordering::Relaxed);
        if count > 0 {
            let limit = BUCKETS[index];
            let name = if limit == usize::MAX {
                ">16K".to_string()
            } else {
                format!("<={limit}B")
            };
            parts.push(format!("{name}:{count}"));
        }
    }
    println!("allocation sizes during {label}: {}", parts.join("  "));
}

fn reset_histogram() {
    for slot in HIST.iter() {
        slot.store(0, Ordering::Relaxed);
    }
}

#[cfg(not(target_env = "msvc"))]
const BACKEND: mimalloc::MiMalloc = mimalloc::MiMalloc;
#[cfg(target_env = "msvc")]
const BACKEND: System = System;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record!(layout.size());
        unsafe { BACKEND.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record!(layout.size());
        unsafe { BACKEND.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record!(new_size);
        unsafe { BACKEND.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { BACKEND.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn snapshot() -> (u64, u64) {
    (
        ALLOCS.load(Ordering::Relaxed),
        BYTES.load(Ordering::Relaxed),
    )
}

/// Result of one benchmark: fastest sample, mean, and mean allocation churn.
///
/// The fastest sample is the headline number: it is the least polluted by
/// background activity on a developer machine. The mean is kept because a
/// change that improves the best case while worsening the average is not a win.
#[derive(Clone)]
struct Sample {
    name: &'static str,
    min_ms: f64,
    avg_ms: f64,
    allocs: u64,
    kib: u64,
}

fn bench<F: FnMut()>(name: &'static str, iters: usize, mut op: F) -> Sample {
    let iters = iters.max(1);
    // One untimed warm-up keeps first-run page faults and lazy initialisation
    // out of the measurement without hiding steady-state allocation churn.
    op();

    let mut min_ms = f64::MAX;
    let mut total_ms = 0.0;
    let mut allocs = 0u64;
    let mut bytes = 0u64;
    for _ in 0..iters {
        let (allocs_before, bytes_before) = snapshot();
        let started = Instant::now();
        op();
        let elapsed = started.elapsed();
        let (allocs_after, bytes_after) = snapshot();

        let ms = elapsed.as_secs_f64() * 1_000.0;
        min_ms = min_ms.min(ms);
        total_ms += ms;
        allocs += allocs_after - allocs_before;
        bytes += bytes_after - bytes_before;
    }

    Sample {
        name,
        min_ms,
        avg_ms: total_ms / iters as f64,
        allocs: allocs / iters as u64,
        kib: bytes / iters as u64 / 1024,
    }
}

fn print_table(samples: &[Sample]) {
    println!(
        "\n{:<16} {:>10} {:>10} {:>12} {:>12}",
        "phase", "min", "avg", "allocs/op", "KiB/op"
    );
    println!("{}", "-".repeat(64));
    for s in samples {
        println!(
            "{:<16} {:>9.3}ms {:>9.3}ms {:>12} {:>12}",
            s.name, s.min_ms, s.avg_ms, s.allocs, s.kib
        );
    }
    println!();
}

fn save(path: &str, samples: &[Sample]) -> std::io::Result<()> {
    let mut out = String::from("# metric\tmin_ms\tavg_ms\tallocs\tkib\n");
    for s in samples {
        out.push_str(&format!(
            "{}\t{:.4}\t{:.4}\t{}\t{}\n",
            s.name, s.min_ms, s.avg_ms, s.allocs, s.kib
        ));
    }
    std::fs::write(path, out)
}

fn load_baseline(path: &str) -> std::io::Result<Vec<(String, f64, f64)>> {
    let text = std::fs::read_to_string(path)?;
    Ok(text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let mut parts = l.split('\t');
            let name = parts.next()?.to_string();
            let min_ms = parts.next()?.parse().ok()?;
            let avg_ms = parts.next()?.parse().ok()?;
            Some((name, min_ms, avg_ms))
        })
        .collect())
}

/// Fails when a metric regressed by more than 10% against the saved baseline.
fn gate(path: &str, samples: &[Sample]) -> bool {
    let baseline = match load_baseline(path) {
        Ok(b) => b,
        Err(err) => {
            eprintln!("cannot read baseline {path}: {err}");
            return false;
        }
    };
    let mut ok = true;
    for sample in samples {
        let Some((_, min_ms, avg_ms)) = baseline.iter().find(|(n, _, _)| n == sample.name) else {
            eprintln!("gate: no baseline recorded for {}", sample.name);
            continue;
        };
        for (label, now, before) in [
            ("min", sample.min_ms, *min_ms),
            ("avg", sample.avg_ms, *avg_ms),
        ] {
            if before > 0.0 && now > before * 1.10 {
                eprintln!(
                    "gate: {} {label} regressed {before:.3}ms -> {now:.3}ms ({:+.1}%)",
                    sample.name,
                    (now / before - 1.0) * 100.0
                );
                ok = false;
            }
        }
    }
    ok
}

fn cards_page(rows: usize, unique_classes: bool) -> String {
    let mut css = String::from(
        "body{font-family:sans-serif;margin:0}\
         .row{display:flex;gap:8px;padding:4px}\
         .card{flex:1;border:1px solid #ccc;border-radius:6px;padding:8px;color:#333}\
         .t{font-weight:bold;font-size:16px}\
         .d{font-size:13px;color:#666}",
    );
    if unique_classes {
        for i in 0..rows * 3 {
            css.push_str(&format!(
                ".c{i}{{color:#{:02x}{:02x}{:02x};margin:{}px}}",
                i % 256,
                (i * 7) % 256,
                (i * 13) % 256,
                i % 5
            ));
        }
    }
    let mut html =
        format!("<!DOCTYPE html><html><head><meta charset=utf-8><style>{css}</style></head><body>");
    for row in 0..rows {
        let class = if unique_classes {
            format!("row c{}", (row * 3) % (rows * 3))
        } else {
            "row".to_string()
        };
        html.push_str(&format!("<div class=\"{class}\">"));
        for col in 0..3 {
            html.push_str(&format!(
                "<div class=\"card\"><div class=\"t\">Card {row}.{col}</div>\
                 <div class=\"d\">Some descriptive words for the body copy</div></div>"
            ));
        }
        html.push_str("</div>");
    }
    html.push_str("</body></html>");
    html
}

fn skeleton_page(rows: usize) -> String {
    let base = cards_page(rows, true);
    // A shimmer driven by background-position: the animation pattern used by
    // essentially every skeleton loader, and the one that used to relayout.
    let extra = "<style>@keyframes shimmer{0%{background-position:-200px 0}\
                 100%{background-position:200px 0}}\
                 .sk{height:24px;background-image:linear-gradient(90deg,#eee,#ddd,#eee);\
                 background-size:400px 100%;background-repeat:no-repeat;\
                 animation:shimmer 1.2s linear infinite}</style>";
    base.replace(
        "</body>",
        &format!("{extra}<div class=\"sk\"></div></body>"),
    )
}

fn generate_corpus(dir: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(format!("{dir}/cards.html"), cards_page(1400, true))?;
    std::fs::write(format!("{dir}/static.html"), cards_page(800, false))?;
    std::fs::write(format!("{dir}/skeleton.html"), skeleton_page(1400))?;
    println!("wrote corpus to {dir}");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("mango_bench <page.html> [--iters N] [--save file] [--gate file]");
        println!("mango_bench --gen <dir>");
        return;
    }
    if let Some(idx) = args.iter().position(|a| a == "--gen") {
        let dir = args
            .get(idx + 1)
            .map(String::as_str)
            .unwrap_or("tests/fixtures/perf");
        if let Err(err) = generate_corpus(dir) {
            eprintln!("failed to generate corpus: {err}");
            std::process::exit(1);
        }
        return;
    }

    let mut page: Option<String> = None;
    let mut skip_next = false;
    for a in &args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if a == "--iters" || a == "--baseline" || a == "--save" {
            skip_next = true;
            continue;
        }
        if !a.starts_with("--") {
            page = Some(a.clone());
            break;
        }
    }
    let page = page.unwrap_or_else(|| "tests/fixtures/perf/cards.html".to_string());
    let value_of = |flag: &str| -> Option<String> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let iters: usize = value_of("--iters")
        .and_then(|v| v.parse().ok())
        .unwrap_or(8)
        .max(1);

    let html = match std::fs::read_to_string(&page) {
        Ok(html) => html,
        Err(err) => {
            eprintln!("cannot read {page}: {err}");
            std::process::exit(1);
        }
    };
    let url = "https://bench.invalid/".to_string();
    let mut browser = BrowserChrome::new(1280, 900);

    let mut samples = Vec::new();

    let mut run_load = || {
        browser.load_html(html.clone(), url.clone());
    };
    samples.push(bench("load", iters, &mut run_load));

    if args.iter().any(|a| a == "--hist") {
        HIST_ON.store(1, Ordering::Relaxed);
        reset_histogram();
        browser.relayout();
        HIST_ON.store(0, Ordering::Relaxed);
        print_histogram("one relayout");
    }

    samples.push(bench("relayout", iters, || browser.relayout()));

    // Profile a single display-list build when asked: this is the per-frame cost
    // of animations and scrolling, so its allocation shape matters most.
    if args.iter().any(|a| a == "--hist") {
        HIST_ON.store(1, Ordering::Relaxed);
        reset_histogram();
        let _ = browser.build_display_list((1280, 900));
        HIST_ON.store(0, Ordering::Relaxed);
        print_histogram("one display-list build");
    }

    samples.push(bench("display_list", iters, || {
        let _ = browser.build_display_list((1280, 900));
    }));
    samples.push(bench("anim_tick", 60, || {
        browser.tick_animations(16.0);
    }));
    samples.push(bench("scroll", 60, || {
        browser.set_scroll_y(0.0);
    }));

    print_table(&samples);

    if let Some(path) = value_of("--save") {
        if let Err(err) = save(&path, &samples) {
            eprintln!("cannot write baseline {path}: {err}");
            std::process::exit(1);
        }
        println!("baseline written to {path}");
    }
    if let Some(path) = value_of("--gate") {
        if gate(&path, &samples) {
            println!("gate: ok");
        } else {
            eprintln!("gate: FAILED");
            std::process::exit(1);
        }
    }

    // Keep the last page alive long enough that teardown does not distort the
    // reported numbers when the process exits immediately after the table.
    std::hint::black_box(Duration::from_micros(1));
    std::hint::black_box(&browser);
}
