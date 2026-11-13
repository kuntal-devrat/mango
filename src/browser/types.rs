//! Shared data types, constants, and UI thread safety guards for the browser.

use mango_core::Rect;
use mango_html::dom::Document;

pub use mango_navigation::{
    MAX_CONCURRENT_FETCHES, PreparedDocument, SUBRESOURCE_FETCH_TIMEOUT, SYNC_NAVIGATION_TIMEOUT,
    ScriptToRun, UI_THREAD_ID, assert_not_on_ui_thread, fetch_with_timeout, is_ui_thread,
    mark_ui_thread, spawn_fetch_task,
};

/// A borrowed view of the active DOM.
pub enum DocumentView<'a> {
    Runtime(std::cell::Ref<'a, Document>),
    Cached(&'a Document),
    Parsed(Box<Document>),
}

impl std::ops::Deref for DocumentView<'_> {
    type Target = Document;

    fn deref(&self) -> &Document {
        match self {
            DocumentView::Runtime(doc) => doc,
            DocumentView::Cached(doc) => doc,
            DocumentView::Parsed(doc) => doc,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScheduledScript {
    pub script: ScriptToRun,
    pub resource_id: crate::browser::resource_scheduler::ResourceId,
}

/// Find-in-page state for interactive page search and highlighting.
#[derive(Debug, Clone, Default)]
pub struct FindInPage {
    pub active: bool,
    pub query: String,
    pub matches: Vec<Rect>,
    pub current_match: usize,
}
