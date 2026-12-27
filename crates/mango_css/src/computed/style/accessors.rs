use mango_core::Color;

use crate::values::{
    BorderCollapse, BorderStyle, BoxShadow, BreakInside, CaptionSide, ColumnSpan, Contain,
    ContainerType, ContentVisibility, FontDisplay, FontFeatureSettings, FontVariationSettings,
    Length, LineClamp, Resize, ScrollBehavior, ScrollTimelineAxis, ScrollbarWidth, TableLayout,
    TextDecorationThickness, TextEmphasisStyle, TextShadow, TextWrap, Visibility,
};

use super::ComputedStyle;

impl ComputedStyle {
    #[inline]
    pub fn text_decoration_thickness(&self) -> &TextDecorationThickness {
        static DEFAULT: TextDecorationThickness = TextDecorationThickness::Auto;
        self.rare_text
            .as_ref()
            .map_or(&DEFAULT, |r| &r.text_decoration_thickness)
    }

    #[inline]
    pub fn text_emphasis_style(&self) -> &TextEmphasisStyle {
        static DEFAULT: TextEmphasisStyle = TextEmphasisStyle::None;
        self.rare_text
            .as_ref()
            .map_or(&DEFAULT, |r| &r.text_emphasis_style)
    }

    #[inline]
    pub fn text_emphasis_color(&self) -> Option<Color> {
        self.rare_text.as_ref().and_then(|r| r.text_emphasis_color)
    }

    #[inline]
    pub fn font_feature_settings(&self) -> &FontFeatureSettings {
        static DEFAULT: FontFeatureSettings = FontFeatureSettings::Normal;
        self.rare_text
            .as_ref()
            .map_or(&DEFAULT, |r| &r.font_feature_settings)
    }

    #[inline]
    pub fn font_variation_settings(&self) -> &FontVariationSettings {
        static DEFAULT: FontVariationSettings = FontVariationSettings::Normal;
        self.rare_text
            .as_ref()
            .map_or(&DEFAULT, |r| &r.font_variation_settings)
    }

    #[inline]
    pub fn line_clamp(&self) -> LineClamp {
        self.rare_text
            .as_ref()
            .map_or(LineClamp::None, |r| r.line_clamp)
    }

    #[inline]
    pub fn font_display(&self) -> FontDisplay {
        self.rare_text
            .as_ref()
            .map_or(FontDisplay::Auto, |r| r.font_display)
    }

    #[inline]
    pub fn text_wrap(&self) -> TextWrap {
        self.rare_text
            .as_ref()
            .map_or(TextWrap::default(), |r| r.text_wrap)
    }

    // RareLayoutStyle Getters
    #[inline]
    pub fn outline_width(&self) -> f32 {
        self.rare_layout.as_ref().map_or(0.0, |r| r.outline_width)
    }

    #[inline]
    pub fn outline_style(&self) -> BorderStyle {
        self.rare_layout
            .as_ref()
            .map_or(BorderStyle::None, |r| r.outline_style)
    }

    #[inline]
    pub fn outline_color(&self) -> Color {
        self.rare_layout
            .as_ref()
            .map_or(Color::TRANSPARENT, |r| r.outline_color)
    }

    #[inline]
    pub fn outline_offset(&self) -> f32 {
        self.rare_layout.as_ref().map_or(0.0, |r| r.outline_offset)
    }

    #[inline]
    pub fn inset_block_start(&self) -> Option<Length> {
        self.rare_layout.as_ref().and_then(|r| r.inset_block_start)
    }

    #[inline]
    pub fn inset_block_end(&self) -> Option<Length> {
        self.rare_layout.as_ref().and_then(|r| r.inset_block_end)
    }

    #[inline]
    pub fn inset_inline_start(&self) -> Option<Length> {
        self.rare_layout.as_ref().and_then(|r| r.inset_inline_start)
    }

    #[inline]
    pub fn inset_inline_end(&self) -> Option<Length> {
        self.rare_layout.as_ref().and_then(|r| r.inset_inline_end)
    }

    #[inline]
    pub fn margin_trim(&self) -> &str {
        self.rare_layout.as_ref().map_or("none", |r| &r.margin_trim)
    }

    #[inline]
    pub fn column_count(&self) -> Option<usize> {
        self.rare_layout.as_ref().and_then(|r| r.column_count)
    }

    #[inline]
    pub fn column_width(&self) -> Option<Length> {
        self.rare_layout.as_ref().and_then(|r| r.column_width)
    }

    #[inline]
    pub fn column_rule_width(&self) -> Length {
        self.rare_layout
            .as_ref()
            .map_or(Length::Px(1.0), |r| r.column_rule_width)
    }

    #[inline]
    pub fn column_rule_style(&self) -> BorderStyle {
        self.rare_layout
            .as_ref()
            .map_or(BorderStyle::None, |r| r.column_rule_style)
    }

