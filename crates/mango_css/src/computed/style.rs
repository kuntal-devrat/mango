//! Definition and default values for [`ComputedStyle`].

use std::collections::HashMap;
use std::sync::Arc;

use mango_core::Color;

use super::rare::{
    RareAnimStyle, RareBoxStyle, RareFlexStyle, RareGridStyle, RareLayoutStyle, RareTextStyle,
};
use crate::values::{
    AlignContent, AlignItems, AlignSelf, Animation, Appearance, BackgroundAttachment,
    BackgroundClip, BackgroundLayer, BackgroundRepeat, BackgroundSize, BlendMode, BorderCollapse,
    BorderImage, BorderStyle, BoxShadow, BoxSizing, BreakInside, CaptionSide, Clear, ClipPath,
    ClipRect, ColumnSpan, Contain, ContainerType, ContentItem, ContentVisibility, CounterAction,
    Cursor, Direction, Display, FilterFunction, FlexDirection, FlexWrap, Float, FontDisplay,
    FontFeatureSettings, FontStyle, FontVariationSettings, FontWeight, Gradient, GridAutoFlow,
    GridPlacement, GridTrackSize, Hyphens, Isolation, JustifyContent, JustifyItems, JustifySelf,
    Length, LineClamp, ListStylePosition, ListStyleType, MaskComposite, MaskMode, ObjectFit,
    Overflow, OverflowWrap, PointerEvents, Position, Resize, ScrollBehavior, ScrollTimelineAxis,
    ScrollbarWidth, TableLayout, TextAlign, TextDecoration, TextDecorationStyle,
    TextDecorationThickness, TextEmphasisStyle, TextOverflow, TextShadow, TextTransform, TextWrap,
    Transform, Transition, UnicodeBidi, UserSelect, Value, VerticalAlign, Visibility, WhiteSpace,
    WordBreak, WritingMode,
};

pub type CustomProperties = im::HashMap<String, Value>;

/// Fully resolved, typed computed styles for a single DOM element.
///
/// Refactored to separate the hot "Dense Core" layout properties from seldom-used
/// "Rare" groups (`Arc<RareBoxStyle>`, `Arc<RareFlexStyle>`, etc.). This drastically
/// reduces memory footprint per node and enables O(1) zero-copy inheritance between DOM nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedStyle {
    pub custom_properties: Arc<CustomProperties>,
    /// Custom properties declared on this element that must not be inherited.
    /// Keeping these out of the shared inherited map avoids cloning the full
    /// page variable table when a descendant overrides one registered value.
    pub local_custom_properties: HashMap<String, Value>,
    pub display: Display,
    pub original_display: Display,
    pub position: Position,
    pub float: Float,
    pub clear: Clear,
    pub color: Color,
    pub fill: Option<Color>,
    pub stroke: Option<Color>,
    pub background_color: Color,
    pub background_image: Option<String>,
    pub background_repeat: BackgroundRepeat,
    pub background_size: BackgroundSize,
    pub background_position: (Length, Length),
    pub background_attachment: BackgroundAttachment,
    pub background_clip: BackgroundClip,
    pub background_layers: Vec<BackgroundLayer>,
    pub border_image: Option<BorderImage>,

    pub font_size: f32,
    pub root_font_size: f32,
    pub font_weight: FontWeight,
    pub font_style: FontStyle,
    pub font_family: String,
    pub line_height: Option<f32>,
    pub text_align: TextAlign,
    pub text_decoration: TextDecoration,
    pub text_transform: TextTransform,
    pub direction: Direction,
    pub unicode_bidi: UnicodeBidi,

    pub width: Length,
    pub height: Length,
    pub min_width: Length,
    pub max_width: Length,
    pub min_height: Length,
    pub max_height: Length,

    pub margin_top: Length,
    pub margin_right: Length,
    pub margin_bottom: Length,
    pub margin_left: Length,

    pub padding_top: Length,
    pub padding_right: Length,
    pub padding_bottom: Length,
    pub padding_left: Length,

    pub border_top_width: f32,
    pub border_right_width: f32,
    pub border_bottom_width: f32,
    pub border_left_width: f32,

    pub border_top_color: Color,
    pub border_right_color: Color,
    pub border_bottom_color: Color,
    pub border_left_color: Color,

    pub border_top_style: BorderStyle,
    pub border_right_style: BorderStyle,
    pub border_bottom_style: BorderStyle,
    pub border_left_style: BorderStyle,

    pub top: Length,
    pub right: Length,
    pub bottom: Length,
    pub left: Length,

    pub box_sizing: BoxSizing,
    pub z_index: Option<i32>,

    pub overflow_x: Overflow,
    pub overflow_y: Overflow,
    pub visibility: Visibility,
    pub opacity: f32,
    pub border_top_left_radius: f32,
    pub border_top_right_radius: f32,
    pub border_bottom_right_radius: f32,
    pub border_bottom_left_radius: f32,
    pub border_top_left_radius_len: Length,
    pub border_top_right_radius_len: Length,
    pub border_bottom_right_radius_len: Length,
    pub border_bottom_left_radius_len: Length,
    pub white_space: WhiteSpace,
    pub text_overflow: TextOverflow,
    pub list_style_type: ListStyleType,
    pub list_style_position: ListStylePosition,
    pub cursor: Cursor,
    pub vertical_align: VerticalAlign,
    pub writing_mode: WritingMode,
    pub appearance: Appearance,
    pub pointer_events: PointerEvents,
    pub user_select: UserSelect,

    // Seldom-used grouped styles (Chromium/Servo-grade zero-copy CoW)
    pub rare_box: Option<Arc<RareBoxStyle>>,
    pub rare_flex: Option<Arc<RareFlexStyle>>,
    pub rare_grid: Option<Arc<RareGridStyle>>,
    pub rare_animation: Option<Arc<RareAnimStyle>>,
    pub rare_text: Option<Arc<RareTextStyle>>,
    pub rare_layout: Option<Arc<RareLayoutStyle>>,
}

