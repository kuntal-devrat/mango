//! Layout, box model, flexbox, grid, tables, and cursor enums.

use crate::values::length::Length;

/// CSS `display` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Display {
    #[default]
    Inline,
    Block,
    InlineBlock,
    Flex,
    InlineFlex,
    Grid,
    InlineGrid,
    GridLanes,
    InlineGridLanes,
    FlowRoot,
    Contents,
    Table,
    InlineTable,
    TableRow,
    TableCell,
    TableCaption,
    ListItem,
    Ruby,
    RubyBase,
    RubyText,
    TableRowGroup,
    TableHeaderGroup,
    TableFooterGroup,
    TableColumn,
    TableColumnGroup,
    None,
}

impl Display {
    /// Returns `true` if this display value represents an inline-level box.
    #[inline]
    pub fn is_inline_level(&self) -> bool {
        matches!(
            self,
            Display::Inline
                | Display::InlineBlock
                | Display::InlineFlex
                | Display::InlineGrid
                | Display::InlineGridLanes
                | Display::InlineTable
                | Display::Ruby
                | Display::RubyBase
                | Display::RubyText
        )
    }
}

/// CSS `position` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

/// CSS `float` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Float {
    #[default]
    None,
    Left,
    Right,
    InlineStart,
    InlineEnd,
}

/// CSS `clear` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Clear {
    #[default]
    None,
    Left,
    Right,
    Both,
    InlineStart,
    InlineEnd,
}

/// CSS `box-sizing` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoxSizing {
    #[default]
    ContentBox,
    BorderBox,
}

/// CSS `frame-sizing` property values (CSS Sizing Level 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrameSizing {
    #[default]
    Auto,
    ContentWidth,
    ContentHeight,
    ContentInlineSize,
    ContentBlockSize,
}

impl FrameSizing {
    #[inline]
    pub fn as_str(self) -> &'static str {
        match self {
            FrameSizing::Auto => "auto",
            FrameSizing::ContentWidth => "content-width",
            FrameSizing::ContentHeight => "content-height",
            FrameSizing::ContentInlineSize => "content-inline-size",
            FrameSizing::ContentBlockSize => "content-block-size",
        }
    }

    #[inline]
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "auto" => Some(FrameSizing::Auto),
            "content-width" => Some(FrameSizing::ContentWidth),
            "content-height" => Some(FrameSizing::ContentHeight),
            "content-inline-size" => Some(FrameSizing::ContentInlineSize),
            "content-block-size" => Some(FrameSizing::ContentBlockSize),
            _ => None,
        }
    }
}

/// CSS `appearance` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    #[default]
    Auto,
    None,
    Base,
    BaseSelect,
}

impl Appearance {
    #[inline]
    pub fn is_none_or_base(&self) -> bool {
        matches!(
            self,
            Appearance::None | Appearance::Base | Appearance::BaseSelect
        )
    }
}

/// CSS `flex-direction` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlexDirection {
    #[default]
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

/// CSS `flex-wrap` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
    Balance,
    WrapReverseBalance,
}

impl FlexWrap {
    /// Returns `true` if this wrap value enables multi-line wrapping.
    #[inline]
    pub fn is_wrap(&self) -> bool {
        !matches!(self, FlexWrap::NoWrap)
    }

    /// Returns `true` if this wrap value reverses the cross axis line placement.
    #[inline]
    pub fn is_reverse(&self) -> bool {
        matches!(self, FlexWrap::WrapReverse | FlexWrap::WrapReverseBalance)
    }

    /// Returns `true` if this wrap value balances line lengths.
    #[inline]
    pub fn is_balanced(&self) -> bool {
        matches!(self, FlexWrap::Balance | FlexWrap::WrapReverseBalance)
    }
}

/// CSS `justify-content` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JustifyContent {
    #[default]
    Normal,
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Start,
    End,
    Left,
    Right,
}

