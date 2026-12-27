//! WHATWG HTML5 compliant tree builder powered by `html5ever`.

pub mod charset;

#[cfg(test)]
mod tests;

pub use charset::{canonical_charset, extract_charset_from_content};

/// Convenience function: parses raw HTML string into a [`crate::dom::Document`] using `html5ever`.
pub fn parse_html(html: &str) -> crate::dom::Document {
    let trace = {
        static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *TRACE.get_or_init(|| {
            std::env::var_os("MANGO_PIPELINE_TRACE").is_some_and(|value| value == "1")
        })
    };
    let started = std::time::Instant::now();
    let source_bytes = html.len();
    let trimmed_start = html.trim_start_matches('\u{feff}').trim_start();
    if trimmed_start.starts_with("<?xml") {
        let doc = crate::tree_sink::parse_xml5ever(html);
        if trace {
            eprintln!(
                "[XML PARSE TRACE] bytes={} nodes={} xml5ever={:?}",
                source_bytes,
                doc.live_node_count(),
                started.elapsed()
            );
        }
        return doc;
    }
    let stage = std::time::Instant::now();
    let expanded = crate::entities::expand_xml_entities(html);
    let entity_elapsed = stage.elapsed();
    let expanded_bytes = expanded.len();
    let stage = std::time::Instant::now();
    let preprocessed = crate::entities::preprocess_xml_underscore_tags(&expanded);
    let preprocess_elapsed = stage.elapsed();
    let preprocessed_bytes = preprocessed.len();
    let stage = std::time::Instant::now();
    let doc = crate::tree_sink::parse_html5ever(&preprocessed);
    if trace {
        eprintln!(
            "[HTML PARSE TRACE] bytes={} expanded_bytes={} preprocessed_bytes={} nodes={} entities={:?} underscore_tags={:?} html5ever={:?} total={:?}",
            source_bytes,
            expanded_bytes,
            preprocessed_bytes,
            doc.live_node_count(),
            entity_elapsed,
            preprocess_elapsed,
            stage.elapsed(),
            started.elapsed()
        );
    }
    doc
}
