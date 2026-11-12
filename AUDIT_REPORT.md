# Mango engine — full audit and WPT standing

Date: 2026-11-11
Branch: `feat/acid3-100-and-web-platform-apis`
Scope: 11 workspace crates (~200k LOC), the browser binary (~30k LOC), 25 integration
test binaries, and the official WPT adapter (`tools/wpt/`).

Method: crate roots, module inventories, the complete WPT infrastructure and the
largest/hottest modules were read directly; the remaining code was audited with
`cargo check --workspace --all-targets`, `cargo fmt --check`, symbol/usage searches,
dead-code and panic scans, and dependency-usage counts. Findings below cite the
file and line where the evidence lives.

---

## 1. Executive summary

Mango is a real, surprisingly broad rendering prototype: HTML parsing, CSS cascade,
block/inline/flex/grid/table layout, software painting, a V8 DOM, networking, and a
desktop chrome all exist and render real sites. It is **not yet a browser engine with
a trustworthy conformance signal**, for three structural reasons:

1. **The WPT layer was measuring itself, not the platform.** Five competing runners,
   local Acid3/DuckDuckGo fixtures, generated expectation baselines, a non-spec
   fuzzy tolerance, reference files discovered as tests, and hard-coded "100%"
   gates made the published numbers unverifiable.
2. **Several headline subsystems are decorative.** HTTP/2 frames are built and
   thrown away before a real HTTP/1.1 request; "site isolation" never creates an
   OS process; the IPC "shared memory" is a heap buffer; `mango_engine::Engine`
   is never constructed; WebRender/Taffy/rustybuzz/lightningcss are present but
   mostly bypassed by parallel hand-written implementations.
3. **The repository does not enforce its own quality gates.** The working tree did
   not compile when this audit began (`TabWebContents` fields and two borrow
   errors), `cargo fmt --check` reports diffs, six source files exceed the CI's
   1000-line limit, and `.cargo/config.toml` hard-codes one developer's sccache
   path, so CI cannot reproduce a local build.

The WPT layer has been replaced with the official upstream `wptrunner` harness,
which fetches tests directly from GitHub. Its first honest scorecard is in §5.
The engine passes a meaningful slice of DOM and CSS, but the run is a regression
signal, not a browser-parity claim.

---

## 2. What was changed (WPT consolidation)

Removed:

| Removed | Why |
|---|---|
| `src/bin/wpt_runner.rs`, `tests/wpt/` (3,936 tracked files) | Local custom runner and the 19 MB vendored WPT snapshot; replaced by upstream `wptrunner` |
| `tests/wpt_official_runner.rs` | Second runner with hard-coded 100% gates and category floors |
| `tests/wpt_css_reftests_runner.rs` | Third runner duplicating reftest execution |
| `tests/wpt_acid3_runner.rs` | Local Acid3 suite, not upstream WPT |
| `tests/wpt/acid3/`, `tests/wpt/acid3_metadata.rs` | Local fixture and metadata |
| `tests/duckduckgo_wpt_profile.rs`, `tests/wpt/duckduckgo/` | Local DuckDuckGo profile |
| `tests/wpt/runner.rs` | Legacy duplicate harness |
| `tests/wpt/server.rs` | Local test server used only by the local Acid3 harness |
| `tests/wpt/isolation.rs` | Isolation helper tied to the deleted test runner |
| `tests/wpt/expectations.rs`, `tests/wpt/expectations/` (94 JSON files, 1.3 MB) | Generated baselines encoding the old harness's failures; `--check-expectations` was a no-op for most suites |
| `tests/wpt/testharness.js` | Byte-identical duplicate of `upstream/resources/testharness.js` |

`tests/m1_stress_tests.rs` now keeps only the JavaScript robustness tests; the
local-server and Acid3 tests were deleted with their fixtures.

The single runner is now the official `wptrunner`, driven through
`tools/wpt/run_wpt.sh`:

```bash
./tools/wpt/run_wpt.sh dom/nodes/Node-contains.html   # one file
./tools/wpt/run_wpt.sh dom/nodes                     # one directory
WPT_PROCESSES=4 ./tools/wpt/run_wpt.sh               # whole upstream suite
```