/// CSS `justify-items` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JustifyItems {
    #[default]
    Normal,
    Stretch,
    FlexStart,
    FlexEnd,
    Start,
    End,
    Center,
    Baseline,
    LastBaseline,
    SelfStart,
    SelfEnd,
    Left,
    Right,
    SafeCenter,
    SafeFlexStart,
    SafeFlexEnd,
    SafeStart,
    SafeEnd,
    SafeSelfStart,
    SafeSelfEnd,
    SafeLeft,
    SafeRight,
    UnsafeCenter,
    UnsafeFlexStart,
    UnsafeFlexEnd,
    UnsafeStart,
    UnsafeEnd,
    UnsafeSelfStart,
    UnsafeSelfEnd,
    UnsafeLeft,
    UnsafeRight,
}

impl JustifyItems {
    pub fn as_str(self) -> &'static str {
        match self {
            JustifyItems::Normal => "normal",
            JustifyItems::Stretch => "stretch",
            JustifyItems::FlexStart => "flex-start",
            JustifyItems::FlexEnd => "flex-end",
            JustifyItems::Start => "start",
            JustifyItems::End => "end",
            JustifyItems::Center => "center",
            JustifyItems::Baseline => "baseline",
            JustifyItems::LastBaseline => "last baseline",
            JustifyItems::SelfStart => "self-start",
            JustifyItems::SelfEnd => "self-end",
            JustifyItems::Left => "left",
            JustifyItems::Right => "right",
            JustifyItems::SafeCenter => "safe center",
            JustifyItems::SafeFlexStart => "safe flex-start",
            JustifyItems::SafeFlexEnd => "safe flex-end",
            JustifyItems::SafeStart => "safe start",
            JustifyItems::SafeEnd => "safe end",
            JustifyItems::SafeSelfStart => "safe self-start",
            JustifyItems::SafeSelfEnd => "safe self-end",
            JustifyItems::SafeLeft => "safe left",
            JustifyItems::SafeRight => "safe right",
            JustifyItems::UnsafeCenter => "unsafe center",
            JustifyItems::UnsafeFlexStart => "unsafe flex-start",
            JustifyItems::UnsafeFlexEnd => "unsafe flex-end",
            JustifyItems::UnsafeStart => "unsafe start",
            JustifyItems::UnsafeEnd => "unsafe end",
            JustifyItems::UnsafeSelfStart => "unsafe self-start",
            JustifyItems::UnsafeSelfEnd => "unsafe self-end",
            JustifyItems::UnsafeLeft => "unsafe left",
            JustifyItems::UnsafeRight => "unsafe right",
        }
    }

    pub fn as_computed_str(self) -> &'static str {
        match self {
            JustifyItems::FlexStart => "flow-start",
            JustifyItems::FlexEnd => "flow-end",
            JustifyItems::SafeFlexStart => "safe flow-start",
            JustifyItems::SafeFlexEnd => "safe flow-end",
            JustifyItems::UnsafeFlexStart => "unsafe flow-start",
            JustifyItems::UnsafeFlexEnd => "unsafe flow-end",
            other => other.as_str(),
        }
    }
}

/// CSS `justify-self` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JustifySelf {
    #[default]
    Auto,
    Normal,
    Stretch,
    FlexStart,
    FlexEnd,
    Start,
    End,
    Center,
    Baseline,
    LastBaseline,
    SelfStart,
    SelfEnd,
    Left,
    Right,
    SafeCenter,
    SafeFlexStart,
    SafeFlexEnd,
    SafeStart,
    SafeEnd,
    SafeSelfStart,
    SafeSelfEnd,
    SafeLeft,
    SafeRight,
    UnsafeCenter,
    UnsafeFlexStart,
    UnsafeFlexEnd,
    UnsafeStart,
    UnsafeEnd,
    UnsafeSelfStart,
    UnsafeSelfEnd,
    UnsafeLeft,
    UnsafeRight,
}

