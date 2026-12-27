//! Display list generation: flattens the laid-out box tree into render commands.
//!
//! Generates background fills, borders, and text drawing commands respecting
//! the CSS stacking and paint order.

pub mod background;
pub mod borders;
pub mod box_rects;
pub mod builder;
pub mod forms;
pub mod media;
pub mod paint_layer;
pub mod progress;
pub mod scrollbars;
pub mod stacking;
pub mod table_parts;
pub mod text;
pub mod types;

#[cfg(test)]
mod tests;

pub use box_rects::collect_box_rects_with_scroll;
pub use builder::{
    build_display_list, build_display_list_with_scroll, build_display_list_with_scroll_into,
    build_display_list_with_scroll_xy,
};
pub use paint_layer::promotion_reason_for_box;
pub use types::{COLOR_SWATCHES, DisplayListCache};