The script clones `web-platform-tests/wpt` from GitHub (never a vendored
snapshot), copies the Mango product adapter into that checkout, registers
`mango` in `BUILTIN_PRODUCTS`, installs the `web-platform.test` hosts entries,
and runs `./wpt run mango`. Upstream discovery, `wptserve`, manifests, metadata,
test types, expectations and JSON reporting are unchanged.

Mango supplies a WebDriver endpoint (`headless --webdriver=PORT`) and three
executors. Because Mango does not yet implement multiple WebDriver windows or
iframes, the executors navigate the page directly, poll
testharness's `__wptrunner_message_queue`, and compare reftest screenshots.
This is a product adapter around the real harness, not a replacement for it.

A real bug was found and fixed while doing this: the `headless` binary had no
WebDriver mode, so no upstream product could drive it. `src/webdriver.rs` now
implements sessions, navigation, script execution, screenshots and the window
endpoints used by wptrunner. The working tree was also repaired previously
(`TabWebContents` initializers and two borrow errors).

---

## 3. Current architecture (as built, not as documented)

| Crate | LOC | What it actually is |
|---|---:|---|
| `mango_core` | 4,338 | Arena, atoms, color, geometry. Clean; `#![forbid(unsafe_code)]`. |
| `mango_html` | 4,680 | DOM + incremental parser; **tree building is `html5ever`**, not a hand-written WHATWG tree builder. |
| `mango_css` | 39,194 | Custom tokenizer/parser/cascade/selectors; `selectors` crate for matching; `lightningcss` only for colors and a few value types. |
| `mango_layout` | 47,101 | Three layout stacks: custom block/inline/table (15k), custom flex+grid (8.4k), and Taffy adapter (2.5k). |
| `mango_render` | 20,980 | Custom painter + tiny-skia + resvg/usvg + WebRender + wgpu-backed platform surface. |
| `mango_js` | 14,866 | V8 via `deno_core`, DOM bindings, event loop, workers, storage, canvas. |
| `mango_net` | 14,987 | `ureq` transport plus hand-written HTTP/2, HPACK, QPACK, QUIC, WebSocket, URL, cookies, CSP/CORS. |
| `mango_engine` | 1,042 | `Engine` facade + `site_isolation`; `Engine` is never used by the browser. |
| `mango_events` | 1,205 | W3C dispatcher used only by `mango_engine`, which is itself unused. |
| `mango_ipc` | 744 | Framing/channels plus a `ShmRingBuffer` that is a heap allocation, not shared memory. |
| `mango_platform` | 1,640 | winit/softbuffer/wgpu window and GPU compositor. |
| `mango-browser` | 29,932 | UI chrome, tabs, navigation actor, renderer actor, CDP, devtools, extensions. |

The dependency direction is mostly sane (`core ← html/css ← layout ← render ←
browser`), but the intended facade (`mango_engine`) is bypassed: `src/tab.rs:36`
declares `engine: Option<mango_engine::Engine>` and every initializer sets
`engine: None` (`src/browser/tabs.rs:75`, `src/browser/navigation/lifecycle.rs:145,207`).
The browser talks to layout/render directly, so the orchestration crate is dead
weight and `mango_events` has no live consumer.

---

## 4. Findings

### P0 — correctness and trust

1. **HTTP/2 is not implemented; it is simulated.**
   `crates/mango_net/src/http/client.rs:328-352` acquires an HTTP/2 session,
   builds pseudo-headers, calls `send_request_with_priority`, schedules frames
   and closes the stream — then discards all of it and performs the actual
   request through `ureq` HTTP/1.1. `HttpResponse.version` is set to `Http2`
   whenever the origin is in the Alt-Svc pool (`client.rs:302`), so callers are
   told HTTP/2 was used when it was not. HPACK/QPACK/QUIC (`652+458+501` lines)
   are not on the request path.

2. **Site isolation and sandboxing are theatre.**
   `crates/mango_engine/src/site_isolation.rs` claims Chromium-style OOPIF and
   OS-process sandboxing, but `get_or_create_process` returns a *dummy* endpoint
   (`site_isolation.rs:206`) and no `Command`, `fork`, namespace, seccomp or
   process is ever created. `src/renderer_actor/mod.rs` spawns a thread, not a
   process. `SandboxPolicy` is a data struct with no enforcement. This is the
   most dangerous kind of slop: a security claim with no mechanism behind it.