impl JustifySelf {
    pub fn as_str(self) -> &'static str {
        match self {
            JustifySelf::Auto => "auto",
            JustifySelf::Normal => "normal",
            JustifySelf::Stretch => "stretch",
            JustifySelf::FlexStart => "flex-start",
            JustifySelf::FlexEnd => "flex-end",
            JustifySelf::Start => "start",
            JustifySelf::End => "end",
            JustifySelf::Center => "center",
            JustifySelf::Baseline => "baseline",
            JustifySelf::LastBaseline => "last baseline",
            JustifySelf::SelfStart => "self-start",
            JustifySelf::SelfEnd => "self-end",
            JustifySelf::Left => "left",
            JustifySelf::Right => "right",
            JustifySelf::SafeCenter => "safe center",
            JustifySelf::SafeFlexStart => "safe flex-start",
            JustifySelf::SafeFlexEnd => "safe flex-end",
            JustifySelf::SafeStart => "safe start",
            JustifySelf::SafeEnd => "safe end",
            JustifySelf::SafeSelfStart => "safe self-start",
            JustifySelf::SafeSelfEnd => "safe self-end",
            JustifySelf::SafeLeft => "safe left",
            JustifySelf::SafeRight => "safe right",
            JustifySelf::UnsafeCenter => "unsafe center",
            JustifySelf::UnsafeFlexStart => "unsafe flex-start",
            JustifySelf::UnsafeFlexEnd => "unsafe flex-end",
            JustifySelf::UnsafeStart => "unsafe start",
            JustifySelf::UnsafeEnd => "unsafe end",
            JustifySelf::UnsafeSelfStart => "unsafe self-start",
            JustifySelf::UnsafeSelfEnd => "unsafe self-end",
            JustifySelf::UnsafeLeft => "unsafe left",
            JustifySelf::UnsafeRight => "unsafe right",
        }
    }

    pub fn as_computed_str(self) -> &'static str {
        match self {
            JustifySelf::FlexStart => "flow-start",
            JustifySelf::FlexEnd => "flow-end",
            JustifySelf::SafeFlexStart => "safe flow-start",
            JustifySelf::SafeFlexEnd => "safe flow-end",
            JustifySelf::UnsafeFlexStart => "unsafe flow-start",
            JustifySelf::UnsafeFlexEnd => "unsafe flow-end",
            other => other.as_str(),
        }
    }
}

/// CSS `align-items` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignItems {
    #[default]
    Normal,
    Stretch,
    FlexStart,
    FlexEnd,
    Start,
    End,
    Center,
    Baseline,
    LastBaseline,
    SelfStart,
    SelfEnd,
    SafeCenter,
    SafeFlexStart,
    SafeFlexEnd,
    SafeStart,
    SafeEnd,
    SafeSelfStart,
    SafeSelfEnd,
    UnsafeCenter,
    UnsafeFlexStart,
    UnsafeFlexEnd,
    UnsafeStart,
    UnsafeEnd,
    UnsafeSelfStart,
    UnsafeSelfEnd,
}