impl ComputedStyle {
    // CoW Mutators
    #[inline]
    pub fn rare_box_mut(&mut self) -> &mut RareBoxStyle {
        self.rare_box
            .get_or_insert_with(|| Arc::new(RareBoxStyle::default()));
        Arc::make_mut(self.rare_box.as_mut().unwrap())
    }

    #[inline]
    pub fn rare_flex_mut(&mut self) -> &mut RareFlexStyle {
        self.rare_flex
            .get_or_insert_with(|| Arc::new(RareFlexStyle::default()));
        Arc::make_mut(self.rare_flex.as_mut().unwrap())
    }

    #[inline]
    pub fn rare_grid_mut(&mut self) -> &mut RareGridStyle {
        self.rare_grid
            .get_or_insert_with(|| Arc::new(RareGridStyle::default()));
        Arc::make_mut(self.rare_grid.as_mut().unwrap())
    }

    #[inline]
    pub fn rare_animation_mut(&mut self) -> &mut RareAnimStyle {
        self.rare_animation
            .get_or_insert_with(|| Arc::new(RareAnimStyle::default()));
        Arc::make_mut(self.rare_animation.as_mut().unwrap())
    }

    #[inline]
    pub fn rare_text_mut(&mut self) -> &mut RareTextStyle {
        self.rare_text
            .get_or_insert_with(|| Arc::new(RareTextStyle::default()));
        Arc::make_mut(self.rare_text.as_mut().unwrap())
    }

    #[inline]
    pub fn rare_layout_mut(&mut self) -> &mut RareLayoutStyle {
        self.rare_layout
            .get_or_insert_with(|| Arc::new(RareLayoutStyle::default()));
        Arc::make_mut(self.rare_layout.as_mut().unwrap())
    }

    // RareBoxStyle Getters
    #[inline]
    pub fn isolation(&self) -> Isolation {
        self.rare_box
            .as_ref()
            .map_or(Isolation::Auto, |r| r.isolation)
    }

    #[inline]
    pub fn mask_image(&self) -> Option<&str> {
        self.rare_box.as_ref().and_then(|r| r.mask_image.as_deref())
    }

    #[inline]
    pub fn mask_size(&self) -> Option<BackgroundSize> {
        self.rare_box.as_ref().and_then(|r| r.mask_size)
    }

    #[inline]
    pub fn mask_repeat(&self) -> Option<BackgroundRepeat> {
        self.rare_box.as_ref().and_then(|r| r.mask_repeat)
    }

