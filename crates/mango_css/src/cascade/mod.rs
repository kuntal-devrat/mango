//! CSS cascade resolution, user-agent stylesheet defaults, and priority sorting.

pub mod ancestor_filter;
pub(crate) mod hints;
pub mod media;
pub mod page_index;
pub mod resolver;
pub mod rule_index;
pub mod types;
pub mod user_agent;

#[cfg(test)]
mod tests;

pub use ancestor_filter::AncestorFilter;
pub use media::{
    ColorSchemePreference, ContrastPreference, HoverType, MediaEnvironment, PointerType,
    ReducedMotionPreference, current_document_base_dir, current_media_environment,
    matches_container_query, matches_media_query, matches_media_query_env,
    matches_media_query_size, set_current_document_base_dir, set_device_pixel_ratio, set_hover,
    set_media_environment, set_pointer, set_prefers_color_scheme, set_prefers_contrast,
    set_prefers_reduced_motion,
};
pub use page_index::PageStyleIndex;
pub use resolver::{
    find_container_size_for_node, resolve_cascade, resolve_cascade_declarations,
    resolve_cascade_declarations_with_filter, resolve_cascade_with_index,
    resolve_cascade_with_shadow_and_part_index_details,
    resolve_cascade_with_shadow_and_part_indexes_and_parent_details,
    resolve_cascade_with_shadow_and_part_indexes_details, resolve_cascade_with_shadow_index,
    resolve_cascade_with_shadow_index_details, resolve_pseudo_element_cascade,
    resolve_pseudo_element_cascade_declarations, resolve_pseudo_element_cascade_with_index,
    resolve_pseudo_element_cascade_with_shadow_index, user_agent_rule_index,
};
pub use rule_index::{RuleIndex, extract_subject_keys_from_is_where};
pub use types::{
    CascadePropertyMap, CascadedDeclarations, IndexedContainerRule, IndexedRule, KeySelector,
    MatchedDeclaration, Origin, PseudoRuleBucket, RegisteredKeyframes, RegisteredProperty,
    bloom_mask_u64, compare_layer_paths,
};
pub use user_agent::user_agent_stylesheet;