impl AlignItems {
    pub fn as_str(self) -> &'static str {
        match self {
            AlignItems::Normal => "normal",
            AlignItems::Stretch => "stretch",
            AlignItems::FlexStart => "flex-start",
            AlignItems::FlexEnd => "flex-end",
            AlignItems::Start => "start",
            AlignItems::End => "end",
            AlignItems::Center => "center",
            AlignItems::Baseline => "baseline",
            AlignItems::LastBaseline => "last baseline",
            AlignItems::SelfStart => "self-start",
            AlignItems::SelfEnd => "self-end",
            AlignItems::SafeCenter => "safe center",
            AlignItems::SafeFlexStart => "safe flex-start",
            AlignItems::SafeFlexEnd => "safe flex-end",
            AlignItems::SafeStart => "safe start",
            AlignItems::SafeEnd => "safe end",
            AlignItems::SafeSelfStart => "safe self-start",
            AlignItems::SafeSelfEnd => "safe self-end",
            AlignItems::UnsafeCenter => "unsafe center",
            AlignItems::UnsafeFlexStart => "unsafe flex-start",
            AlignItems::UnsafeFlexEnd => "unsafe flex-end",
            AlignItems::UnsafeStart => "unsafe start",
            AlignItems::UnsafeEnd => "unsafe end",
            AlignItems::UnsafeSelfStart => "unsafe self-start",
            AlignItems::UnsafeSelfEnd => "unsafe self-end",
        }
    }

    pub fn as_computed_str(self) -> &'static str {
        match self {
            AlignItems::FlexStart => "flow-start",
            AlignItems::FlexEnd => "flow-end",
            AlignItems::SafeFlexStart => "safe flow-start",
            AlignItems::SafeFlexEnd => "safe flow-end",
            AlignItems::UnsafeFlexStart => "unsafe flow-start",
            AlignItems::UnsafeFlexEnd => "unsafe flow-end",
            other => other.as_str(),
        }
    }
}

/// CSS `align-self` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignSelf {
    #[default]
    Auto,
    Normal,
    Stretch,
    FlexStart,
    FlexEnd,
    Start,
    End,
    Center,
    Baseline,
    LastBaseline,
    SelfStart,
    SelfEnd,
    SafeCenter,
    SafeFlexStart,
    SafeFlexEnd,
    SafeStart,
    SafeEnd,
    SafeSelfStart,
    SafeSelfEnd,
    UnsafeCenter,
    UnsafeFlexStart,
    UnsafeFlexEnd,
    UnsafeStart,
    UnsafeEnd,
    UnsafeSelfStart,
    UnsafeSelfEnd,
}

impl AlignSelf {
    pub fn as_str(self) -> &'static str {
        match self {
            AlignSelf::Auto => "auto",
            AlignSelf::Normal => "normal",
            AlignSelf::Stretch => "stretch",
            AlignSelf::FlexStart => "flex-start",
            AlignSelf::FlexEnd => "flex-end",
            AlignSelf::Start => "start",
            AlignSelf::End => "end",
            AlignSelf::Center => "center",
            AlignSelf::Baseline => "baseline",
            AlignSelf::LastBaseline => "last baseline",
            AlignSelf::SelfStart => "self-start",
            AlignSelf::SelfEnd => "self-end",
            AlignSelf::SafeCenter => "safe center",
            AlignSelf::SafeFlexStart => "safe flex-start",
            AlignSelf::SafeFlexEnd => "safe flex-end",
            AlignSelf::SafeStart => "safe start",
            AlignSelf::SafeEnd => "safe end",
            AlignSelf::SafeSelfStart => "safe self-start",
            AlignSelf::SafeSelfEnd => "safe self-end",
            AlignSelf::UnsafeCenter => "unsafe center",
            AlignSelf::UnsafeFlexStart => "unsafe flex-start",
            AlignSelf::UnsafeFlexEnd => "unsafe flex-end",
            AlignSelf::UnsafeStart => "unsafe start",
            AlignSelf::UnsafeEnd => "unsafe end",
            AlignSelf::UnsafeSelfStart => "unsafe self-start",
            AlignSelf::UnsafeSelfEnd => "unsafe self-end",
        }
    }

    pub fn as_computed_str(self) -> &'static str {
        match self {
            AlignSelf::FlexStart => "flow-start",
            AlignSelf::FlexEnd => "flow-end",
            AlignSelf::SafeFlexStart => "safe flow-start",
            AlignSelf::SafeFlexEnd => "safe flow-end",
            AlignSelf::UnsafeFlexStart => "unsafe flow-start",
            AlignSelf::UnsafeFlexEnd => "unsafe flow-end",
            other => other.as_str(),
        }
    }
}

/// CSS `align-content` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignContent {
    #[default]
    Normal,
    Stretch,
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// CSS `overflow` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Scroll,
    Auto,
    Clip,
}