    #[inline]
    pub fn mask_position(&self) -> Option<(Length, Length)> {
        self.rare_box.as_ref().and_then(|r| r.mask_position)
    }

    #[inline]
    pub fn mask_composite(&self) -> MaskComposite {
        self.rare_box
            .as_ref()
            .map_or(MaskComposite::Add, |r| r.mask_composite)
    }

    #[inline]
    pub fn mask_mode(&self) -> MaskMode {
        self.rare_box
            .as_ref()
            .map_or(MaskMode::MatchSource, |r| r.mask_mode)
    }

    #[inline]
    pub fn box_shadow(&self) -> Option<&BoxShadow> {
        self.rare_box.as_ref().and_then(|r| r.box_shadow.as_ref())
    }

    #[inline]
    pub fn box_shadows(&self) -> &[BoxShadow] {
        self.rare_box.as_ref().map_or(&[], |r| &r.box_shadows)
    }

    #[inline]
    pub fn filter(&self) -> &[FilterFunction] {
        self.rare_box.as_ref().map_or(&[], |r| &r.filter)
    }

    #[inline]
    pub fn backdrop_filter(&self) -> &[FilterFunction] {
        self.rare_box.as_ref().map_or(&[], |r| &r.backdrop_filter)
    }

    #[inline]
    pub fn clip_path(&self) -> &ClipPath {
        static DEFAULT: ClipPath = ClipPath::None;
        self.rare_box.as_ref().map_or(&DEFAULT, |r| &r.clip_path)
    }

    #[inline]
    pub fn clip(&self) -> ClipRect {
        self.rare_box.as_ref().map_or(ClipRect::Auto, |r| r.clip)
    }

    #[inline]
    pub fn mix_blend_mode(&self) -> BlendMode {
        self.rare_box
            .as_ref()
            .map_or(BlendMode::Normal, |r| r.mix_blend_mode)
    }

    #[inline]
    pub fn background_blend_mode(&self) -> BlendMode {
        self.rare_box
            .as_ref()
            .map_or(BlendMode::Normal, |r| r.background_blend_mode)
    }

    #[inline]
    pub fn background_gradient(&self) -> Option<&Gradient> {
        self.rare_box
            .as_ref()
            .and_then(|r| r.background_gradient.as_ref())
    }

    #[inline]
    pub fn transform(&self) -> &Transform {
        static DEFAULT: std::sync::OnceLock<Transform> = std::sync::OnceLock::new();
        let d = DEFAULT.get_or_init(Transform::default);
        self.rare_box.as_ref().map_or(d, |r| &r.transform)
    }

    #[inline]
    pub fn transform_origin_x(&self) -> Length {
        self.rare_box
            .as_ref()
            .map_or(Length::Percent(50.0), |r| r.transform_origin_x)
    }

    #[inline]
    pub fn transform_origin_y(&self) -> Length {
        self.rare_box
            .as_ref()
            .map_or(Length::Percent(50.0), |r| r.transform_origin_y)
    }

    #[inline]
    pub fn transform_origin_z(&self) -> Length {
        self.rare_box
            .as_ref()
            .map_or(Length::Px(0.0), |r| r.transform_origin_z)
    }

    #[inline]
    pub fn object_fit(&self) -> ObjectFit {
        self.rare_box
            .as_ref()
            .map_or(ObjectFit::Fill, |r| r.object_fit)
    }

    #[inline]
    pub fn object_position(&self) -> (Length, Length) {
        self.rare_box
            .as_ref()
            .map_or((Length::Percent(50.0), Length::Percent(50.0)), |r| {
                r.object_position
            })
    }

    #[inline]
    pub fn aspect_ratio(&self) -> Option<f32> {
        self.rare_box.as_ref().and_then(|r| r.aspect_ratio)
    }

    #[inline]
    pub fn accent_color(&self) -> Option<Color> {
        self.rare_box.as_ref().and_then(|r| r.accent_color)
    }

    // RareFlexStyle Getters
    #[inline]
    pub fn flex_direction(&self) -> FlexDirection {
        self.rare_flex
            .as_ref()
            .map_or(FlexDirection::Row, |r| r.flex_direction)
    }

