//! Compositor layer promotion reasons and metadata.

/// Criteria that promote a display box or subtree into a dedicated compositor layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayerPromotionReason {
    WillChangeTransform,
    WillChangeOpacity,
    WillChangeScrollPosition,
    ThreeDTransform,
    CanvasWebGL,
    VideoElement,
    FixedPosition,
}

impl LayerPromotionReason {
    /// Determines whether a CSS `will-change` property value warrants layer promotion.
    pub fn from_will_change(will_change: &str) -> Option<Self> {
        for token in will_change.split(',') {
            match token.trim().to_ascii_lowercase().as_str() {
                "transform" => return Some(LayerPromotionReason::WillChangeTransform),
                "opacity" => return Some(LayerPromotionReason::WillChangeOpacity),
                "scroll-position" => return Some(LayerPromotionReason::WillChangeScrollPosition),
                _ => {}
            }
        }
        None
    }
}