/// CSS `visibility` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Visibility {
    #[default]
    Visible,
    Hidden,
    Collapse,
}

/// CSS `table-layout` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TableLayout {
    #[default]
    Auto,
    Fixed,
}

/// CSS `border-collapse` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderCollapse {
    #[default]
    Separate,
    Collapse,
}

/// CSS `caption-side` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptionSide {
    #[default]
    Top,
    Bottom,
}

/// CSS `list-style-type` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListStyleType {
    #[default]
    Disc,
    Circle,
    Square,
    Decimal,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
    None,
}

/// CSS `list-style-position` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListStylePosition {
    #[default]
    Outside,
    Inside,
}

/// CSS `cursor` property values (CSS Basic User Interface Module Level 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cursor {
    #[default]
    Auto,
    Default,
    None,
    ContextMenu,
    Help,
    Pointer,
    Progress,
    Wait,
    Cell,
    Crosshair,
    Text,
    VerticalText,
    Alias,
    Copy,
    Move,
    NoDrop,
    NotAllowed,
    EResize,
    NResize,
    NeResize,
    NwResize,
    SResize,
    SeResize,
    SwResize,
    WResize,
    EwResize,
    NsResize,
    NeswResize,
    NwseResize,
    ColResize,
    RowResize,
    AllScroll,
}

impl Cursor {
    pub fn as_str(self) -> &'static str {
        match self {
            Cursor::Auto => "auto",
            Cursor::Default => "default",
            Cursor::None => "none",
            Cursor::ContextMenu => "context-menu",
            Cursor::Help => "help",
            Cursor::Pointer => "pointer",
            Cursor::Progress => "progress",
            Cursor::Wait => "wait",
            Cursor::Cell => "cell",
            Cursor::Crosshair => "crosshair",
            Cursor::Text => "text",
            Cursor::VerticalText => "vertical-text",
            Cursor::Alias => "alias",
            Cursor::Copy => "copy",
            Cursor::Move => "move",
            Cursor::NoDrop => "no-drop",
            Cursor::NotAllowed => "not-allowed",
            Cursor::EResize => "e-resize",
            Cursor::NResize => "n-resize",
            Cursor::NeResize => "ne-resize",
            Cursor::NwResize => "nw-resize",
            Cursor::SResize => "s-resize",
            Cursor::SeResize => "se-resize",
            Cursor::SwResize => "sw-resize",
            Cursor::WResize => "w-resize",
            Cursor::EwResize => "ew-resize",
            Cursor::NsResize => "ns-resize",
            Cursor::NeswResize => "nesw-resize",
            Cursor::NwseResize => "nwse-resize",
            Cursor::ColResize => "col-resize",
            Cursor::RowResize => "row-resize",
            Cursor::AllScroll => "all-scroll",
        }
    }

    pub fn from_keyword(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Cursor::Auto),
            "default" => Some(Cursor::Default),
            "none" => Some(Cursor::None),
            "context-menu" => Some(Cursor::ContextMenu),
            "help" => Some(Cursor::Help),
            "pointer" => Some(Cursor::Pointer),
            "progress" => Some(Cursor::Progress),
            "wait" => Some(Cursor::Wait),
            "cell" => Some(Cursor::Cell),
            "crosshair" => Some(Cursor::Crosshair),
            "text" => Some(Cursor::Text),
            "vertical-text" => Some(Cursor::VerticalText),
            "alias" => Some(Cursor::Alias),
            "copy" => Some(Cursor::Copy),
            "move" => Some(Cursor::Move),
            "no-drop" => Some(Cursor::NoDrop),
            "not-allowed" => Some(Cursor::NotAllowed),
            "e-resize" => Some(Cursor::EResize),
            "n-resize" => Some(Cursor::NResize),
            "ne-resize" => Some(Cursor::NeResize),
            "nw-resize" => Some(Cursor::NwResize),
            "s-resize" => Some(Cursor::SResize),
            "se-resize" => Some(Cursor::SeResize),
            "sw-resize" => Some(Cursor::SwResize),
            "w-resize" => Some(Cursor::WResize),
            "ew-resize" => Some(Cursor::EwResize),
            "ns-resize" => Some(Cursor::NsResize),
            "nesw-resize" => Some(Cursor::NeswResize),
            "nwse-resize" => Some(Cursor::NwseResize),
            "col-resize" => Some(Cursor::ColResize),
            "row-resize" => Some(Cursor::RowResize),
            "all-scroll" => Some(Cursor::AllScroll),
            _ => None,
        }
    }
}