3. **The IPC “shared memory” ring buffer is unsound as advertised.**
   `crates/mango_ipc/src/shm.rs:33` stores `Box<[UnsafeCell<u8>]>` — private
   process memory, not `mmap`/shared memory. It assumes a single reader and
   single writer, advances `read_pos` with `Release`, and `available_read`
   uses `saturating_sub`, so a wrapped writer silently loses data instead of
   reporting overrun. `ShmRingBuffer` is never used outside its own module.

4. **Malformed input panics in production paths.**
   `crates/mango_net/src/url.rs` contains 27 `unwrap`/`expect` calls in a
   489-line hand-written URL parser; `crates/mango_events/src/lib.rs` has 20,
   `crates/mango_net/src/pipeline.rs` 15, `src/browser/navigation/resources.rs`
   15. A browser must treat URL/DOM/event input as hostile; these should be
   `Result` paths, not panics. The `url` crate is already a declared dependency
   of `mango_net` (`crates/mango_net/Cargo.toml:16`) but is not used by the
   parser.

5. **Reftest reference selection can compare the wrong file.**
   `tests/wpt/reftest_engine.rs:44` treats `rel=mismatch` exactly like
   `rel=match` (no inversion), supports only one reference, and falls back to
   shared `css/reference/` directories by filename. That can silently pair a
   test with an unrelated reference and inflate or deflate the result.

### P1 — architecture and duplication

6. **Three layout engines coexist.** `flex_flow` (5,341), `grid_flow` (3,078)
   and `taffy_adapter` (2,508) all implement flex/grid; `block_flow` (5,840)
   and `inline_flow` (5,470) are separate flows. Taffy is called through
   `compute_taffy_*` but the custom paths are still live. This is the main
   source of layout divergence and double maintenance.

7. **Two and a half renderers.** The software painter (`painter/`) is the
   primary path; WebRender is wired as a fallback in
   `crates/mango_platform/src/window.rs:207,226` and `src/bin/headless.rs:512`;
   resvg/usvg handle SVG; tiny-skia is also linked. `webrender`, `swgl`,
   `gleam`, `euclid` add a large dependency/build surface for a fallback that
   is not exercised by the browser's main frame path.

8. **The CSS engine parallels existing crates.** 39k lines of custom parsing
   and computed-style code, while `lightningcss` is used in five places and
   `cssparser` in twenty. Color parsing is delegated to lightningcss
   (`values/color/parse.rs:1`) but most declarations, shorthands, media
   queries, layers, scopes and nesting are hand-written. This is where most
   CSS bugs and most maintenance cost live.

9. **Complex-script shaping is duplicated.** `mango_render/src/font/shaping.rs`
   is a 756-line OpenType engine that already calls `rustybuzz`
   (`shaping.rs:594`), while `mango_layout/src/shaping.rs` re-exports it and
   the README advertises “canonical pure-Rust complex script shaping” as a
   Mango feature. Rustybuzz is the actual shaper; the custom Arabic/Devanagari/
   Thai helpers are extra heuristics around it.

10. **Global thread-local state in CSS/layout.** Twelve `thread_local!` blocks
    (`mango_css/src/selectors/types.rs:9`, `cascade/media.rs:96`,
    `values/length.rs:156`, `mango_layout/src/block_flow/anchor.rs:5`,
    `taffy_adapter/layout.rs:23`, …) plus public `set_current_*` functions
    (`set_current_viewport`, `set_current_document_base_dir`,
    `set_current_scope_root`, `set_current_host_element`) make style resolution
    implicitly contextual. It works on one thread but blocks clean parallelism,
    nested documents, and deterministic tests.

11. **Hot-path full-document clones.** `BrowserChrome::active_document()`
    deep-clones the DOM and is called from form input, mouse clicks, focus,
    scrolling, downloads and anchors (`src/browser/forms.rs:39`,
    `input/forms.rs:372,454,479`, `input/mouse_click.rs:556`, …).
    `mango_engine` also clones the arena document on every sync
    (`Engine::sync_from_shared_document`). The DOM is an arena; cloning it per
    event is an avoidable O(document) cost.

