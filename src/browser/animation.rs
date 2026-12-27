//! CSS animation, transition, JS timer ticking, and smooth scrolling dispatch.

use super::BrowserChrome;
use mango_core::Size;

impl BrowserChrome {
    /// Advances active CSS transitions and `@keyframes` animations, and steps smooth scrolling.
    ///
    /// Performs at most ONE layout per call and never clones the full
    /// `style_snapshot`: the snapshot is borrowed while the owned root box is
    /// blended in place.
    pub fn tick_animations(&mut self, dt_ms: f32) -> bool {
        let mut needs_redraw = false;

        if let Some(mut anim) = self.smooth_scroll.take() {
            let (new_y, finished) = anim.step(std::time::Instant::now());
            if (self.scroll_y_f64 - new_y).abs() > 0.001 {
                self.scroll_y_f64 = new_y;
                self.scroll_y = new_y as f32;
                if let Some(tab) = self.tabs.get_mut(self.active_tab_idx) {
                    tab.scroll_y_f64 = new_y;
                    tab.scroll_y = self.scroll_y;
                }
                self.display_list_cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clear();
                if let Some(ref renderer) = self.renderer_actor {
                    renderer.update_scroll(self.scroll_y);
                }
                needs_redraw = true;
            }
            if !finished {
                self.smooth_scroll = Some(anim);
            }
        }

        if self.root_box.is_none() || !self.anim_state.is_animating() {
            return needs_redraw;
        }
        if dt_ms <= 0.0 {
            return needs_redraw;
        }
        // Paint-only animations (colours, backgrounds, shadows, filters, opacity,
        // transforms) never change geometry, so they only need a new display list.
        let is_layout_free = self.anim_state.is_layout_free();
        self.anim_state.advance(dt_ms);
        if let Some(ref mut rt) = self.js_runtime {
            let snaps = self.anim_state.snapshot_animations();
            rt.set_css_animations(&snaps);
            if rt.has_css_animation_watchers() {
                let _ = rt.eval("if (typeof globalThis.__mangoSyncCssAnimations === 'function') globalThis.__mangoSyncCssAnimations();");
            }
        }

        let mut root = match self.root_box.take() {
            Some(r) => r,
            None => return needs_redraw,
        };

        // Borrow (never clone) the base-style snapshot while blending the
        // owned root box in place.
        let snapshot = &self.style_snapshot;
        let anim_state = &self.anim_state;
        // Only visit nodes with active animations or transitions: blending every
        // box copies a `ComputedStyle` (1.6 KiB) for the whole document on each
        // frame, even when a single skeleton bar is animating.
        mango_layout::apply_box_style_overrides_filtered(
            &mut root,
            &|node| node.is_some_and(|n| anim_state.has_applied_work(n)),
            &mut |node, style| {
                let Some(node) = node else { return };
                let Some(base) = snapshot.get(&node.raw()) else {
                    return;
                };
                let mut blended = anim_state.transitions.current_style(node, base);
                anim_state.animations.apply(node, &mut blended);
                *style = blended;
            },
        );

        self.display_list_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();

        if is_layout_free {
            // Rebuild the display list from the existing layout tree instead of
            // re-running style, Taffy/flex/grid and inline layout for every frame,
            // reusing the existing DisplayList buffer capacity.
            mango_layout::display_list::build_display_list_with_scroll_into(
                &root,
                0.0,
                self.scroll_y,
                &mut self.page_display_list,
            );
        } else {
            let viewport = Size::new(self.content_width(), self.content_height());
            mango_layout::relayout_box_tree_into(
                &mut root,
                viewport,
                0.0,
                self.scroll_y,
                &mut self.page_display_list,
            );
            self.cached_scrollable_height = crate::scroll::compute_scrollable_height(Some(&root));
        }
        self.page_dirty = true;
        self.root_box = Some(root);
        true
    }

