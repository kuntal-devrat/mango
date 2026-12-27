# Mango — Servo-Guided Compatibility Roadmap & Baseline

This document establishes Mango's **expectation-ratchet baseline** and outlines a Servo-inspired, spec-first engineering roadmap tailored to Mango's lightweight architecture (**QuickJS / `rquickjs`**, optional **WebRender / `wgpu` / `mimalloc`**).

> **Principle:** Do *not* replay Servo's 2012–2015 commits chronologically (pre-1.0 Rust, discarded Layout 2013, heavy SpiderMonkey runtime). Study **Servo's current subsystem boundaries, Layout 2020+, and WPT ratchet discipline** while keeping Mango lean and dependency-light.

## 1. Verified Baseline (`v0.2.0+`)

### Unit Tests (24 workspace crates)

| Crate | Passed | Failed |
|---|---:|---:|
| `mango_layout` | 251 | 0 |
| `mango_css` | 182 | 0 |
| `mango_net` | 144 | 0 |
| `mango-browser` | 110 | 0 |
| `mango_js` | 76 | 0 |
| `mango_render` | 50 | 0 |
| `mango_html` | 49 | 0 |
| `mango_image` | 41 | 0 |
| `mango_text` | 39 | 0 |
| `mango_core` | 37 | 0 |
| `mango_chrome` | 25 | 0 |
| `mango_extensions` | 14 | 0 |
| `mango_navigation` | 12 | 0 |
| `mango_canvas` | 9 | 0 |
| `mango_devtools` | 9 | 0 |
| `mango_engine` | 8 | 0 |
| `mango_ipc` | 6 | 0 |
| `mango_compositor` | 4 | 0 |
| `mango_paint` | 4 | 0 |
| `mango_events` | 2 | 0 |
| `mango_webdriver` | 1 | 0 |
| **Total** | **1,073** | **0** |

### Integration & Spec Parity Suites

| Test Target | Passed | Failed |
|---|---:|---:|
| `layout_integration_tests` | 27 | 0 |
| `spec_parity_tests` | 24 | 0 |
| `js_integration_tests` | 18 | 0 |
| `net_security_parity_tests` | 13 | 0 |
| `site_isolation_and_workers_tests` | 12 | 0 |
| `dom_html5_standards_tests` | 9 | 0 |
| `css_layoutng_typography_tests` | 7 | 0 |
| `pwa_graphics` | 7 | 0 |
| `compositor_integration_tests` | 6 | 0 |
| `nested_browsing_contexts_test` | 4 | 0 |
| `deno_core_integration` (QuickJS smoke) | 3 | 0 |
| `cdp_integration_tests` | 2 | 0 |
| `react_spa` | 1 | 0 |
| **Total** | **133** | **0** |

## 2. Anti-Slop & Ratchet Rules (Every Future Commit)

1. **One spec section + one subsystem + one minimal test per commit.**
2. **Never edit a spec/WPT test to make CI pass.** Track expected failures explicitly and only ratchet numbers *up*.
3. **Delete before adding.** Prefer removing duplicate paths (e.g., stub CDP handlers, dead JS shims, redundant string parsers) over layering patches.
4. **No silent error swallowing** on security, parser, or protocol boundaries.
5. **Permanent CI gates:**
   - `LIBCLANG_PATH=... cargo clippy --workspace --lib -- -D warnings`
   - `LIBCLANG_PATH=... cargo check -p mango_platform --no-default-features`
   - `LIBCLANG_PATH=... cargo check -p mango-browser --no-default-features`

## 3. Servo-as-a-Teacher Mapping

| Mango Crate | Servo Reference | Next High-Value Cleanups |
|---|---|---|
| `mango_html` / `mango_events` | `html5ever`, `script/dom/event.rs` | Replace remaining rawtext/script regex scanners with tokenizer-driven states; enforce event dispatch-phase invariants in `mango_events`. |
| `mango_net` | `net/`, `url`, `cors`, `csp` | Unify HTTP/1.1 & HTTP/2 header maps (preserve multi-value `Set-Cookie`); wire per-document `Fetch` mode/credentials and `Vary` request-header matching. |
| `mango_js` | `script/dom/` (thin bindings over Rust) | Replace remaining `execute_script` string-eval callbacks in `runtime/events.rs` with typed JS function calls; move `innerHTML` parsing context handling and `_rewriteSubframeScript` out of JS regexes into Rust. |
| `mango_css` | `style/` (Stylo) | Separate inherited vs reset `ComputedStyle` fields cleanly; enforce `@font-face` `unicode-range` filtering in `mango_text`; finish remaining `to_px_with_viewport` / `cq*` unit audits in `length.rs`. |
| `mango_layout` | `layout_2020/` | Keep strict separation between *containing block* and *viewport*; convert `LayoutBox` reftests for `css-flexbox`, `css-grid`, `css-position`, and `css-table`; remove full `LayoutBox` cloning in compositor paths. |
| `mango_paint` / `mango_render` | `webrender_api` display list | Build on explicit `src_width`/`src_height` in `DisplayCommand::DrawImage` to eliminate remaining parity gaps between `painter::paint` and `webrender` (filters, clip-paths, styled borders, blend modes). |
| `mango_devtools` / `mango_cdp` | `devtools/` | Consolidate stub CDP commands in `mango_devtools` onto `mango_cdp`; add CDP event emission (`Runtime.consoleAPICalled`, `Page.loadEventFired`). |

## 4. Real-World Compatibility Crawl Targets

Validate incrementally via the `headless` binary and turn each failure into a minimal local regression test:

1. **Tier 1 (Local Fixtures):** `tests/fixtures/perf/static.html`, `cards.html`, `skeleton.html`
2. **Tier 2 (Text & Layout Heavy):** static documentation pages, Wikipedia articles, Hacker News
3. **Tier 3 (SVG, Flex/Grid, Forms):** GitHub repo/issue pages, MDN reference pages
4. **Tier 4 (JS-Heavy SPAs):** small React/Vite apps exercising `fetch`, `History`, `ResizeObserver`, `MutationObserver`, `MessageChannel`, and Web Workers