    #[inline]
    pub fn flex_wrap(&self) -> FlexWrap {
        self.rare_flex
            .as_ref()
            .map_or(FlexWrap::NoWrap, |r| r.flex_wrap)
    }

    #[inline]
    pub fn flex_line_count(&self) -> Option<u32> {
        self.rare_flex.as_ref().and_then(|r| r.flex_line_count)
    }

    #[inline]
    pub fn justify_content(&self) -> JustifyContent {
        self.rare_flex
            .as_ref()
            .map_or(JustifyContent::Normal, |r| r.justify_content)
    }

    #[inline]
    pub fn justify_items(&self) -> JustifyItems {
        self.rare_flex
            .as_ref()
            .map_or(JustifyItems::Stretch, |r| r.justify_items)
    }

    #[inline]
    pub fn justify_self(&self) -> JustifySelf {
        self.rare_flex
            .as_ref()
            .map_or(JustifySelf::Auto, |r| r.justify_self)
    }

    #[inline]
    pub fn align_items(&self) -> AlignItems {
        self.rare_flex
            .as_ref()
            .map_or(AlignItems::Normal, |r| r.align_items)
    }

    #[inline]
    pub fn align_self(&self) -> AlignSelf {
        self.rare_flex
            .as_ref()
            .map_or(AlignSelf::Auto, |r| r.align_self)
    }

    #[inline]
    pub fn align_content(&self) -> AlignContent {
        self.rare_flex
            .as_ref()
            .map_or(AlignContent::Normal, |r| r.align_content)
    }

    #[inline]
    pub fn flex_grow(&self) -> f32 {
        self.rare_flex.as_ref().map_or(0.0, |r| r.flex_grow)
    }

    #[inline]
    pub fn flex_shrink(&self) -> f32 {
        self.rare_flex.as_ref().map_or(1.0, |r| r.flex_shrink)
    }

    #[inline]
    pub fn flex_basis(&self) -> Length {
        self.rare_flex
            .as_ref()
            .map_or(Length::Auto, |r| r.flex_basis)
    }

    #[inline]
    pub fn row_gap(&self) -> Length {
        self.rare_flex
            .as_ref()
            .map_or(Length::Px(0.0), |r| r.row_gap)
    }

    #[inline]
    pub fn column_gap(&self) -> Length {
        self.rare_flex
            .as_ref()
            .map_or(Length::Px(0.0), |r| r.column_gap)
    }

    #[inline]
    pub fn order(&self) -> i32 {
        self.rare_flex.as_ref().map_or(0, |r| r.order)
    }

    // RareGridStyle Getters
    #[inline]
    pub fn grid_template_columns(&self) -> &[GridTrackSize] {
        self.rare_grid
            .as_ref()
            .map_or(&[], |r| &r.grid_template_columns)
    }

    #[inline]
    pub fn grid_template_rows(&self) -> &[GridTrackSize] {
        self.rare_grid
            .as_ref()
            .map_or(&[], |r| &r.grid_template_rows)
    }

    #[inline]
    pub fn grid_template_areas(&self) -> &[Vec<String>] {
        self.rare_grid
            .as_ref()
            .map_or(&[], |r| &r.grid_template_areas)
    }

    #[inline]
    pub fn grid_column_lines(&self) -> &[(String, usize)] {
        self.rare_grid
            .as_ref()
            .map_or(&[], |r| &r.grid_column_lines)
    }

    #[inline]
    pub fn grid_row_lines(&self) -> &[(String, usize)] {
        self.rare_grid.as_ref().map_or(&[], |r| &r.grid_row_lines)
    }

    #[inline]
    pub fn grid_auto_flow(&self) -> GridAutoFlow {
        self.rare_grid
            .as_ref()
            .map_or(GridAutoFlow::Row, |r| r.grid_auto_flow)
    }

    #[inline]
    pub fn grid_column_start(&self) -> &GridPlacement {
        static DEFAULT: GridPlacement = GridPlacement::Auto;
        self.rare_grid
            .as_ref()
            .map_or(&DEFAULT, |r| &r.grid_column_start)
    }

