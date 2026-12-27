//! CSS Color 4 system colors.
//!
//! System colors are resolved against the used color scheme. Mango's platform
//! widgets are light-themed today, so the light values are also the ones the
//! form-control and canvas rendering paths use; that keeps `Canvas`, `Field`,
//! `ButtonFace` and friends consistent with what is actually painted.

use mango_core::Color;

/// Returns true when `name` (case-insensitive) is a CSS Color 4 system color.
pub fn is_system_color_keyword(name: &str) -> bool {
    resolve_system_color_light(name).is_some()
}

/// Resolves a system color keyword to its light-scheme value.
pub fn resolve_system_color_light(name: &str) -> Option<Color> {
    let c = match name.trim().to_ascii_lowercase().as_str() {
        // CSS Color 4 system colors.
        "canvas" => Color::rgb(255, 255, 255),
        "canvastext" => Color::rgb(0, 0, 0),
        "linktext" => Color::rgb(0, 0, 238),
        "visitedtext" => Color::rgb(85, 26, 139),
        "activetext" => Color::rgb(255, 0, 0),
        "buttonface" => Color::rgb(239, 239, 239),
        "buttontext" => Color::rgb(0, 0, 0),
        "buttonborder" => Color::rgb(118, 118, 118),
        "field" => Color::rgb(255, 255, 255),
        "fieldtext" => Color::rgb(0, 0, 0),
        "highlight" | "selecteditem" => Color::rgb(0, 117, 255),
        "highlighttext" | "selecteditemtext" => Color::rgb(255, 255, 255),
        "mark" => Color::rgb(255, 255, 0),
        "marktext" => Color::rgb(0, 0, 0),
        "graytext" => Color::rgb(128, 128, 128),
        "accentcolor" => Color::rgb(0, 120, 215),
        "accentcolortext" => Color::rgb(255, 255, 255),
        "appworkspace" | "scrollbar" | "window" | "background" | "infobackground" => {
            Color::rgb(255, 255, 255)
        }
        "windowtext" | "infotext" | "captiontext" | "menutext" => Color::rgb(0, 0, 0),
        // Deprecated CSS2 system colors map to their CSS Color 4 replacements
        // (CSS Color 4 § system colors).
        "activeborder" | "inactiveborder" | "windowframe" | "threeddarkshadow"
        | "threedlightshadow" | "threedshadow" => Color::rgb(118, 118, 118),
        "activecaption" | "inactivecaption" | "menu" => Color::rgb(255, 255, 255),
        "inactivecaptiontext" => Color::rgb(128, 128, 128),
        "buttonhighlight" | "buttonshadow" | "threedface" | "threedhighlight" => {
            Color::rgb(239, 239, 239)
        }
        _ => return None,
    };
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_core_system_colors() {
        assert_eq!(
            resolve_system_color_light("Canvas"),
            Some(Color::rgb(255, 255, 255))
        );
        assert_eq!(
            resolve_system_color_light("CanvasText"),
            Some(Color::rgb(0, 0, 0))
        );
        assert_eq!(
            resolve_system_color_light("ButtonFace"),
            Some(Color::rgb(239, 239, 239))
        );
        assert_eq!(
            resolve_system_color_light("ButtonBorder"),
            Some(Color::rgb(118, 118, 118))
        );
        assert_eq!(resolve_system_color_light("nope"), None);
    }
}