    /// Ticks JavaScript timers and background execution. Returns `true` if a DOM mutation occurred.
    pub fn tick_js(&mut self) -> bool {
        self.resource_scheduler.begin_turn();
        // 1. Check web font epoch: if new web fonts loaded asynchronously, invalidate display list and relayout
        let current_font_epoch = mango_render::web_font_epoch();
        if self.last_font_epoch != current_font_epoch {
            self.last_font_epoch = current_font_epoch;
            self.display_list_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
            self.page_dirty = true;
            self.layout_pending = true;
            return true;
        }

        // 2. Budgeted deferred/async script execution (processes available scripts within a 16ms turn to coalesce relayouts without freezing the UI thread)
        let script_batch_start = std::time::Instant::now();
        let max_script_batch_duration = std::time::Duration::from_millis(16);
        while !self.async_layout.is_active()
            && let Some(scheduled) = self.pending_scripts.pop_front()
        {
            let priority = if scheduled.script.is_defer() {
                crate::browser::resource_scheduler::ResourcePriority::Defer
            } else if scheduled.script.is_async() {
                crate::browser::resource_scheduler::ResourcePriority::Async
            } else {
                crate::browser::resource_scheduler::ResourcePriority::Blocking
            };
            if !self.resource_scheduler.allow_execution(priority) {
                if let Some(reason) = self.resource_scheduler.execution_block_reason(priority) {
                    self.resource_scheduler
                        .reject(scheduled.resource_id, reason);
                    self.devtools.log(
                        crate::devtools::ConsoleLevel::Warn,
                        format!(
                            "Resource rejected: script; reason={reason:?}; priority={priority:?}"
                        ),
                    );
                } else {
                    self.pending_scripts.push_front(scheduled);
                }
                break;
            }
            self.resource_scheduler.transition(
                scheduled.resource_id,
                crate::browser::resource_scheduler::ResourceState::Executing,
            );
            let started = std::time::Instant::now();
            self.execute_pending_script(scheduled.script);
            let s_elapsed = started.elapsed();
            self.resource_scheduler.record_script_cpu(s_elapsed);
            self.resource_scheduler.transition(
                scheduled.resource_id,
                crate::browser::resource_scheduler::ResourceState::Completed,
            );
            if self.pending_scripts.is_empty() {
                if let Some(ref mut rt) = self.js_runtime {
                    let _ = rt.dispatch_dom_content_loaded();
                    let _ = rt.dispatch_load();
                }
                break;
            }
            if script_batch_start.elapsed() >= max_script_batch_duration {
                break;
            }
        }

        let mut ran_or_mutated = if let Some(ref mut rt) = self.js_runtime {
            let mut m = if rt.has_due_timers() {
                rt.tick()
            } else {
                false
            };
            if rt.has_pending_animation_frames() {
                let now = std::time::Instant::now();
                let raf_due = !self.async_navigation
                    || self.last_raf_tick.is_none_or(|prev| {
                        now.duration_since(prev) >= std::time::Duration::from_millis(15)
                    });
                if raf_due {
                    self.last_raf_tick = Some(now);
                    let elapsed_ms = now.duration_since(self.time_origin).as_secs_f64() * 1000.0;
                    let ts = if elapsed_ms > 0.0 { elapsed_ms } else { 0.001 };
                    m |= rt.run_animation_frame_callbacks_only(ts);
                }
            }
            m
        } else {
            return false;
        };

        self.drain_js_effects();
        let host_stale = self
            .js_runtime
            .as_ref()
            .is_some_and(|rt| rt.take_host_relayout_needed());
        if ran_or_mutated || host_stale || self.root_box.is_none() {
            self.layout_pending = true;
        }
        let _ = self.flush_pending_layout();

        let (vp_w, vp_h, sx, sy) = (
            self.content_width(),
            self.content_height(),
            self.js_runtime
                .as_ref()
                .map(|rt| rt.viewport_scroll().0)
                .unwrap_or(0.0),
            self.scroll_y,
        );
        let auto_cv_changed = if let Some(ref root) = self.root_box {
            let doc = self.document_view();
            mango_layout::containment::update_containment_frame_state(
                root,
                vp_w,
                vp_h,
                sx,
                sy,
                |raw| doc.is_connected(mango_html::dom::NodeId::from_raw(raw)),
            )
        } else {
            false
        };
        if auto_cv_changed {
            self.relayout();
        }

        let obs_mutated = if let Some(ref mut rt) = self.js_runtime {
            let om = rt.notify_observers();
            self.resource_scheduler.record_js_heap(rt.heap_size_bytes());
            for msg in rt.take_console_messages() {
                let lvl = match msg.level {
                    mango_js::console::ConsoleLevel::Log => crate::devtools::ConsoleLevel::Log,
                    mango_js::console::ConsoleLevel::Info => crate::devtools::ConsoleLevel::Info,
                    mango_js::console::ConsoleLevel::Warn => crate::devtools::ConsoleLevel::Warn,
                    mango_js::console::ConsoleLevel::Error => crate::devtools::ConsoleLevel::Error,
                };
                self.devtools.log(lvl, msg.text);
            }
            om
        } else {
            false
        };
        if obs_mutated {
            self.drain_js_effects();
            ran_or_mutated = true;
        }

        if ran_or_mutated && self.root_box.is_some() {
            self.layout_pending = true;
            return true;
        }
        if ran_or_mutated {
            self.layout_pending = true;
        }
        false
    }