    #[inline]
    pub fn grid_column_end(&self) -> &GridPlacement {
        static DEFAULT: GridPlacement = GridPlacement::Auto;
        self.rare_grid
            .as_ref()
            .map_or(&DEFAULT, |r| &r.grid_column_end)
    }

    #[inline]
    pub fn grid_row_start(&self) -> &GridPlacement {
        static DEFAULT: GridPlacement = GridPlacement::Auto;
        self.rare_grid
            .as_ref()
            .map_or(&DEFAULT, |r| &r.grid_row_start)
    }

    #[inline]
    pub fn grid_row_end(&self) -> &GridPlacement {
        static DEFAULT: GridPlacement = GridPlacement::Auto;
        self.rare_grid
            .as_ref()
            .map_or(&DEFAULT, |r| &r.grid_row_end)
    }

    // RareAnimStyle Getters
    #[inline]
    pub fn transitions(&self) -> &[Transition] {
        self.rare_animation.as_ref().map_or(&[], |r| &r.transitions)
    }

    #[inline]
    pub fn animations(&self) -> &[Animation] {
        self.rare_animation.as_ref().map_or(&[], |r| &r.animations)
    }

    #[inline]
    pub fn will_change(&self) -> bool {
        self.rare_animation
            .as_ref()
            .map_or(false, |r| r.will_change)
    }

    #[inline]
    pub fn will_change_properties(&self) -> &[String] {
        self.rare_animation
            .as_ref()
            .map_or(&[], |r| &r.will_change_properties)
    }

    #[inline]
    pub fn animation_timeline(&self) -> Option<&str> {
        self.rare_animation
            .as_ref()
            .and_then(|r| r.animation_timeline.as_deref())
    }

    // RareTextStyle Getters
    #[inline]
    pub fn text_shadow(&self) -> Option<&TextShadow> {
        self.rare_text.as_ref().and_then(|r| r.text_shadow.as_ref())
    }

    #[inline]
    pub fn text_shadows(&self) -> &[TextShadow] {
        self.rare_text.as_ref().map_or(&[], |r| &r.text_shadows)
    }

    #[inline]
    pub fn content(&self) -> Option<&str> {
        self.rare_text.as_ref().and_then(|r| r.content.as_deref())
    }

    #[inline]
    pub fn content_items(&self) -> Option<&[ContentItem]> {
        self.rare_text
            .as_ref()
            .and_then(|r| r.content_items.as_deref())
    }

    #[inline]
    pub fn counter_reset(&self) -> &[CounterAction] {
        self.rare_text.as_ref().map_or(&[], |r| &r.counter_reset)
    }

    #[inline]
    pub fn counter_increment(&self) -> &[CounterAction] {
        self.rare_text
            .as_ref()
            .map_or(&[], |r| &r.counter_increment)
    }

    #[inline]
    pub fn quotes(&self) -> Option<&[(String, String)]> {
        self.rare_text.as_ref().and_then(|r| r.quotes.as_deref())
    }

    #[inline]
    pub fn text_decoration_style(&self) -> TextDecorationStyle {
        self.rare_text
            .as_ref()
            .map_or(TextDecorationStyle::Solid, |r| r.text_decoration_style)
    }

    #[inline]
    pub fn text_decoration_color(&self) -> Option<Color> {
        self.rare_text
            .as_ref()
            .and_then(|r| r.text_decoration_color)
    }

    #[inline]
    pub fn letter_spacing(&self) -> Length {
        self.rare_text
            .as_ref()
            .map_or(Length::Px(0.0), |r| r.letter_spacing)
    }

    #[inline]
    pub fn word_spacing(&self) -> Length {
        self.rare_text
            .as_ref()
            .map_or(Length::Px(0.0), |r| r.word_spacing)
    }

    #[inline]
    pub fn text_indent(&self) -> Length {
        self.rare_text
            .as_ref()
            .map_or(Length::Px(0.0), |r| r.text_indent)
    }

    #[inline]
    pub fn word_break(&self) -> WordBreak {
        self.rare_text
            .as_ref()
            .map_or(WordBreak::Normal, |r| r.word_break)
    }

    #[inline]
    pub fn overflow_wrap(&self) -> OverflowWrap {
        self.rare_text
            .as_ref()
            .map_or(OverflowWrap::Normal, |r| r.overflow_wrap)
    }

