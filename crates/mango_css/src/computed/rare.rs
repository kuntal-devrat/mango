//! Chromium-style grouped rare style structs for [`ComputedStyle`].
//!
//! Moving seldom-used style fields into reference-counted groups (`Arc<Rare*>`)
//! shrinks `size_of::<ComputedStyle>()` drastically, reduces cache misses during
//! layout traversal, and allows zero-copy O(1) inheritance between DOM nodes.

use mango_core::Color;

use crate::values::{
    AlignContent, AlignItems, AlignSelf, Animation, BackgroundRepeat, BackgroundSize, BlendMode,
    BorderCollapse, BorderShape, BorderStyle, BoxDecorationBreak, BoxShadow, BreakInside,
    CaptionSide, ClipPath, ClipRect, ColumnSpan, Contain, ContainerType, ContentItem,
    ContentVisibility, CornerShape, CounterAction, FilterFunction, FlexDirection, FlexWrap,
    FontDisplay, FontFeatureSettings, FontVariationSettings, FrameSizing, GeometryBox, Gradient,
    GridAutoFlow, GridPlacement, GridTrackSize, Hyphens, Isolation, JustifyContent, JustifyItems,
    JustifySelf, Length, LineClamp, MaskComposite, MaskMode, ObjectFit, OverflowWrap, Resize,
    ScrollBehavior, ScrollTimelineAxis, ScrollbarWidth, TableLayout, TextDecorationStyle,
    TextDecorationThickness, TextEmphasisStyle, TextShadow, TextWrap, Transform, Transition,
    WordBreak,
};

/// Seldom-used box styling: shadows, filters, clip-paths, transforms, masks, object-fit.
#[derive(Debug, Clone, PartialEq)]
pub struct RareBoxStyle {
    pub isolation: Isolation,
    pub mask_image: Option<String>,
    pub mask_size: Option<BackgroundSize>,
    pub mask_repeat: Option<BackgroundRepeat>,
    pub mask_position: Option<(Length, Length)>,
    pub mask_composite: MaskComposite,
    pub mask_mode: MaskMode,
    pub box_shadow: Option<BoxShadow>,
    pub box_shadows: Vec<BoxShadow>,
    pub filter: Vec<FilterFunction>,
    pub backdrop_filter: Vec<FilterFunction>,
    pub clip_path: ClipPath,
    pub clip_path_box: GeometryBox,
    pub clip: ClipRect,
    pub corner_shape: [CornerShape; 4],
    pub border_shape: Option<BorderShape>,
    pub box_decoration_break: BoxDecorationBreak,
    pub mix_blend_mode: BlendMode,
    pub background_blend_mode: BlendMode,
    pub background_blend_modes: Vec<BlendMode>,
    pub background_gradient: Option<Gradient>,
    pub transform: Transform,
    pub transform_origin_x: Length,
    pub transform_origin_y: Length,
    pub transform_origin_z: Length,
    pub object_fit: ObjectFit,
    pub object_position: (Length, Length),
    pub aspect_ratio: Option<f32>,
    pub accent_color: Option<Color>,
}

impl Default for RareBoxStyle {
    fn default() -> Self {
        Self {
            isolation: Isolation::Auto,
            mask_image: None,
            mask_size: None,
            mask_repeat: None,
            mask_position: None,
            mask_composite: MaskComposite::Add,
            mask_mode: MaskMode::MatchSource,
            box_shadow: None,
            box_shadows: Vec::new(),
            filter: Vec::new(),
            backdrop_filter: Vec::new(),
            clip_path: ClipPath::None,
            clip_path_box: GeometryBox::BorderBox,
            clip: ClipRect::Auto,
            corner_shape: [CornerShape::Round; 4],
            border_shape: None,
            box_decoration_break: BoxDecorationBreak::Slice,
            mix_blend_mode: BlendMode::Normal,
            background_blend_mode: BlendMode::Normal,
            background_blend_modes: Vec::new(),
            background_gradient: None,
            transform: Transform::default(),
            transform_origin_x: Length::Percent(50.0),
            transform_origin_y: Length::Percent(50.0),
            transform_origin_z: Length::Px(0.0),
            object_fit: ObjectFit::Fill,
            object_position: (Length::Percent(50.0), Length::Percent(50.0)),
            aspect_ratio: None,
            accent_color: None,
        }
    }
}