    /// Returns true while `requestAnimationFrame` callbacks are queued in the JS runtime.
    ///
    /// This is narrower than [`Self::has_pending_timers`]: it reports frame work
    /// that must run before the next paint, not timers or CSS animations.
    pub fn has_pending_animation_frames(&self) -> bool {
        self.js_runtime
            .as_ref()
            .is_some_and(|rt| rt.has_pending_animation_frames())
    }

    /// Returns true if the active page has pending animations, smooth scrolling, or JavaScript timers.
    pub fn has_pending_timers(&self) -> bool {
        !self.pending_scripts.is_empty()
            || self.smooth_scroll.is_some()
            || self.anim_state.is_animating()
            || self
                .js_runtime
                .as_ref()
                .is_some_and(|rt| rt.has_pending_timers())
    }

    /// Returns true if any JS timer/task or animation frame is actually due to run now.
    pub fn has_due_timers(&self) -> bool {
        !self.pending_scripts.is_empty()
            || self
                .js_runtime
                .as_ref()
                .is_some_and(|rt| rt.has_due_timers() || rt.has_pending_animation_frames())
    }

    /// Returns when queued deferred scripts can resume after CPU throttling.
    pub fn pending_script_resume_deadline(&self) -> Option<std::time::Instant> {
        (!self.pending_scripts.is_empty())
            .then(|| self.resource_scheduler.cpu_resume_deadline())
            .flatten()
    }

    /// Returns the earliest deadline when a JavaScript timer needs execution.
    pub fn next_timer_deadline(&self) -> Option<std::time::Instant> {
        self.js_runtime
            .as_ref()
            .and_then(|rt| rt.next_timer_deadline())
    }

    /// Triggers smooth scrolling to `target_y` over the specified duration.
    pub fn scroll_smooth_to(&mut self, target_y: f32, duration: Option<std::time::Duration>) {
        self.scroll_smooth_to_f64(target_y as f64, duration);
    }

    /// Triggers smooth scrolling to `target_y` with 64-bit precision over the specified duration.
    pub fn scroll_smooth_to_f64(&mut self, target_y: f64, duration: Option<std::time::Duration>) {
        let max_s = self.max_scroll() as f64;
        let dur = duration.unwrap_or(std::time::Duration::from_millis(300));
        if let Some(existing) = &mut self.smooth_scroll {
            existing.update_target(target_y, dur);
        } else {
            self.smooth_scroll = Some(crate::scroll::SmoothScrollAnimation::new(
                self.scroll_y_f64,
                target_y,
                max_s,
                dur,
            ));
        }
    }

    /// Returns whether any CSS transitions, animations, smooth scrolling, or rAF frames are active.
    pub fn is_animating(&self) -> bool {
        self.anim_state.is_animating()
            || self.smooth_scroll.as_ref().is_some_and(|s| s.active)
            || self
                .js_runtime
                .as_ref()
                .is_some_and(|rt| rt.has_pending_animation_frames())
    }

    /// Returns a reference to the active CSS animation state.
    pub fn animation_state(&self) -> &mango_css::AnimationState {
        &self.anim_state
    }
}