    #[inline]
    pub fn column_rule_color(&self) -> Color {
        self.rare_layout
            .as_ref()
            .map_or(Color::BLACK, |r| r.column_rule_color)
    }

    #[inline]
    pub fn column_span(&self) -> ColumnSpan {
        self.rare_layout
            .as_ref()
            .map_or(ColumnSpan::None, |r| r.column_span)
    }

    #[inline]
    pub fn break_inside(&self) -> BreakInside {
        self.rare_layout
            .as_ref()
            .map_or(BreakInside::Auto, |r| r.break_inside)
    }

    #[inline]
    pub fn contain(&self) -> Contain {
        self.rare_layout
            .as_ref()
            .map_or(Contain::None, |r| r.contain)
    }

    #[inline]
    pub fn contain_intrinsic_width(&self) -> Option<Length> {
        self.rare_layout
            .as_ref()
            .and_then(|r| r.contain_intrinsic_width)
    }

    #[inline]
    pub fn contain_intrinsic_height(&self) -> Option<Length> {
        self.rare_layout
            .as_ref()
            .and_then(|r| r.contain_intrinsic_height)
    }

    #[inline]
    pub fn contain_intrinsic_width_auto(&self) -> bool {
        self.rare_layout
            .as_ref()
            .is_some_and(|r| r.contain_intrinsic_width_auto)
    }

    #[inline]
    pub fn contain_intrinsic_height_auto(&self) -> bool {
        self.rare_layout
            .as_ref()
            .is_some_and(|r| r.contain_intrinsic_height_auto)
    }

    #[inline]
    pub fn content_visibility(&self) -> ContentVisibility {
        self.rare_layout
            .as_ref()
            .map_or(ContentVisibility::Visible, |r| r.content_visibility)
    }

    #[inline]
    pub fn frame_sizing(&self) -> crate::values::FrameSizing {
        self.rare_layout
            .as_ref()
            .map_or(crate::values::FrameSizing::Auto, |r| r.frame_sizing)
    }

    #[inline]
    pub fn resize(&self) -> Resize {
        self.rare_layout.as_ref().map_or(Resize::None, |r| r.resize)
    }

    #[inline]
    pub fn scrollbar_width(&self) -> ScrollbarWidth {
        self.rare_layout
            .as_ref()
            .map_or(ScrollbarWidth::Auto, |r| r.scrollbar_width)
    }

    #[inline]
    pub fn scrollbar_color(&self) -> Option<(Color, Color)> {
        self.rare_layout.as_ref().and_then(|r| r.scrollbar_color)
    }

    #[inline]
    pub fn scroll_behavior(&self) -> ScrollBehavior {
        self.rare_layout
            .as_ref()
            .map_or(ScrollBehavior::Auto, |r| r.scroll_behavior)
    }

    #[inline]
    pub fn scroll_snap_type(&self) -> Option<&str> {
        self.rare_layout
            .as_ref()
            .and_then(|r| r.scroll_snap_type.as_deref())
    }

    #[inline]
    pub fn container_type(&self) -> ContainerType {
        self.rare_layout
            .as_ref()
            .map_or(ContainerType::Normal, |r| r.container_type)
    }

    #[inline]
    pub fn container_name(&self) -> Option<&str> {
        self.rare_layout
            .as_ref()
            .and_then(|r| r.container_name.as_deref())
    }

    #[inline]
    pub fn anchor_name(&self) -> Option<&str> {
        self.rare_layout
            .as_ref()
            .and_then(|r| r.anchor_name.as_deref())
    }

    #[inline]
    pub fn position_anchor(&self) -> Option<&str> {
        self.rare_layout
            .as_ref()
            .and_then(|r| r.position_anchor.as_deref())
    }

    #[inline]
    pub fn position_try_fallbacks(&self) -> &[String] {
        self.rare_layout
            .as_ref()
            .map_or(&[], |r| &r.position_try_fallbacks)
    }

    #[inline]
    pub fn scroll_timeline_name(&self) -> Option<&str> {
        self.rare_layout
            .as_ref()
            .and_then(|r| r.scroll_timeline_name.as_deref())
    }

    #[inline]
    pub fn scroll_timeline_axis(&self) -> ScrollTimelineAxis {
        self.rare_layout
            .as_ref()
            .map_or(ScrollTimelineAxis::default(), |r| r.scroll_timeline_axis)
    }

    #[inline]
    pub fn view_timeline_name(&self) -> Option<&str> {
        self.rare_layout
            .as_ref()
            .and_then(|r| r.view_timeline_name.as_deref())
    }

    #[inline]
    pub fn view_timeline_axis(&self) -> ScrollTimelineAxis {
        self.rare_layout
            .as_ref()
            .map_or(ScrollTimelineAxis::default(), |r| r.view_timeline_axis)
    }

