use mango_browser::browser::BrowserChrome;
use mango_render::image_cache_memory;
use std::time::{Duration, Instant};

#[cfg(not(target_env = "msvc"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn process_status_kb(field: &str) -> usize {
    #[cfg(target_os = "linux")]
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix(field)
                && let Some(value) = rest.split_whitespace().next()
                && let Ok(kb) = value.parse::<usize>()
            {
                return kb;
            }
        }
    }
    0
}

fn process_cpu_seconds() -> f64 {
    #[cfg(target_os = "linux")]
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat")
        && let Some((_, fields)) = stat.rsplit_once(')')
    {
        // /proc/<pid>/stat fields after comm start at field 3 (state).
        let fields: Vec<_> = fields.split_whitespace().collect();
        if fields.len() > 12
            && let (Ok(user), Ok(system)) = (fields[11].parse::<u64>(), fields[12].parse::<u64>())
        {
            let ticks_per_second = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64;
            return (user + system) as f64 / ticks_per_second;
        }
    }
    0.0
}

fn mb(kb: usize) -> f64 {
    kb as f64 / 1024.0
}

fn process_smaps_kb() -> String {
    #[cfg(target_os = "linux")]
    if let Ok(smaps) = std::fs::read_to_string("/proc/self/smaps_rollup") {
        let fields = [
            "Rss:",
            "Pss:",
            "Anonymous:",
            "Private_Clean:",
            "Private_Dirty:",
            "Swap:",
        ];
        return smaps
            .lines()
            .filter(|line| fields.iter().any(|field| line.starts_with(field)))
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ");
    }
    String::from("unavailable")
}

#[cfg(not(target_env = "msvc"))]
fn print_mimalloc_stats() {
    unsafe extern "C" {
        fn mi_stats_print(out: *mut std::ffi::c_void);
    }
    unsafe { mi_stats_print(std::ptr::null_mut()) };
}

