//! Page content display list translation, viewport clipping, and highlight rendering.

use mango_core::{Color, Rect};
use mango_paint::{DisplayCommand, DisplayList};

use super::super::BrowserChrome;
use crate::chrome_ui::*;

impl BrowserChrome {
    /// Builds the complete display list for the browser window.
    pub fn build_display_list(&self, (width, height): (u32, u32)) -> DisplayList {
        let mut dl = DisplayList::new();
        let w = width as f32;
        let h = height as f32;

        let content_x = if self.sidebar_expanded {
            SIDEBAR_WIDTH
        } else {
            0.0
        };
        let content_y = HEADER_HEIGHT + 1.0;
        let content_w = (w - content_x).max(10.0);
        let content_h = (h - HEADER_HEIGHT - STATUS_BAR_HEIGHT - 1.0).max(10.0);

        // Content area background
        dl.push(DisplayCommand::FillRect {
            rect: Rect::new(content_x, content_y, content_w, content_h),
            color: self.canvas_bg,
        });

        // Translate & clip page commands via display list cache. Borrow the
        // cached list instead of cloning every command on each frame.
        let mut display_list_cache = self
            .display_list_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let page_dl: &DisplayList = if let Some(root) = &self.root_box {
            display_list_cache.get_or_build_ref(root, self.scroll_y)
        } else {
            &self.page_display_list
        };
        dl.reserve(page_dl.len() + 2);

        // The page may only paint inside the content viewport. A single clip around
        // the translated page commands keeps page overflow (wide tables, transformed
        // layers, absolutely positioned art) out of the browser chrome and lets
        // partially scrolled lines and images draw clipped, as Chromium does, instead
        // of popping in and out one baseline at a time.
        dl.push(DisplayCommand::PushClip {
            rect: Rect::new(content_x, content_y, content_w, content_h),
        });

        for cmd in page_dl.iter() {
            match cmd {
                DisplayCommand::FillRect { rect, color } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    let clamped_top = translated_y.max(content_y);
                    let clamped_bottom = (translated_y + rect.height()).min(content_y + content_h);
                    if clamped_bottom > clamped_top {
                        dl.push(DisplayCommand::FillRect {
                            rect: Rect::new(
                                rect.x() + content_x,
                                clamped_top,
                                rect.width(),
                                clamped_bottom - clamped_top,
                            ),
                            color: *color,
                        });
                    }
                }
                DisplayCommand::FillRoundedRect { rect, color, radii } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    if translated_y + rect.height() >= content_y
                        && translated_y <= content_y + content_h
                    {
                        dl.push(DisplayCommand::FillRoundedRect {
                            rect: Rect::new(
                                rect.x() + content_x,
                                translated_y,
                                rect.width(),
                                rect.height(),
                            ),
                            color: *color,
                            radii: *radii,
                        });
                    }
                }
                DisplayCommand::DrawBorder {
                    rect,
                    color,
                    widths,
                    radii,
                } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    if translated_y + rect.height() >= content_y
                        && translated_y <= content_y + content_h
                    {
                        dl.push(DisplayCommand::DrawBorder {
                            rect: Rect::new(
                                rect.x() + content_x,
                                translated_y,
                                rect.width(),
                                rect.height(),
                            ),
                            color: *color,
                            widths: *widths,
                            radii: *radii,
                        });
                    }
                }
                DisplayCommand::DrawBoxShadow {
                    rect,
                    color,
                    offset_x,
                    offset_y,
                    blur_radius,
                    spread_radius,
                    radii,
                    inset,
                } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    let translated_rect = Rect::new(
                        rect.x() + content_x,
                        translated_y,
                        rect.width(),
                        rect.height(),
                    );
                    let max_blur = blur_radius + spread_radius;
                    if translated_rect.bottom() + max_blur >= content_y
                        && translated_rect.y() - max_blur <= content_y + content_h
                    {
                        dl.push(DisplayCommand::DrawBoxShadow {
                            rect: translated_rect,
                            color: *color,
                            offset_x: *offset_x,
                            offset_y: *offset_y,
                            blur_radius: *blur_radius,
                            spread_radius: *spread_radius,
                            radii: *radii,
                            inset: *inset,
                        });
                    }
                }
                DisplayCommand::DrawText {
                    text,
                    x,
                    y,
                    color,
                    font_size,
                    weight,
                    family,
                    style,
                    decoration,
                    letter_spacing,
                } => {
                    let translated_y = y + content_y - self.scroll_y;
                    // Cull only runs whose glyph box (ascent above the baseline, descent
                    // below it) cannot touch the content band; the rest is clipped.
                    if translated_y + font_size * 0.3 >= content_y
                        && translated_y - font_size * 1.2 <= content_y + content_h
                    {
                        dl.push(DisplayCommand::DrawText {
                            text: text.clone(),
                            x: x + content_x,
                            y: translated_y,
                            color: *color,
                            font_size: *font_size,
                            weight: *weight,
                            family: *family,
                            style: *style,
                            decoration: *decoration,
                            letter_spacing: *letter_spacing,
                        });
                    }
                }
                DisplayCommand::DrawLine {
                    x1,
                    y1,
                    x2,
                    y2,
                    color,
                    thickness,
                } => {
                    let ty1 = y1 + content_y - self.scroll_y;
                    let ty2 = y2 + content_y - self.scroll_y;
                    let (lo, hi) = (ty1.min(ty2) - thickness, ty1.max(ty2) + thickness);
                    if hi >= content_y && lo <= content_y + content_h {
                        dl.push(DisplayCommand::DrawLine {
                            x1: x1 + content_x,
                            y1: ty1,
                            x2: x2 + content_x,
                            y2: ty2,
                            color: *color,
                            thickness: *thickness,
                        });
                    }
                }
                DisplayCommand::DrawImage {
                    x,
                    y,
                    width,
                    height,
                    src_width,
                    src_height,
                    pixels,
                } => {
                    let translated_y = y + content_y - self.scroll_y;
                    // The content clip crops the visible rows, so the image is pushed
                    // once (no per-row re-slicing) and the painter clips it.
                    if translated_y + height >= content_y && translated_y <= content_y + content_h {
                        dl.push(DisplayCommand::DrawImage {
                            x: x + content_x,
                            y: translated_y,
                            width: *width,
                            height: *height,
                            src_width: *src_width,
                            src_height: *src_height,
                            pixels: pixels.clone(),
                        });
                    }
                }
                DisplayCommand::FillGradient {
                    rect,
                    gradient,
                    radii,
                    opacity,
                } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    let clamped_top = translated_y.max(content_y);
                    let clamped_bottom = (translated_y + rect.height()).min(content_y + content_h);
                    if clamped_bottom > clamped_top {
                        dl.push(DisplayCommand::FillGradient {
                            rect: Rect::new(
                                rect.x() + content_x,
                                translated_y,
                                rect.width(),
                                rect.height(),
                            ),
                            gradient: gradient.clone(),
                            radii: *radii,
                            opacity: *opacity,
                        });
                    }
                }
                DisplayCommand::DrawTextShadow {
                    text,
                    x,
                    y,
                    color,
                    font_size,
                    weight,
                    family,
                    style,
                    blur_radius,
                    letter_spacing,
                } => {
                    let translated_y = y + content_y - self.scroll_y;
                    if translated_y + font_size * 0.3 + blur_radius >= content_y
                        && translated_y - font_size * 1.2 - blur_radius <= content_y + content_h
                    {
                        dl.push(DisplayCommand::DrawTextShadow {
                            text: text.clone(),
                            x: x + content_x,
                            y: translated_y,
                            color: *color,
                            font_size: *font_size,
                            weight: *weight,
                            family: *family,
                            style: *style,
                            blur_radius: *blur_radius,
                            letter_spacing: *letter_spacing,
                        });
                    }
                }
                DisplayCommand::PushTransform { matrix } => {
                    let sy = content_y - self.scroll_y;
                    let m_screen = [
                        matrix[0],
                        matrix[1],
                        matrix[2],
                        matrix[3],
                        matrix[4] - matrix[2] * sy + content_x,
                        matrix[5] + (1.0 - matrix[3]) * sy,
                    ];
                    dl.push(DisplayCommand::PushTransform { matrix: m_screen });
                }
                DisplayCommand::PopTransform => {
                    dl.push(DisplayCommand::PopTransform);
                }
                DisplayCommand::PushClip { rect } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    let clamped_top = translated_y.max(content_y);
                    let clamped_bottom = (translated_y + rect.height()).min(content_y + content_h);
                    dl.push(DisplayCommand::PushClip {
                        rect: Rect::new(
                            rect.x() + content_x,
                            clamped_top,
                            rect.width(),
                            (clamped_bottom - clamped_top).max(0.0),
                        ),
                    });
                }
                DisplayCommand::PushClipRoundedRect { rect, radii } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    let clamped_top = translated_y.max(content_y);
                    let clamped_bottom = (translated_y + rect.height()).min(content_y + content_h);
                    dl.push(DisplayCommand::PushClipRoundedRect {
                        rect: Rect::new(
                            rect.x() + content_x,
                            clamped_top,
                            rect.width(),
                            (clamped_bottom - clamped_top).max(0.0),
                        ),
                        radii: *radii,
                    });
                }
                DisplayCommand::PopClip => {
                    dl.push(DisplayCommand::PopClip);
                }
                DisplayCommand::PushFilter { filters, rect } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    dl.push(DisplayCommand::PushFilter {
                        filters: filters.clone(),
                        rect: Rect::new(
                            rect.x() + content_x,
                            translated_y,
                            rect.width(),
                            rect.height(),
                        ),
                    });
                }
                DisplayCommand::PopFilter => {
                    dl.push(DisplayCommand::PopFilter);
                }
                DisplayCommand::PushBackdropFilter { filters, rect } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    dl.push(DisplayCommand::PushBackdropFilter {
                        filters: filters.clone(),
                        rect: Rect::new(
                            rect.x() + content_x,
                            translated_y,
                            rect.width(),
                            rect.height(),
                        ),
                    });
                }
                DisplayCommand::PopBackdropFilter => {
                    dl.push(DisplayCommand::PopBackdropFilter);
                }
                DisplayCommand::PushBlendMode { mode } => {
                    dl.push(DisplayCommand::PushBlendMode { mode: *mode });
                }
                DisplayCommand::PopBlendMode => {
                    dl.push(DisplayCommand::PopBlendMode);
                }
                DisplayCommand::PushClipPath { clip_path, rect } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    dl.push(DisplayCommand::PushClipPath {
                        clip_path: clip_path.clone(),
                        rect: Rect::new(
                            rect.x() + content_x,
                            translated_y,
                            rect.width(),
                            rect.height(),
                        ),
                    });
                }
                DisplayCommand::PopClipPath => {
                    dl.push(DisplayCommand::PopClipPath);
                }
                DisplayCommand::DrawStyledBorder {
                    geometry,
                    color,
                    side_colors,
                } => {
                    let mut g = geometry.clone();
                    let dx = content_x;
                    let dy = content_y - self.scroll_y;
                    let shift = |r: &mango_core::Rect| {
                        mango_core::Rect::new(r.x() + dx, r.y() + dy, r.width(), r.height())
                    };
                    g.border_box = shift(&g.border_box);
                    g.padding_box = shift(&g.padding_box);
                    g.content_box = shift(&g.content_box);
                    g.margin_box = shift(&g.margin_box);
                    dl.push(DisplayCommand::DrawStyledBorder {
                        geometry: g,
                        color: *color,
                        side_colors: *side_colors,
                    });
                }
                DisplayCommand::PushShapeMask { geometry, mode } => {
                    let mut g = geometry.clone();
                    let dx = content_x;
                    let dy = content_y - self.scroll_y;
                    let shift = |r: &mango_core::Rect| {
                        mango_core::Rect::new(r.x() + dx, r.y() + dy, r.width(), r.height())
                    };
                    g.border_box = shift(&g.border_box);
                    g.padding_box = shift(&g.padding_box);
                    g.content_box = shift(&g.content_box);
                    g.margin_box = shift(&g.margin_box);
                    let shifted_mode = match mode {
                        mango_paint::ShapeMaskMode::BorderAreaUnionText { runs } => {
                            let shifted_runs = runs
                                .iter()
                                .map(|r| {
                                    let mut r2 = r.clone();
                                    r2.x += dx;
                                    r2.y += dy;
                                    r2
                                })
                                .collect();
                            mango_paint::ShapeMaskMode::BorderAreaUnionText { runs: shifted_runs }
                        }
                        other => other.clone(),
                    };
                    dl.push(DisplayCommand::PushShapeMask {
                        geometry: g,
                        mode: shifted_mode,
                    });
                }
                DisplayCommand::PopShapeMask => {
                    dl.push(DisplayCommand::PopShapeMask);
                }
                DisplayCommand::DrawBorderImage {
                    rect,
                    pixels,
                    img_width,
                    img_height,
                    slice,
                    widths,
                    repeat_h,
                    repeat_v,
                    fill,
                } => {
                    let translated_y = rect.y() + content_y - self.scroll_y;
                    if translated_y + rect.height() >= content_y
                        && translated_y <= content_y + content_h
                    {
                        dl.push(DisplayCommand::DrawBorderImage {
                            rect: Rect::new(
                                rect.x() + content_x,
                                translated_y,
                                rect.width(),
                                rect.height(),
                            ),
                            pixels: pixels.clone(),
                            img_width: *img_width,
                            img_height: *img_height,
                            slice: *slice,
                            widths: *widths,
                            repeat_h: *repeat_h,
                            repeat_v: *repeat_v,
                            fill: *fill,
                        });
                    }
                }
                DisplayCommand::DrawTextWithGradient {
                    text,
                    x,
                    y,
                    gradient,
                    font_size,
                    weight,
                    family,
                    style,
                    decoration,
                    letter_spacing,
                    gradient_rect,
                } => {
                    let translated_y = y + content_y - self.scroll_y;
                    let translated_rect_y = gradient_rect.y() + content_y - self.scroll_y;
                    if translated_y + font_size * 0.3 >= content_y
                        && translated_y - font_size * 1.2 <= content_y + content_h
                    {
                        dl.push(DisplayCommand::DrawTextWithGradient {
                            text: text.clone(),
                            x: x + content_x,
                            y: translated_y,
                            gradient: gradient.clone(),
                            font_size: *font_size,
                            weight: *weight,
                            family: *family,
                            style: *style,
                            decoration: *decoration,
                            letter_spacing: *letter_spacing,
                            gradient_rect: Rect::new(
                                gradient_rect.x() + content_x,
                                translated_rect_y,
                                gradient_rect.width(),
                                gradient_rect.height(),
                            ),
                        });
                    }
                }
                DisplayCommand::DrawTextClipped {
                    text,
                    x,
                    y,
                    bg_rect,
                    bg_commands,
                    fg_color,
                    font_size,
                    weight,
                    family,
                    style,
                    decoration,
                    letter_spacing,
                } => {
                    let translated_y = y + content_y - self.scroll_y;
                    let translated_rect_y = bg_rect.y() + content_y - self.scroll_y;
                    if translated_y + font_size * 0.3 >= content_y
                        && translated_y - font_size * 1.2 <= content_y + content_h
                    {
                        let shift_bg_cmd = |cmd: &DisplayCommand| -> DisplayCommand {
                            match cmd {
                                DisplayCommand::FillRect { rect, color } => {
                                    DisplayCommand::FillRect {
                                        rect: Rect::new(
                                            rect.x() + content_x,
                                            rect.y() + content_y - self.scroll_y,
                                            rect.width(),
                                            rect.height(),
                                        ),
                                        color: *color,
                                    }
                                }
                                DisplayCommand::FillGradient {
                                    rect,
                                    gradient,
                                    radii,
                                    opacity,
                                } => DisplayCommand::FillGradient {
                                    rect: Rect::new(
                                        rect.x() + content_x,
                                        rect.y() + content_y - self.scroll_y,
                                        rect.width(),
                                        rect.height(),
                                    ),
                                    gradient: gradient.clone(),
                                    radii: *radii,
                                    opacity: *opacity,
                                },
                                DisplayCommand::DrawImage {
                                    x: ix,
                                    y: iy,
                                    width,
                                    height,
                                    src_width,
                                    src_height,
                                    pixels,
                                } => DisplayCommand::DrawImage {
                                    x: ix + content_x,
                                    y: iy + content_y - self.scroll_y,
                                    width: *width,
                                    height: *height,
                                    src_width: *src_width,
                                    src_height: *src_height,
                                    pixels: pixels.clone(),
                                },
                                DisplayCommand::PushClip { rect } => DisplayCommand::PushClip {
                                    rect: Rect::new(
                                        rect.x() + content_x,
                                        rect.y() + content_y - self.scroll_y,
                                        rect.width(),
                                        rect.height(),
                                    ),
                                },
                                other => other.clone(),
                            }
                        };
                        let shifted_cmds: Vec<DisplayCommand> =
                            bg_commands.iter().map(shift_bg_cmd).collect();
                        dl.push(DisplayCommand::DrawTextClipped {
                            text: text.clone(),
                            x: x + content_x,
                            y: translated_y,
                            bg_rect: Rect::new(
                                bg_rect.x() + content_x,
                                translated_rect_y,
                                bg_rect.width(),
                                bg_rect.height(),
                            ),
                            bg_commands: Box::new(shifted_cmds),
                            fg_color: *fg_color,
                            font_size: *font_size,
                            weight: *weight,
                            family: *family,
                            style: *style,
                            decoration: *decoration,
                            letter_spacing: *letter_spacing,
                        });
                    }
                }
            }
        }

        // Render Find-in-Page match highlights
        if self.find_in_page.active && !self.find_in_page.matches.is_empty() {
            for (i, m) in self.find_in_page.matches.iter().enumerate() {
                let trans_y = m.y() + content_y - self.scroll_y;
                let clamped_top = trans_y.max(content_y);
                let clamped_bottom = (trans_y + m.height()).min(content_y + content_h);
                if clamped_bottom > clamped_top {
                    let is_curr = i == self.find_in_page.current_match;
                    dl.push(DisplayCommand::FillRoundedRect {
                        rect: Rect::new(
                            m.x() + content_x - 2.0,
                            clamped_top,
                            m.width() + 4.0,
                            clamped_bottom - clamped_top,
                        ),
                        color: if is_curr {
                            Color::rgba(255, 140, 0, 220)
                        } else {
                            Color::rgba(255, 235, 59, 150)
                        },
                        radii: [3.0; 4],
                    });
                }
            }
        }

        dl.push(DisplayCommand::PopClip);

        // Append Chrome UI display commands
        let chrome_dl = self.build_chrome_display_list((width, height));
        for cmd in chrome_dl.into_iter() {
            dl.push(cmd);
        }

        // Append Scrollbar overlay commands if active
        if let Some((bounds, s_dl)) = self.build_scrollbar_display_list((width, height)) {
            for mut cmd in s_dl.into_iter() {
                match &mut cmd {
                    DisplayCommand::FillRect { rect, .. } => {
                        *rect = Rect::new(
                            rect.x() + bounds.x(),
                            rect.y() + bounds.y(),
                            rect.width(),
                            rect.height(),
                        );
                    }
                    DisplayCommand::FillRoundedRect { rect, .. } => {
                        *rect = Rect::new(
                            rect.x() + bounds.x(),
                            rect.y() + bounds.y(),
                            rect.width(),
                            rect.height(),
                        );
                    }
                    _ => {}
                }
                dl.push(cmd);
            }
        }

        dl
    }
}