/// Seldom-used flexbox container/item properties.
#[derive(Debug, Clone, PartialEq)]
pub struct RareFlexStyle {
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub flex_line_count: Option<u32>,
    pub justify_content: JustifyContent,
    pub justify_items: JustifyItems,
    pub justify_self: JustifySelf,
    pub align_items: AlignItems,
    pub align_self: AlignSelf,
    pub align_content: AlignContent,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Length,
    pub row_gap: Length,
    pub column_gap: Length,
    pub has_explicit_row_gap: bool,
    pub has_explicit_column_gap: bool,
    pub order: i32,
}

impl Default for RareFlexStyle {
    fn default() -> Self {
        Self {
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::NoWrap,
            flex_line_count: None,
            justify_content: JustifyContent::Normal,
            justify_items: JustifyItems::Stretch,
            justify_self: JustifySelf::Auto,
            align_items: AlignItems::Normal,
            align_self: AlignSelf::Auto,
            align_content: AlignContent::Normal,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: Length::Auto,
            row_gap: Length::Px(0.0),
            column_gap: Length::Px(0.0),
            has_explicit_row_gap: false,
            has_explicit_column_gap: false,
            order: 0,
        }
    }
}

/// CSS Grid container and item styling.
#[derive(Debug, Clone, PartialEq)]
pub struct RareGridStyle {
    pub grid_template_columns: Vec<GridTrackSize>,
    pub grid_template_rows: Vec<GridTrackSize>,
    pub grid_template_areas: Vec<Vec<String>>,
    pub grid_column_lines: Vec<(String, usize)>,
    pub grid_row_lines: Vec<(String, usize)>,
    pub grid_auto_columns: Vec<GridTrackSize>,
    pub grid_auto_rows: Vec<GridTrackSize>,
    pub grid_auto_flow: GridAutoFlow,
    pub grid_column_start: GridPlacement,
    pub grid_column_end: GridPlacement,
    pub grid_row_start: GridPlacement,
    pub grid_row_end: GridPlacement,
    pub fit_tolerance: Length,
}

impl Default for RareGridStyle {
    fn default() -> Self {
        Self {
            grid_template_columns: Vec::new(),
            grid_template_rows: Vec::new(),
            grid_template_areas: Vec::new(),
            grid_column_lines: Vec::new(),
            grid_row_lines: Vec::new(),
            grid_auto_columns: Vec::new(),
            grid_auto_rows: Vec::new(),
            grid_auto_flow: GridAutoFlow::Row,
            grid_column_start: GridPlacement::Auto,
            grid_column_end: GridPlacement::Auto,
            grid_row_start: GridPlacement::Auto,
            grid_row_end: GridPlacement::Auto,
            fit_tolerance: Length::Em(1.0),
        }
    }
}

/// CSS Animations and Transitions styling.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RareAnimStyle {
    pub transitions: Vec<Transition>,
    pub animations: Vec<Animation>,
    pub will_change: bool,
    pub will_change_properties: Vec<String>,
    pub animation_timeline: Option<String>,
}

/// Seldom-used text/typography and generated content styling.
#[derive(Debug, Clone, PartialEq)]
pub struct RareTextStyle {
    pub text_shadow: Option<TextShadow>,
    pub text_shadows: Vec<TextShadow>,
    pub content: Option<String>,
    pub content_items: Option<Vec<ContentItem>>,
    pub counter_reset: Vec<CounterAction>,
    pub counter_increment: Vec<CounterAction>,
    pub quotes: Option<Vec<(String, String)>>,
    pub text_decoration_style: TextDecorationStyle,
    pub text_decoration_color: Option<Color>,
    pub letter_spacing: Length,
    pub word_spacing: Length,
    pub text_indent: Length,
    pub word_break: WordBreak,
    pub overflow_wrap: OverflowWrap,
    pub hyphens: Hyphens,
    pub text_underline_offset: Length,
    pub text_decoration_thickness: TextDecorationThickness,
    pub text_emphasis_style: TextEmphasisStyle,
    pub text_emphasis_color: Option<Color>,
    pub font_feature_settings: FontFeatureSettings,
    pub font_variation_settings: FontVariationSettings,
    pub line_clamp: LineClamp,
    pub font_display: FontDisplay,
    pub text_wrap: TextWrap,
}

