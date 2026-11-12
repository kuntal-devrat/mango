//! Font value types shared by the layout engine and the paint backends.
//!
//! These are pure selection values: resolving a CSS family string into one of
//! them requires the font database, which lives in `mango_render` (or, once it is
//! split out, `mango_text`). Keeping the enums here lets the display list be
//! described without depending on a renderer.

/// Font weight selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontWeight {
    Regular,
    Bold,
}

/// Font style selection (normal vs. italic/oblique).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
    Oblique,
}

/// CSS text decoration line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextDecoration {
    #[default]
    None,
    Underline,
    LineThrough,
    Overline,
}

/// Font family selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontFamily {
    SansSerif,
    Serif,
    Monospace,
    Custom(u32),
}