    #[inline]
    pub fn hyphens(&self) -> Hyphens {
        self.rare_text
            .as_ref()
            .map_or(Hyphens::Manual, |r| r.hyphens)
    }

    #[inline]
    pub fn text_underline_offset(&self) -> Length {
        self.rare_text
            .as_ref()
            .map_or(Length::Auto, |r| r.text_underline_offset)
    }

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
    pub fn content_visibility(&self) -> ContentVisibility {
        self.rare_layout
            .as_ref()
            .map_or(ContentVisibility::Visible, |r| r.content_visibility)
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
        let resolve = |len: Length, fallback: f32| -> f32 {
            match len {
                Length::Percent(_) => len
                    .to_px_with_viewport(self.font_size, self.root_font_size, size, size)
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

impl Default for ComputedStyle {
    fn default() -> Self {
        Self {
            custom_properties: Arc::new(im::HashMap::new()),
            local_custom_properties: HashMap::new(),
            display: Display::Inline,
            original_display: Display::Inline,
            position: Position::Static,
            float: Float::None,
            clear: Clear::None,
            color: Color::BLACK,
            fill: None,
            stroke: None,
            background_color: Color::TRANSPARENT,
            background_image: None,
            background_repeat: BackgroundRepeat::Repeat,
            background_size: BackgroundSize::Auto,
            background_position: (Length::Px(0.0), Length::Px(0.0)),
            background_attachment: BackgroundAttachment::Scroll,
            background_clip: BackgroundClip::BorderBox,
            background_layers: Vec::new(),
            border_image: None,

            font_size: 16.0,
            root_font_size: 16.0,
            font_weight: FontWeight::Normal,
            font_style: FontStyle::Normal,
            font_family: "serif".to_string(),
            line_height: None,
            text_align: TextAlign::Start,
            text_decoration: TextDecoration::None,
            text_transform: TextTransform::None,
            direction: Direction::Ltr,
            unicode_bidi: UnicodeBidi::Normal,

            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::Auto,
            max_width: Length::Auto,
            min_height: Length::Auto,
            max_height: Length::Auto,

            margin_top: Length::Px(0.0),
            margin_right: Length::Px(0.0),
            margin_bottom: Length::Px(0.0),
            margin_left: Length::Px(0.0),

            padding_top: Length::Px(0.0),
            padding_right: Length::Px(0.0),
            padding_bottom: Length::Px(0.0),
            padding_left: Length::Px(0.0),

            border_top_width: 0.0,
            border_right_width: 0.0,
            border_bottom_width: 0.0,
            border_left_width: 0.0,

            border_top_color: Color::BLACK,
            border_right_color: Color::BLACK,
            border_bottom_color: Color::BLACK,
            border_left_color: Color::BLACK,

            border_top_style: BorderStyle::None,
            border_right_style: BorderStyle::None,
            border_bottom_style: BorderStyle::None,
            border_left_style: BorderStyle::None,

            top: Length::Auto,
            right: Length::Auto,
            bottom: Length::Auto,
            left: Length::Auto,

            box_sizing: BoxSizing::ContentBox,
            z_index: None,

            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
            visibility: Visibility::Visible,
            opacity: 1.0,
            border_top_left_radius: 0.0,
            border_top_right_radius: 0.0,
            border_bottom_right_radius: 0.0,
            border_bottom_left_radius: 0.0,
            border_top_left_radius_len: Length::Px(0.0),
            border_top_right_radius_len: Length::Px(0.0),
            border_bottom_right_radius_len: Length::Px(0.0),
            border_bottom_left_radius_len: Length::Px(0.0),
            white_space: WhiteSpace::Normal,
            text_overflow: TextOverflow::Clip,
            list_style_type: ListStyleType::Disc,
            list_style_position: ListStylePosition::Outside,
            cursor: Cursor::Auto,
            vertical_align: VerticalAlign::Baseline,
            writing_mode: WritingMode::HorizontalTb,
            appearance: Appearance::Auto,
            pointer_events: PointerEvents::Auto,
            user_select: UserSelect::Auto,

            rare_box: None,
            rare_flex: None,
            rare_grid: None,
            rare_animation: None,
            rare_text: None,
            rare_layout: None,
        }
    }
}