/// CSS `vertical-align` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VerticalAlign {
    #[default]
    Baseline,
    Top,
    Middle,
    Bottom,
    TextTop,
    TextBottom,
    Sub,
    Super,
}

/// A sizing specification for a CSS Grid track (column or row).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum GridTrackSize {
    /// Exact or relative length (px, em, rem, %, vw, vh).
    Length(Length),
    /// Flexible fraction of remaining space (e.g. `1fr`, `2.5fr`).
    Fr(f32),
    /// Auto sizing based on content.
    #[default]
    Auto,
    /// Minimum content size.
    MinContent,
    /// Maximum content size.
    MaxContent,
    /// `fit-content(<length-percentage>)`
    FitContent(Length),
    /// minmax(min, max) sizing constraint.
    MinMax(Box<GridTrackSize>, Box<GridTrackSize>),
    /// Subgrid: adopts tracks from parent grid.
    Subgrid,
    /// `repeat(auto-fill, ...)`
    RepeatAutoFill(Box<GridTrackSize>),
    /// `repeat(auto-fit, ...)`
    RepeatAutoFit(Box<GridTrackSize>),
}

impl GridTrackSize {
    /// Serializes this track sizing function into CSS text.
    pub fn to_css_string(&self) -> String {
        match self {
            GridTrackSize::Length(l) => crate::values::Value::Length(*l).to_css_string(),
            GridTrackSize::Fr(f) => format!("{f}fr"),
            GridTrackSize::Auto => "auto".to_string(),
            GridTrackSize::MinContent => "min-content".to_string(),
            GridTrackSize::MaxContent => "max-content".to_string(),
            GridTrackSize::Subgrid => "subgrid".to_string(),
            GridTrackSize::FitContent(l) => {
                format!(
                    "fit-content({})",
                    crate::values::Value::Length(*l).to_css_string()
                )
            }
            GridTrackSize::MinMax(min_t, max_t) => {
                format!(
                    "minmax({}, {})",
                    min_t.to_css_string(),
                    max_t.to_css_string()
                )
            }
            GridTrackSize::RepeatAutoFill(inner) => {
                format!("repeat(auto-fill, {})", inner.to_css_string())
            }
            GridTrackSize::RepeatAutoFit(inner) => {
                format!("repeat(auto-fit, {})", inner.to_css_string())
            }
        }
    }
}

/// CSS `grid-auto-flow` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridAutoFlow {
    #[default]
    Row,
    Column,
    RowDense,
    ColumnDense,
}

impl GridAutoFlow {
    pub fn is_row(self) -> bool {
        matches!(self, GridAutoFlow::Row | GridAutoFlow::RowDense)
    }

    pub fn is_column(self) -> bool {
        matches!(self, GridAutoFlow::Column | GridAutoFlow::ColumnDense)
    }

    pub fn is_dense(self) -> bool {
        matches!(self, GridAutoFlow::RowDense | GridAutoFlow::ColumnDense)
    }
}

/// Placement coordinate for a grid item along a grid axis (start or end).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum GridPlacement {
    #[default]
    Auto,
    /// 1-based grid line index (e.g. 1, 2, -1).
    Line(i32),
    /// Span a number of tracks (e.g. `span 2`).
    Span(u16),
    /// Named grid area (e.g. `titlebar`, `content`, `columnStart`).
    Area(String),
}
