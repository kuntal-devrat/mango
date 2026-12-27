//! # mango_html
//!
//! HTML5 tokenizer and tree builder. Parses raw HTML into a DOM tree.
//!
//! Implements the [WHATWG HTML parsing specification](https://html.spec.whatwg.org/multipage/parsing.html):
//! - **Tokenizer**: State machine that produces tokens (start tags, end tags, text, comments)
//! - **Tree Builder**: Consumes tokens and constructs the DOM tree with proper error recovery
//! - **DOM**: Arena-allocated node graph for performant memory management
//! - **Entities**: Character entity reference resolution

#![allow(
    clippy::manual_ignore_case_cmp,
    clippy::question_mark,
    clippy::collapsible_if,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

pub mod dom;
pub mod elements;
pub mod entities;
pub mod incremental;
pub mod tree_builder;
pub mod tree_sink;

pub use dom::{
    ChildrenIter, Document, DomError, ElementData, Node, NodeData, NodeDirtyFlags, NodeId,
    QuirksMode, node_id_from_js, node_id_to_js,
};
pub use entities::{expand_xml_entities, preprocess_xml_underscore_tags};
pub use incremental::{IncrementalParser, PreloadHint, PreloadHintKind};
pub use mango_core::Atom;
pub use tree_builder::parse_html;
pub use tree_sink::{MangoTreeSink, parse_html5ever, parse_html_fragment, parse_xml5ever};