impl Default for RareTextStyle {
    fn default() -> Self {
        Self {
            text_shadow: None,
            text_shadows: Vec::new(),
            content: None,
            content_items: None,
            counter_reset: Vec::new(),
            counter_increment: Vec::new(),
            quotes: None,
            text_decoration_style: TextDecorationStyle::Solid,
            text_decoration_color: None,
            letter_spacing: Length::Px(0.0),
            word_spacing: Length::Px(0.0),
            text_indent: Length::Px(0.0),
            word_break: WordBreak::Normal,
            overflow_wrap: OverflowWrap::Normal,
            hyphens: Hyphens::Manual,
            text_underline_offset: Length::Auto,
            text_decoration_thickness: TextDecorationThickness::Auto,
            text_emphasis_style: TextEmphasisStyle::None,
            text_emphasis_color: None,
            font_feature_settings: FontFeatureSettings::Normal,
            font_variation_settings: FontVariationSettings::Normal,
            line_clamp: LineClamp::None,
            font_display: FontDisplay::Auto,
            text_wrap: TextWrap::default(),
        }
    }
}

/// Seldom-used layout and container features (multi-column, containment, scrollbars, tables, anchor, etc.).
#[derive(Debug, Clone, PartialEq)]
pub struct RareLayoutStyle {
    pub outline_width: f32,
    pub outline_style: BorderStyle,
    pub outline_color: Color,
    pub outline_offset: f32,
    pub inset_block_start: Option<Length>,
    pub inset_block_end: Option<Length>,
    pub inset_inline_start: Option<Length>,
    pub inset_inline_end: Option<Length>,
    pub margin_trim: String,
    pub column_count: Option<usize>,
    pub column_width: Option<Length>,
    pub column_rule_width: Length,
    pub column_rule_style: BorderStyle,
    pub column_rule_color: Color,
    pub column_span: ColumnSpan,
    pub break_inside: BreakInside,
    pub contain: Contain,
    pub contain_intrinsic_width: Option<Length>,
    pub contain_intrinsic_height: Option<Length>,
    pub contain_intrinsic_width_auto: bool,
    pub contain_intrinsic_height_auto: bool,
    pub content_visibility: ContentVisibility,
    pub frame_sizing: FrameSizing,
    pub resize: Resize,
    pub scrollbar_width: ScrollbarWidth,
    pub scrollbar_color: Option<(Color, Color)>,
    pub scroll_behavior: ScrollBehavior,
    pub scroll_snap_type: Option<String>,
    pub container_type: ContainerType,
    pub container_name: Option<String>,
    pub anchor_name: Option<String>,
    pub position_anchor: Option<String>,
    pub position_try_fallbacks: Vec<String>,
    pub scroll_timeline_name: Option<String>,
    pub scroll_timeline_axis: ScrollTimelineAxis,
    pub view_timeline_name: Option<String>,
    pub view_timeline_axis: ScrollTimelineAxis,
    pub view_transition_name: Option<String>,
    pub border_collapse: BorderCollapse,
    pub border_spacing: f32,
    pub table_layout: TableLayout,
    pub caption_side: CaptionSide,
}

impl Default for RareLayoutStyle {
    fn default() -> Self {
        Self {
            outline_width: 0.0,
            outline_style: BorderStyle::None,
            outline_color: Color::TRANSPARENT,
            outline_offset: 0.0,
            inset_block_start: None,
            inset_block_end: None,
            inset_inline_start: None,
            inset_inline_end: None,
            margin_trim: "none".to_string(),
            column_count: None,
            column_width: None,
            column_rule_width: Length::Px(1.0),
            column_rule_style: BorderStyle::None,
            column_rule_color: Color::BLACK,
            column_span: ColumnSpan::None,
            break_inside: BreakInside::Auto,
            contain: Contain::None,
            contain_intrinsic_width: None,
            contain_intrinsic_height: None,
            contain_intrinsic_width_auto: false,
            contain_intrinsic_height_auto: false,
            content_visibility: ContentVisibility::Visible,
            frame_sizing: FrameSizing::Auto,
            resize: Resize::None,
            scrollbar_width: ScrollbarWidth::Auto,
            scrollbar_color: None,
            scroll_behavior: ScrollBehavior::Auto,
            scroll_snap_type: None,
            container_type: ContainerType::Normal,
            container_name: None,
            anchor_name: None,
            position_anchor: None,
            position_try_fallbacks: Vec::new(),
            scroll_timeline_name: None,
            scroll_timeline_axis: ScrollTimelineAxis::default(),
            view_timeline_name: None,
            view_timeline_axis: ScrollTimelineAxis::default(),
            view_transition_name: None,
            border_collapse: BorderCollapse::Separate,
            border_spacing: 0.0,
            table_layout: TableLayout::Auto,
            caption_side: CaptionSide::Top,
        }
    }
}