    #[inline]
    pub fn view_transition_name(&self) -> Option<&str> {
        self.rare_layout
            .as_ref()
            .and_then(|r| r.view_transition_name.as_deref())
    }

    #[inline]
    pub fn border_collapse(&self) -> BorderCollapse {
        self.rare_layout
            .as_ref()
            .map_or(BorderCollapse::Separate, |r| r.border_collapse)
    }

    #[inline]
    pub fn border_spacing(&self) -> f32 {
        self.rare_layout.as_ref().map_or(0.0, |r| r.border_spacing)
    }

    #[inline]
    pub fn table_layout(&self) -> TableLayout {
        self.rare_layout
            .as_ref()
            .map_or(TableLayout::Auto, |r| r.table_layout)
    }

    #[inline]
    pub fn caption_side(&self) -> CaptionSide {
        self.rare_layout
            .as_ref()
            .map_or(CaptionSide::Top, |r| r.caption_side)
    }

    /// Returns the resolved text decoration color (`text_decoration_color` or `color` if unset).
    #[inline]
    pub fn resolved_text_decoration_color(&self) -> Color {
        self.text_decoration_color().unwrap_or(self.color)
    }

    /// Returns all declared text shadows. If `text_shadows` is populated, returns it;
    /// otherwise falls back to `text_shadow` if present.
    #[inline]
    pub fn all_text_shadows(&self) -> &[TextShadow] {
        let shadows = self.text_shadows();
        if !shadows.is_empty() {
            shadows
        } else if let Some(ts) = self.text_shadow() {
            std::slice::from_ref(ts)
        } else {
            &[]
        }
    }

    /// Returns all declared box shadows. If `box_shadows` is populated, returns it;
    /// otherwise falls back to `box_shadow` if present.
    #[inline]
    pub fn all_box_shadows(&self) -> &[BoxShadow] {
        let shadows = self.box_shadows();
        if !shadows.is_empty() {
            shadows
        } else if let Some(bs) = self.box_shadow() {
            std::slice::from_ref(bs)
        } else {
            &[]
        }
    }

    /// Returns the border radii as [top-left, top-right, bottom-right, bottom-left].
    #[inline]
    pub fn border_radius(&self) -> [f32; 4] {
        [
            self.border_top_left_radius,
            self.border_top_right_radius,
            self.border_bottom_right_radius,
            self.border_bottom_left_radius,
        ]
    }

    /// Returns the border radii resolved against an explicit box dimension `(width, height)`.
    /// Percentage radii are computed against `min(width, height)` per CSS Backgrounds and Borders 3.
    #[inline]
    pub fn border_radius_with_size(&self, width: f32, height: f32) -> [f32; 4] {
        let size = width.min(height).max(0.0);
        let (_, vp_h) = crate::values::get_current_viewport();
        let resolve = |len: Length, fallback: f32| -> f32 {
            match len {
                Length::Percent(_) => len
                    .to_px_with_viewport(self.font_size, self.root_font_size, size, vp_h)
                    .max(0.0),
                Length::Px(px) if px > 0.0 => px,
                _ => fallback.max(0.0),
            }
        };
        [
            resolve(self.border_top_left_radius_len, self.border_top_left_radius),
            resolve(
                self.border_top_right_radius_len,
                self.border_top_right_radius,
            ),
            resolve(
                self.border_bottom_right_radius_len,
                self.border_bottom_right_radius,
            ),
            resolve(
                self.border_bottom_left_radius_len,
                self.border_bottom_left_radius,
            ),
        ]
    }

    /// Returns true if any corner has a non-zero border radius.
    #[inline]
    pub fn has_border_radius(&self) -> bool {
        self.border_top_left_radius > 0.0
            || self.border_top_right_radius > 0.0
            || self.border_bottom_right_radius > 0.0
            || self.border_bottom_left_radius > 0.0
            || matches!(self.border_top_left_radius_len, Length::Percent(p) if p > 0.0)
            || matches!(self.border_top_right_radius_len, Length::Percent(p) if p > 0.0)
            || matches!(self.border_bottom_right_radius_len, Length::Percent(p) if p > 0.0)
            || matches!(self.border_bottom_left_radius_len, Length::Percent(p) if p > 0.0)
    }

    /// Returns true if this element should be visually rendered.
    #[inline]
    pub fn is_visible(&self) -> bool {
        self.visibility == Visibility::Visible && self.opacity > 0.0
    }

    /// Returns the active quote delimiters, falling back to Chromium's default `“ ” ‘ ’`.
    pub fn effective_quotes(&self) -> Vec<(String, String)> {
        self.quotes().map(|q| q.to_vec()).unwrap_or_else(|| {
            vec![
                ("“".to_string(), "”".to_string()),
                ("‘".to_string(), "’".to_string()),
            ]
        })
    }
}