12. **`fmt` and file-size gates are red.** `cargo fmt --all -- --check` reports
    diffs (e.g. `mango_css/src/animation/engine.rs:554`,
    `animation/tests.rs:360`). Six files exceed the CI's 1000-line rule:
    `core/arena.rs` 1,314; `layout/taffy_adapter/layout.rs` 1,281;
    `events/lib.rs` 1,205; `css/computed/style.rs` 1,161;
    `browser/render/chrome.rs` 1,104; `platform/gpu.rs` 1,023.
    The README claims an 800-line limit.

13. **The build is not portable.** `.cargo/config.toml:2` sets
    `rustc-wrapper = "/home/pika/.cargo/bin/sccache"`. Any other machine or CI
    runner without that exact path fails to compile. Use an env var or remove
    the wrapper.

### P2 — slop, dead code, hygiene

14. **`mango_engine::Engine` and `mango_events` are dead subsystems** (see §3).
15. **Unused or near-unused dependencies:** `euclid` has 0 references; `gleam`
    1; `self_cell` 1; `bytes` 1; `bitflags` 1; `regex` 2; `swgl` 2; `wuff` 2;
    `lightningcss` 5; `im` 8. Each is a maintenance and build-time cost.
16. **51 untracked files at repo root**, overwhelmingly benchmark screenshots
    (`cr_*.png`, `rust_*.png`, `top_900_diff.png`, `screenshot.png`, …) plus a
    scratch `rust_index.html`. They are not source, not referenced by the app,
    and make `git status` unusable.
17. ~~The vendored WPT snapshot had no provenance or licence.~~ Resolved: the
    snapshot and custom runner were deleted; WPT is cloned from GitHub at run
    time, so provenance is the checkout's own git commit.
18. **Test suite shape.** 25 integration binaries / 9.6k lines, many named
    `*_parity` but asserting against values produced by the same code; 10 tests
    are `#[ignore]`d (live network/benchmarks); no fuzz targets; the CI
    modularity check is already violated.
19. **Documentation overclaims.** `mango_html` says “WHATWG tokenizer and tree
    builder” but delegates tree building to `html5ever`; `site_isolation`
    says “conforms to Chromium”; the README advertises measured WPT percentages
    from the removed runners.

---

## 5. WPT standing (official harness)

Command: `.wpt/wpt run mango <suite> --binary target/release/headless
--headless --processes 4 --no-fail-on-unexpected --log-wptreport <file>`.

| Suite | Files | Fully passing | Timeouts | Subtests | Subtest pass | Time |
|---|---:|---:|---:|---:|---:|---:|
| `dom/nodes` | 413 | 264 (63.9%) | 57 | 12,346 | 12,148 (98.4%) | 478 s |
| `css/css-color` | 383 | 258 (67.4%) | 1 | 12,750 | 5,153 (40.4%) | 95 s |

A file counts as passing only if every subtest passes. wptrunner's `OK` status
means the harness completed; 87 DOM files and 56 CSS files were `OK` but had
failing subtests. Under its expectation matching, 269 DOM and 258 CSS files
"ran as expected" (the 5-file difference is metadata-marked expected failures).

The full upstream tree is **71,700 test files** (40,219 testharness, 29,369
reftest, 2,112 crashtest). At the measured throughput a complete run takes
several hours; it was not completed in this session. The two suites above are
the complete measured sample, run from a fresh shallow clone of
`web-platform-tests/wpt` at commit `76f5455a0a266f098dd8bd888a8a84b0cad0350d`
(2026-11-10). `dom/nodes` skipped 5 files.

`css/css-color` separates cleanly: 246 reftests passed and 68 failed; of 68
testharness files, 12 fully passed and 56 had failing subtests; 1 timed out.
Its subtest rate is dominated by CSS Color 4 parsing (`color-computed-relative-color`
1,187 failures, `color-computed-color-mix-function` 983, `color-computed-hsl`
853, `color-computed-none` 678). `dom/nodes` is strong on subtests but loses
57 files to timeouts, mostly XML/SVG/XHTML documents (testharness completion is
never signalled) and `moveBefore()`/animation tests.