#[test]
#[ignore = "live network and full-page rendering diagnostic"]
fn test_sequential_live_site_memory_cpu_and_scroll_churn() {
    let _ = env_logger::Builder::new()
        .filter_module("mango_browser::browser::animation", log::LevelFilter::Debug)
        .filter_module(
            "mango_browser::browser::render::layout",
            log::LevelFilter::Debug,
        )
        .filter_module("mango_layout", log::LevelFilter::Debug)
        .try_init();

    const SITES: [(&str, &str); 4] = [
        ("DuckDuckGo", "https://duckduckgo.com/"),
        ("Wikipedia", "https://en.wikipedia.org/wiki/Main_Page"),
        ("GitHub", "https://github.com/"),
        ("Linux Mint", "https://linuxmint.com/"),
    ];
    const EXERCISE_TIME: Duration = Duration::from_secs(6);

    println!("\n=== LIVE SITE CHURN DIAGNOSTIC: one BrowserChrome, sequential navigations ===");
    println!(
        "Initial RSS={:.1} MiB HWM={:.1} MiB CPU={:.2}s image_cache={:?}",
        mb(process_status_kb("VmRSS:")),
        mb(process_status_kb("VmHWM:")),
        process_cpu_seconds(),
        image_cache_memory(),
    );

    let mut browser = BrowserChrome::new(1280, 900);
    let mut pixels = vec![0u32; 1280 * 900];
    println!("Rayon global worker count={}", rayon::current_num_threads());

    let only_site = std::env::var("MANGO_DIAG_SITE").ok();
    for (site, url) in SITES
        .into_iter()
        .filter(|(site, _)| only_site.as_deref().is_none_or(|only| only == *site))
    {
        let start_rss = process_status_kb("VmRSS:");
        let start_cpu = process_cpu_seconds();
        let nav_start = Instant::now();
        browser.navigate(url);
        browser.wait_for_navigation();
        let nav_time = nav_start.elapsed();
        let nav_cpu = process_cpu_seconds() - start_cpu;
        let page_metrics = browser.page_debug_metrics();
        println!(
            "\n[{site}] NAV url={url} elapsed={:.2}s cpu={:.2}s rss={:.1} MiB (delta={:+.1}) HWM={:.1} MiB smaps=[{}] pending_images={} JS_heap={:.1} MiB JS_heap_stats={:?} page={page_metrics:?} status={}",
            nav_time.as_secs_f64(),
            nav_cpu,
            mb(process_status_kb("VmRSS:")),
            mb(process_status_kb("VmRSS:")) - mb(start_rss),
            mb(process_status_kb("VmHWM:")),
            process_smaps_kb(),
            browser.pending_image_fetch_count(),
            browser.js_runtime_heap_size() as f64 / (1024.0 * 1024.0),
            browser
                .js_runtime_heap_stats()
                .map(|bytes| bytes as f64 / (1024.0 * 1024.0)),
            browser.status_text(),
        );
        if site == "Wikipedia" || site == "GitHub" {
            eprintln!("\n[mimalloc stats after {site} navigation]");
            #[cfg(not(target_env = "msvc"))]
            print_mimalloc_stats();
        }

        let site_start = Instant::now();
        let site_cpu_start = process_cpu_seconds();
        let mut last_sample = site_start;
        let mut last_cpu = process_cpu_seconds();
        let mut tick = 0usize;
        let mut pending_after = browser.pending_image_fetch_count();
        let mut totals = [Duration::ZERO; 8];
        let mut maxes = [Duration::ZERO; 8];
        let mut webrender_fallback_frames = 0usize;

        while site_start.elapsed() < EXERCISE_TIME {
            let measure = |duration: Duration,
                           slot: usize,
                           totals: &mut [Duration; 8],
                           maxes: &mut [Duration; 8]| {
                totals[slot] += duration;
                maxes[slot] = maxes[slot].max(duration);
            };

            let t = Instant::now();
            let _ = browser.tick_navigation();
            measure(t.elapsed(), 0, &mut totals, &mut maxes);

            let t = Instant::now();
            let _ = browser.tick_animations(16.0);
            measure(t.elapsed(), 1, &mut totals, &mut maxes);

            let t = Instant::now();
            let _ = browser.tick_js();
            measure(t.elapsed(), 2, &mut totals, &mut maxes);

            let t = Instant::now();
            let _ = browser.flush_pending_layout();
            let _ = browser.tick_async_layout();
            measure(t.elapsed(), 3, &mut totals, &mut maxes);

            let t = Instant::now();
            let _ = browser.drain_pending_images();
            measure(t.elapsed(), 4, &mut totals, &mut maxes);
            pending_after = browser.pending_image_fetch_count();

            if tick.is_multiple_of(15) {
                if browser.scroll_y() + 900.0 >= browser.scrollable_height() {
                    browser.set_scroll_y_f64(0.0);
                } else {
                    browser.scroll_by(520.0);
                }
            }

            let t = Instant::now();
            let display_list = browser.build_display_list((1280, 900));
            measure(t.elapsed(), 5, &mut totals, &mut maxes);

            let t = Instant::now();
            let rendered = mango_render::render_with_webrender(&display_list, 1280, 900);
            measure(t.elapsed(), 6, &mut totals, &mut maxes);

            let t = Instant::now();
            if let Some(rendered) = rendered.filter(|frame| frame.len() == pixels.len()) {
                pixels.copy_from_slice(&rendered);
            } else {
                webrender_fallback_frames += 1;
                mango_render::paint(&display_list, &mut pixels, 1280, 900);
            }
            measure(t.elapsed(), 7, &mut totals, &mut maxes);

            tick += 1;
            if last_sample.elapsed() >= Duration::from_secs(1) {
                let wall = last_sample.elapsed().as_secs_f64();
                let cpu = process_cpu_seconds();
                let cpu_percent = ((cpu - last_cpu) / wall) * 100.0;
                let caches = image_cache_memory();
                println!(
                    "[{site} +{:>4.1}s] CPU={:>5.1}% RSS={:>7.1} MiB HWM={:>7.1} MiB img_cache={:.1} MiB (decoded {:.1}, scaled {:.1}, animated {:.1}) pending_images={} scroll={:.0}/{:.0} ticks={} ms(avg/max) nav={:.2}/{:.2} anim={:.2}/{:.2} js={:.2}/{:.2} layout={:.2}/{:.2} images={:.2}/{:.2} dl={:.2}/{:.2} webrender={:.2}/{:.2} copy_or_paint={:.2}/{:.2} fallback_frames={}",
                    site_start.elapsed().as_secs_f64(),
                    cpu_percent,
                    mb(process_status_kb("VmRSS:")),
                    mb(process_status_kb("VmHWM:")),
                    (caches.decoded_bytes + caches.scaled_bytes + caches.animated_bytes) as f64
                        / (1024.0 * 1024.0),
                    caches.decoded_bytes as f64 / (1024.0 * 1024.0),
                    caches.scaled_bytes as f64 / (1024.0 * 1024.0),
                    caches.animated_bytes as f64 / (1024.0 * 1024.0),
                    pending_after,
                    browser.scroll_y(),
                    browser.scrollable_height(),
                    tick,
                    totals[0].as_secs_f64() * 1000.0 / tick as f64,
                    maxes[0].as_secs_f64() * 1000.0,
                    totals[1].as_secs_f64() * 1000.0 / tick as f64,
                    maxes[1].as_secs_f64() * 1000.0,
                    totals[2].as_secs_f64() * 1000.0 / tick as f64,
                    maxes[2].as_secs_f64() * 1000.0,
                    totals[3].as_secs_f64() * 1000.0 / tick as f64,
                    maxes[3].as_secs_f64() * 1000.0,
                    totals[4].as_secs_f64() * 1000.0 / tick as f64,
                    maxes[4].as_secs_f64() * 1000.0,
                    totals[5].as_secs_f64() * 1000.0 / tick as f64,
                    maxes[5].as_secs_f64() * 1000.0,
                    totals[6].as_secs_f64() * 1000.0 / tick as f64,
                    maxes[6].as_secs_f64() * 1000.0,
                    totals[7].as_secs_f64() * 1000.0 / tick as f64,
                    maxes[7].as_secs_f64() * 1000.0,
                    webrender_fallback_frames,
                );
                last_sample = Instant::now();
                last_cpu = cpu;
            }
            std::thread::sleep(Duration::from_millis(16));
        }

        let end_rss = process_status_kb("VmRSS:");
        let end_cpu = process_cpu_seconds();
        let caches = image_cache_memory();
        let page_metrics = browser.page_debug_metrics();
        println!(
            "[{site}] DONE wall={:.2}s cpu={:.2}s avg_cpu={:.1}% rss={:.1} MiB (site delta={:+.1}) HWM={:.1} MiB smaps=[{}] pending_images={} image_cache={:.1} MiB JS_heap={:.1} MiB JS_heap_stats={:?} page={page_metrics:?}",
            site_start.elapsed().as_secs_f64(),
            end_cpu - site_cpu_start,
            (end_cpu - site_cpu_start) / site_start.elapsed().as_secs_f64() * 100.0,
            mb(end_rss),
            mb(end_rss) - mb(start_rss),
            mb(process_status_kb("VmHWM:")),
            process_smaps_kb(),
            pending_after,
            (caches.decoded_bytes + caches.scaled_bytes + caches.animated_bytes) as f64
                / (1024.0 * 1024.0),
            browser.js_runtime_heap_size() as f64 / (1024.0 * 1024.0),
            browser
                .js_runtime_heap_stats()
                .map(|bytes| bytes as f64 / (1024.0 * 1024.0)),
        );
    }
}
