use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

use mango_core::Size;
use mango_css::Stylesheet;
use mango_html::dom::{Document, NodeData, NodeId};
use mango_ipc::{IpcEndpoint, IpcMessage};
use mango_js::JsRuntime;
use mango_net::{ResourceCache, Url};

use super::incremental::{
    IncrementalRendererState, collect_import_maps, drain_renderer_js_effects, emit_animation_frame,
    emit_frame,
};
use super::script::run_single_script;
use super::types::{RendererCommand, RendererResult, script_timeout};
use mango_navigation::ScriptToRun;

/// The isolated Renderer process main loop running on its own dedicated OS thread.
pub fn run_renderer_loop(
    _process_id: u32,
    cmd_rx: Receiver<RendererCommand>,
    result_tx: SyncSender<RendererResult>,
    ipc_ep: IpcEndpoint,
    is_busy: Arc<AtomicBool>,
) {
    let (mut js_rt, mut current_stylesheets) = (None::<JsRuntime>, Vec::<Stylesheet>::new());
    let mut current_base_url = None::<Url>;
    let (mut frame_seq, mut current_generation) = (0u64, 0u64);
    let mut viewport_size = Size::new(800.0, 600.0);
    let mut pending_scripts = VecDeque::<ScriptToRun>::new();
    let mut cache_ref: Option<Arc<ResourceCache>> = None;
    let mut incremental_state = IncrementalRendererState::new();

    // Frame-budgeting cadence (60 FPS ~16.6ms per frame)
    const FRAME_BUDGET: Duration = Duration::from_millis(16);
    // W3C HTML5 minimum timer clamp for nested intervals
    const MIN_TIMER_TIMEOUT: Duration = Duration::from_millis(4);

    let mut last_frame_time = Instant::now();
    let mut last_anim_tick = Instant::now();
    let mut time_origin = Instant::now();
    let mut pending_frame_needed = false;
    let mut pending_dom_mutated = false;
    let mut idle_gc_ran = false;
    let mut is_visible = true;

    loop {
        let now = Instant::now();
        let has_active_anims = incremental_state.anim_state.is_animating();
        let has_raf = js_rt
            .as_ref()
            .is_some_and(|rt| rt.has_pending_animation_frames());
        let cmd = if is_visible && (pending_frame_needed || has_active_anims || has_raf) {
            let elapsed = now.duration_since(last_frame_time);
            let timeout = if elapsed >= FRAME_BUDGET {
                Duration::from_millis(1)
            } else {
                (FRAME_BUDGET - elapsed).clamp(MIN_TIMER_TIMEOUT, FRAME_BUDGET)
            };
            cmd_rx.recv_timeout(timeout)
        } else if !pending_scripts.is_empty() {
            cmd_rx.recv_timeout(Duration::from_millis(1))
        } else if let Some(dl) = js_rt.as_ref().and_then(|rt| rt.next_timer_deadline()) {
            let min_timeout = if is_visible {
                MIN_TIMER_TIMEOUT
            } else {
                Duration::from_millis(1000)
            };
            if dl <= now {
                cmd_rx.recv_timeout(Duration::from_millis(1))
            } else {
                let remaining = dl - now;
                cmd_rx.recv_timeout(remaining.max(min_timeout))
            }
        } else {
            // Chromium/Gecko architecture: when no timers, no pending frames, and no scripts
            // are queued, sleep indefinitely waiting on the OS channel. Zero wakeups on idle!
            cmd_rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };

        let mut pending_cmds: Vec<RendererCommand> = Vec::new();
        match cmd {
            Ok(first_cmd) => {
                idle_gc_ran = false;
                pending_cmds.push(first_cmd);
                // Drain immediately queued commands so bursty ScrollOffset / ResizeViewport
                // events coalesce instead of starving animation frames or flooding JS.
                while let Ok(next_cmd) = cmd_rx.try_recv() {
                    let is_stop = matches!(
                        next_cmd,
                        RendererCommand::Shutdown | RendererCommand::Load(_)
                    );
                    match (&next_cmd, pending_cmds.last_mut()) {
                        (
                            RendererCommand::ScrollOffset { scroll_y },
                            Some(RendererCommand::ScrollOffset { scroll_y: prev_y }),
                        ) => {
                            *prev_y = *scroll_y;
                        }
                        (
                            RendererCommand::ResizeViewport { width, height },
                            Some(RendererCommand::ResizeViewport {
                                width: pw,
                                height: ph,
                            }),
                        ) => {
                            *pw = *width;
                            *ph = *height;
                        }
                        _ => pending_cmds.push(next_cmd),
                    }
                    if is_stop || pending_cmds.len() >= 32 {
                        break;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        let mut should_shutdown = false;
        let mut loaded_new_doc = false;

        for next_cmd in pending_cmds {
            match next_cmd {
                RendererCommand::Shutdown => {
                    if let Some(mut old_rt) = js_rt.take() {
                        mango_render::remove_canvases_for_document(old_rt.document_ref().id());
                        old_rt.gc();
                    }
                    let _ = ipc_ep.send(&IpcMessage::Terminate);
                    should_shutdown = true;
                    break;
                }

                RendererCommand::Load(payload) => {
                    if let Some(mut old_rt) = js_rt.take() {
                        mango_render::remove_canvases_for_document(old_rt.document_ref().id());
                        old_rt.gc();
                    }
                    mango_platform::trim_allocator_memory();
                    is_busy.store(true, Ordering::Release);
                    current_generation = payload.generation;
                    frame_seq = 0;
                    current_base_url = payload.base_url.clone();
                    viewport_size = Size::new(payload.viewport_width, payload.viewport_height);
                    current_stylesheets = payload.stylesheets;
                    cache_ref = payload.cache.clone();

                    let mut rt = JsRuntime::new_with_full_context(
                        payload.doc,
                        payload.viewport_width,
                        payload.viewport_height,
                        &payload.url,
                        payload.local_storage,
                        payload.session_storage,
                        payload.cookie_jar,
                        payload.cache,
                    );

                    // Register import maps
                    let mut import_maps = Vec::new();
                    collect_import_maps(
                        &rt.document_ref(),
                        rt.document_ref().root(),
                        &mut import_maps,
                    );
                    for map_json in &import_maps {
                        rt.register_import_map(map_json);
                    }

                    // Extract scripts from preloaded list or collect directly from document tree
                    let scripts = if !payload.preloaded_scripts.is_empty() {
                        payload.preloaded_scripts
                    } else {
                        let mut s = Vec::new();
                        let doc_ref = rt.document_ref();
                        mango_navigation::collect_scripts(&doc_ref, doc_ref.root(), &mut s);
                        s
                    };

                    // Partition scripts into synchronous and deferred/async
                    let (defer_async_scripts, sync_scripts): (Vec<_>, Vec<_>) = scripts
                        .into_iter()
                        .partition(|s| s.is_defer() || s.is_async());

                    // Run synchronous scripts on this isolated thread
                    for s in sync_scripts {
                        run_single_script(
                            &s,
                            &mut rt,
                            current_base_url.as_ref(),
                            cache_ref.as_ref().map(|a| a.as_ref()),
                        );
                    }

                    drain_renderer_js_effects(
                        &mut rt,
                        current_base_url.as_ref(),
                        &result_tx,
                        &ipc_ep,
                    );
                    pending_scripts = defer_async_scripts.into();

                    // If no scripts pending, dispatch DOMContentLoaded & load
                    if pending_scripts.is_empty() {
                        let _ = rt.dispatch_dom_content_loaded();
                        let _ = rt.dispatch_load();
                        drain_renderer_js_effects(
                            &mut rt,
                            current_base_url.as_ref(),
                            &result_tx,
                            &ipc_ep,
                        );
                    }

                    // Apply autofocus if present
                    fn find_autofocus(doc: &Document, nid: NodeId) -> Option<NodeId> {
                        if let Some(node) = doc.get(nid) {
                            if let NodeData::Element(elem) = &node.data
                                && (elem.tag_name.eq_ignore_ascii_case("input")
                                    || elem.tag_name.eq_ignore_ascii_case("textarea")
                                    || elem.tag_name.eq_ignore_ascii_case("button")
                                    || elem.tag_name.eq_ignore_ascii_case("select"))
                                && elem.get_attribute("autofocus").is_some()
                            {
                                return Some(nid);
                            }
                            for child in doc.children(nid) {
                                if let Some(found) = find_autofocus(doc, child.id) {
                                    return Some(found);
                                }
                            }
                        }
                        None
                    }
                    let af_id = {
                        let doc_ref = rt.document_ref();
                        find_autofocus(&doc_ref, doc_ref.root())
                    };
                    if let Some(id) = af_id {
                        rt.set_node_attribute(id, "data-mango-focused", "true");
                        rt.set_node_attribute(id, "_mango_cursor_pos", "0");
                    }

                    // Initial layout & display list calculation
                    incremental_state = IncrementalRendererState::new();
                    let title = emit_frame(
                        &mut rt,
                        &mut incremental_state,
                        &current_stylesheets,
                        viewport_size,
                        current_generation,
                        &mut frame_seq,
                        &result_tx,
                    );
                    last_frame_time = Instant::now();
                    last_anim_tick = Instant::now();
                    time_origin = Instant::now();
                    pending_frame_needed = false;
                    pending_dom_mutated = false;

                    let _ = ipc_ep.send(&IpcMessage::DidCommitProvisionalLoad {
                        url: payload.url,
                        title: title.unwrap_or_default(),
                        http_status: 200,
                    });

                    js_rt = Some(rt);
                    is_busy.store(false, Ordering::Release);
                    loaded_new_doc = true;
                }

                RendererCommand::ExecuteScript { code } => {
                    if let Some(ref mut rt) = js_rt {
                        is_busy.store(true, Ordering::Release);
                        let to = script_timeout(code.len());
                        let res = rt.execute_script_with_timeout(&code, to);
                        if let Err(e) = res {
                            let _ = result_tx.send(RendererResult::Error {
                                message: format!("Script execution error: {e}"),
                            });
                        }
                        rt.run_jobs();
                        drain_renderer_js_effects(
                            rt,
                            current_base_url.as_ref(),
                            &result_tx,
                            &ipc_ep,
                        );
                        if rt.is_dom_dirty() {
                            last_frame_time = Instant::now();
                            pending_frame_needed = false;
                            pending_dom_mutated = false;
                            emit_frame(
                                rt,
                                &mut incremental_state,
                                &current_stylesheets,
                                viewport_size,
                                current_generation,
                                &mut frame_seq,
                                &result_tx,
                            );
                        }
                        is_busy.store(false, Ordering::Release);
                    }
                }

                RendererCommand::ScrollOffset { scroll_y } => {
                    if let Some(ref mut rt) = js_rt {
                        let _ = rt.dispatch_window_scroll(0.0, scroll_y);
                        rt.run_jobs();
                        if rt.is_dom_dirty() {
                            pending_dom_mutated = true;
                            pending_frame_needed = true;
                        }
                    }
                }

                RendererCommand::ResizeViewport { width, height } => {
                    viewport_size = Size::new(width, height);
                    if let Some(ref mut rt) = js_rt {
                        is_busy.store(true, Ordering::Release);
                        let _ = rt.dispatch_window_resize(width, height);
                        rt.run_jobs();
                        last_frame_time = Instant::now();
                        pending_frame_needed = false;
                        pending_dom_mutated = false;
                        emit_frame(
                            rt,
                            &mut incremental_state,
                            &current_stylesheets,
                            viewport_size,
                            current_generation,
                            &mut frame_seq,
                            &result_tx,
                        );
                        is_busy.store(false, Ordering::Release);
                    }
                }

                RendererCommand::InputClick {
                    x,
                    y,
                    button,
                    state,
                } => {
                    if let Some(ref mut rt) = js_rt {
                        is_busy.store(true, Ordering::Release);
                        let btn_num = match button {
                            mango_platform::input::MouseButton::Left => 0,
                            mango_platform::input::MouseButton::Middle => 1,
                            mango_platform::input::MouseButton::Right => 2,
                            mango_platform::input::MouseButton::Other(_) => 0,
                        };
                        let modifiers = mango_js::runtime::EventModifiers::NONE;
                        match state {
                            mango_platform::input::KeyState::Pressed => {
                                let _ = rt.dispatch_mouse_down(None, x, y, btn_num, 1, modifiers);
                            }
                            mango_platform::input::KeyState::Released => {
                                let _ = rt.dispatch_mouse_up(None, x, y, btn_num, 0, modifiers);
                                let _ = rt.dispatch_click(None, x, y, btn_num, 0, modifiers);
                            }
                        }
                        rt.run_jobs();
                        drain_renderer_js_effects(
                            rt,
                            current_base_url.as_ref(),
                            &result_tx,
                            &ipc_ep,
                        );
                        if rt.is_dom_dirty() {
                            last_frame_time = Instant::now();
                            pending_frame_needed = false;
                            pending_dom_mutated = false;
                            emit_frame(
                                rt,
                                &mut incremental_state,
                                &current_stylesheets,
                                viewport_size,
                                current_generation,
                                &mut frame_seq,
                                &result_tx,
                            );
                        }
                        is_busy.store(false, Ordering::Release);
                    }
                }

                RendererCommand::SetVisibility { visible } => {
                    if !is_visible && visible {
                        pending_frame_needed = true;
                        last_frame_time = Instant::now() - FRAME_BUDGET;
                    }
                    is_visible = visible;
                }

                RendererCommand::InputKey { event } => {
                    if let Some(ref mut rt) = js_rt {
                        is_busy.store(true, Ordering::Release);
                        let key_str = event.key.to_w3c_key();
                        let _ = rt.dispatch_key_down(
                            &key_str,
                            &key_str,
                            0,
                            mango_js::runtime::EventModifiers::NONE,
                        );
                        rt.run_jobs();
                        drain_renderer_js_effects(
                            rt,
                            current_base_url.as_ref(),
                            &result_tx,
                            &ipc_ep,
                        );
                        if rt.is_dom_dirty() {
                            pending_dom_mutated = true;
                            pending_frame_needed = true;
                        }
                        is_busy.store(false, Ordering::Release);
                    }
                }
            }
        }

        if should_shutdown {
            break;
        }
        if loaded_new_doc {
            continue;
        }

        // Periodic / frame-synchronized work runs even when continuous scroll/input
        // commands arrive, preventing animation and rAF starvation during scrolling.
        if let Some(ref mut rt) = js_rt {
            let mut mutated = false;

            // 1. Batch queued deferred/async scripts up to an 8ms budget per turn
            if !pending_scripts.is_empty() {
                is_busy.store(true, Ordering::Release);
                let batch_start = Instant::now();
                const SCRIPT_BATCH_BUDGET: Duration = Duration::from_millis(8);
                while let Some(scheduled) = pending_scripts.pop_front() {
                    run_single_script(
                        &scheduled,
                        rt,
                        current_base_url.as_ref(),
                        cache_ref.as_ref().map(|a| a.as_ref()),
                    );
                    if pending_scripts.is_empty() {
                        let _ = rt.dispatch_dom_content_loaded();
                        let _ = rt.dispatch_load();
                        break;
                    }
                    if batch_start.elapsed() >= SCRIPT_BATCH_BUDGET {
                        break;
                    }
                }
                rt.run_jobs();
                mutated = true;
            }

            // 2. Tick event loop ONLY when timers or background tasks are actually due
            if rt.has_due_timers() {
                mutated |= rt.tick();
            }

            // 3. Process frame-synchronized animation frames (requestAnimationFrame) and CSS animations
            let now = Instant::now();
            let frame_due = now.duration_since(last_frame_time) >= FRAME_BUDGET;
            let mut anim_advanced = false;

            if is_visible && frame_due {
                let dt_ms =
                    (now.duration_since(last_anim_tick).as_secs_f32() * 1000.0).clamp(0.0, 100.0);
                last_anim_tick = now;

                if incremental_state.anim_state.is_animating() && dt_ms > 0.0 {
                    incremental_state.anim_state.advance(dt_ms);
                    anim_advanced = true;
                    pending_frame_needed = true;
                    if rt.has_css_animation_watchers() {
                        let snaps = incremental_state.anim_state.snapshot_animations();
                        rt.set_css_animations(&snaps);
                        let _ = rt.eval(
                            "if (typeof globalThis.__mangoSyncCssAnimations === 'function') globalThis.__mangoSyncCssAnimations();",
                        );
                    }
                }

                if rt.has_pending_animation_frames() {
                    let ts = now.duration_since(time_origin).as_secs_f64() * 1000.0;
                    mutated |= rt.run_animation_frame_callbacks(ts);
                }
            }

            // 4. Drain pending JS side-effects (navigation, window.open, console)
            drain_renderer_js_effects(rt, current_base_url.as_ref(), &result_tx, &ipc_ep);

            // 5. Mark frame needed if DOM mutated or dirty
            if mutated || rt.is_dom_dirty() {
                pending_dom_mutated = true;
                if is_visible {
                    pending_frame_needed = true;
                }
            }

            // 6. Frame-rate gated rendering: coalesce DOM mutations to 60 FPS (visible only)
            if is_visible && pending_frame_needed && frame_due {
                last_frame_time = now;
                pending_frame_needed = false;
                if !pending_dom_mutated && anim_advanced {
                    if !emit_animation_frame(
                        &mut incremental_state,
                        viewport_size,
                        current_generation,
                        &mut frame_seq,
                        &result_tx,
                    ) {
                        emit_frame(
                            rt,
                            &mut incremental_state,
                            &current_stylesheets,
                            viewport_size,
                            current_generation,
                            &mut frame_seq,
                            &result_tx,
                        );
                    }
                } else {
                    pending_dom_mutated = false;
                    emit_frame(
                        rt,
                        &mut incremental_state,
                        &current_stylesheets,
                        viewport_size,
                        current_generation,
                        &mut frame_seq,
                        &result_tx,
                    );
                }
            }

            // 7. Idle phase: when no active work is pending, run idle GC once per idle transition
            if pending_scripts.is_empty()
                && !rt.has_pending_timers()
                && !rt.has_pending_animation_frames()
                && !incremental_state.anim_state.is_animating()
            {
                if !idle_gc_ran {
                    rt.maybe_idle_gc();
                    idle_gc_ran = true;
                }
            } else {
                idle_gc_ran = false;
            }

            is_busy.store(false, Ordering::Release);
        }
    }
}