Honest reading: 98.4% of DOM subtests and 67.4% of CSS Color files fully pass;
that is a useful regression signal, not a browser-parity claim. DOM is strong
on the parts that run; CSS Color 4 computed values and non-HTML document
scripting are the weak areas. Because a testharness file can be `OK` with
failing subtests, only fully passing files are counted here.

What to fix, in order:

1. XML/SVG/XHTML testharness execution and the `moveBefore()`/transition hangs
   (58 timeouts across the two suites).
2. CSS Color 4 computed values: relative color, `color-mix()`, `none`,
   powerless components, and color-space conversion.
3. Document URL/base semantics for `about:blank`, `createHTMLDocument()`,
   clones, `<base>`, `srcdoc` and `adoptNode()`.
4. Selector case-insensitivity for attribute names and `:host` in shadow DOM.
5. MutationObserver ordering/notifications and custom-element reaction order.
6. Live collection own-properties and tamper-resistant `NodeList.length`.
7. Synchronous `CSSStyleSheet` creation for inserted `<link>` elements.

---

## 6. Prioritised roadmap

**P0 — make the signal true (1–2 weeks)**
1. ~~Run WPT through the real `wptrunner` protocol.~~ Done: upstream harness,
   direct GitHub checkout, WebDriver product adapter. Next: XML/SVG/XHTML
   execution, `moveBefore()` hangs, `testdriver.js`, and multi-window tests.
2. Delete the fake HTTP/2 and site-isolation claims, or implement them
   (`h2`/`quinn`, real OS processes + sandbox). Do not leave a `SandboxPolicy`
   that nothing enforces.
3. Replace panics in `url.rs`, `events`, `pipeline/resources` with `Result`.
4. Make CI portable: remove the absolute sccache wrapper; make fmt/clippy/
   modularity green or change the rules.

**P1 — one implementation per subsystem (4–8 weeks)**
5. Pick one flex/grid engine (Taffy) and delete or quarantine the duplicate
   custom paths; keep custom block/inline flow where Taffy does not fit.
6. Pick one paint path (software painter or WebRender) and remove the other
   from the hot path; drop `euclid`/`gleam`/`swgl` if WebRender goes.
7. Replace the hand-written URL/cookie/WebSocket/date/MIME parsers with
   `url`, `cookie`, `tungstenite`, `httpdate`, `mime`.
8. Remove global `set_current_*` state in favour of an explicit `StyleContext`.
9. Stop deep-cloning `Document` in UI event paths; pass a borrowed view or
   `Rc<RefCell<Document>>`.

**P2 — maintainability**
10. Split the six >1000-line files; restore the documented 800-line limit.
11. Delete `mango_engine`/`mango_events` or make the browser use them.
12. Add fuzz targets for HTML/CSS/URL and a WPT regression floor per category
    driven by `target/wpt_results.json`, not hard-coded percentages.
13. Move benchmark screenshots out of the repository root; add WPT upstream
    commit + licence metadata.

---

## 7. Verification performed

- `cargo check --workspace --all-targets` — passes.
- `cargo build --release --bin headless` — passes.
- WebDriver smoke test: session, `POST /url`, title, script execution and
  screenshot all succeed against `headless --webdriver=PORT`.
- Official harness smoke: `dom/nodes/Node-contains.html` passed in 3.1 s and
  `css/css-flexbox/align-content-001.htm` (reftest) passed in 2.6 s.
- Measured runs: see §5 (commands, file counts, subtests and runtimes).
- `cargo fmt --all -- --check` — **fails** (pre-existing; not auto-formatted
  because that would rewrite most of the tree).
- `cargo clippy --workspace --all-targets -- -D warnings` — **fails** on five
  pre-existing lints in `mango_html` (`map_or` simplifications in
  `dom/node.rs:143,179,199`, manual char comparison in `entities.rs:31`,
  needless borrow in `tree_sink.rs:298`), so the CI clippy gate is red
  independently of this audit.

No performance claims are made: no before/after benchmark was run.
