pub mod attributes;
pub mod builder;
pub mod hit_test;
pub mod iframe_sizing;
pub mod margin_trim;
pub mod media;
pub mod node;
pub mod replaced;
pub mod scroll;
pub mod types;

#[cfg(test)]
mod tests;

pub use attributes::CompactAttributes;
pub use builder::{build_box_tree, build_box_tree_with_maps, collect_child_boxes_with_maps};
pub use iframe_sizing::{
    clear_subframe_policies, current_document_url, get_subframe_policy, register_subframe_policy,
    set_current_document_url,
};
pub use media::{
    build_audio_element_with_maps, build_canvas_element, build_iframe_element_with_maps,
    build_video_element_with_maps, clear_subframe_cache, get_subframe_html, register_subframe_html,
};
pub use replaced::{
    build_embed_element, build_replaced_element_with_maps, build_svg_replaced_element,
    parse_srcset_candidates, try_build_object_element_with_maps,
};
pub use types::{
    AreaShape, FormControlHit, LayoutBox, MapArea, MediaClickAction, MediaControlHit,
    clear_image_maps, get_image_map, register_image_map,
};
