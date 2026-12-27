//! Minimal W3C WebDriver server for the WPT harness.
//!
//! Exposes the commands `wptrunner` needs to load a page, execute JavaScript,
//! and take a viewport screenshot. Backed by `BrowserChrome` via `mango_webdriver`.
//!
//! Start it with `headless --webdriver=<port>`.

use std::time::Duration;

use crate::browser::BrowserChrome;
use crate::chrome_ui::{HEADER_HEIGHT, STATUS_BAR_HEIGHT};

pub use mango_webdriver::*;

const PAGE_WIDTH: u32 = 800;
const PAGE_HEIGHT: u32 = 600;
const CONTENT_TOP: u32 = HEADER_HEIGHT as u32 + 1;

fn window_height() -> u32 {
    PAGE_HEIGHT + CONTENT_TOP + STATUS_BAR_HEIGHT as u32
}

pub struct BrowserChromeDriver {
    pub browser: Option<BrowserChrome>,
}

impl BrowserChromeDriver {
    pub fn new() -> Self {
        Self { browser: None }
    }
}

impl Default for BrowserChromeDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl WebDriverBrowser for BrowserChromeDriver {
    fn ensure(&mut self) {
        if self.browser.is_none() {
            self.browser = Some(BrowserChrome::new(PAGE_WIDTH, window_height()));
            self.tick(10);
        }
    }

    fn reset(&mut self) {
        self.browser = None;
        self.ensure();
    }

    fn navigate(&mut self, url: &str) {
        self.ensure();
        if let Some(browser) = self.browser.as_mut() {
            browser.navigate(url);
        }
    }

    fn wait_for_navigation(&mut self) {
        if let Some(browser) = self.browser.as_mut() {
            browser.wait_for_navigation();
        }
        self.settle_resources(200);
    }

    fn current_url(&self) -> String {
        self.browser
            .as_ref()
            .and_then(|b| b.active_tab().map(|t| t.url.clone()))
            .unwrap_or_else(|| "about:blank".to_string())
    }

    fn current_title(&self) -> String {
        self.browser
            .as_ref()
            .map(|b| b.page_title().to_string())
            .unwrap_or_default()
    }

    fn current_html(&self) -> String {
        self.browser
            .as_ref()
            .map(|b| b.current_html().to_string())
            .unwrap_or_default()
    }

    fn eval_js(&mut self, script: &str) -> Result<String, String> {
        self.ensure();
        let res = {
            let browser = self.browser.as_mut().ok_or("browser not initialised")?;
            browser.eval_js(script)
        };
        if let Some(browser) = self.browser.as_mut() {
            let _ = browser.tick_js();
            let _ = browser.flush_pending_layout();
        }
        res
    }

    fn window_handles(&self) -> Vec<String> {
        let count = self.browser.as_ref().map(|b| b.tabs.len()).unwrap_or(1);
        (0..count).map(|i| format!("window-{i}")).collect()
    }

    fn current_window_handle(&self) -> String {
        let idx = self.browser.as_ref().map(|b| b.active_tab_idx).unwrap_or(0);
        format!("window-{idx}")
    }

    fn new_window(&mut self) -> Result<String, String> {
        self.ensure();
        let handle = {
            let browser = self.browser.as_mut().ok_or("browser not initialised")?;
            browser.new_tab();
            format!("window-{}", browser.active_tab_idx)
        };
        Ok(handle)
    }

    fn switch_window(&mut self, handle: &str) -> Result<(), String> {
        self.ensure();
        let browser = self.browser.as_mut().ok_or("browser not initialised")?;
        let idx: usize = handle
            .trim_start_matches("window-")
            .parse()
            .map_err(|_| format!("invalid window handle: {handle}"))?;
        if idx >= browser.tabs.len() {
            return Err(format!("no such window: {handle}"));
        }
        browser.switch_tab(idx);
        Ok(())
    }

    fn close_current_window(&mut self) -> Result<Vec<String>, String> {
        self.ensure();
        let browser = self.browser.as_mut().ok_or("browser not initialised")?;
        browser.close_active_tab();
        Ok(self.window_handles())
    }

    fn screenshot(&mut self) -> Result<String, String> {
        self.ensure();
        self.settle_resources(500);
        let browser = self.browser.as_mut().ok_or("browser not initialised")?;
        let height = window_height();
        let display_list = browser.build_display_list((PAGE_WIDTH, height));
        let mut pixels = vec![0u32; (PAGE_WIDTH * height) as usize];
        pixels.fill(mango_core::Color::rgb(255, 255, 255).to_argb_u32());
        mango_render::painter::paint(&display_list, &mut pixels, PAGE_WIDTH, height);

        let mut image = image::RgbImage::new(PAGE_WIDTH, PAGE_HEIGHT);
        for y in 0..PAGE_HEIGHT {
            for x in 0..PAGE_WIDTH {
                let pixel = pixels[((y + CONTENT_TOP) * PAGE_WIDTH + x) as usize];
                image.put_pixel(
                    x,
                    y,
                    image::Rgb([
                        ((pixel >> 16) & 0xff) as u8,
                        ((pixel >> 8) & 0xff) as u8,
                        (pixel & 0xff) as u8,
                    ]),
                );
            }
        }

        let mut png = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png);
        image::ImageEncoder::write_image(
            encoder,
            image.as_raw(),
            PAGE_WIDTH,
            PAGE_HEIGHT,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|error| format!("PNG encode failed: {error}"))?;
        Ok(mango_net::websocket::base64_encode(&png))
    }

    fn tick(&mut self, turns: usize) {
        let Some(browser) = self.browser.as_mut() else {
            return;
        };
        for _ in 0..turns {
            let _ = browser.tick_js();
            let _ = browser.flush_pending_layout();
            let _ = browser.tick_animations(16.0);
            if browser.has_pending_image_fetches() {
                let _ = browser.drain_pending_images();
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let _ = browser.flush_pending_layout();
    }
}

impl BrowserChromeDriver {
    fn settle_resources(&mut self, max_wait_ms: u64) {
        let Some(browser) = self.browser.as_mut() else {
            return;
        };
        let deadline = std::time::Instant::now() + Duration::from_millis(max_wait_ms);
        let mut reloaded_image = false;
        while (browser.has_pending_image_fetches() || browser.has_pending_font_fetches())
            && std::time::Instant::now() < deadline
        {
            let mut progressed = false;
            if browser.has_pending_image_fetches() && browser.drain_pending_images() {
                reloaded_image = true;
                progressed = true;
            }
            if browser.flush_pending_layout() {
                progressed = true;
            }
            if !progressed {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        let _ = browser.tick_js();
        if reloaded_image {
            browser.relayout();
        } else {
            let _ = browser.flush_pending_layout();
        }
    }
}

pub fn run(port: u16) {
    mango_webdriver::run_server(port, BrowserChromeDriver::new());
}
