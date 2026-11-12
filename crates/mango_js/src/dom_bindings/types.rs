//! DOM API bindings that bridge JavaScript to Mango's arena-based DOM.

use std::cell::RefCell;
use std::rc::Rc;

use mango_html::dom::Document;

/// Shared document reference accessible from JS callbacks.
pub type SharedDocument = Rc<RefCell<Document>>;

/// Flag indicating the DOM was mutated and needs re-layout.
pub type DomDirtyFlag = Rc<RefCell<bool>>;

/// Published layout geometry: DOM node id -> `[x, y, width, height]` in viewport pixels.
///
/// The browser refreshes this after every layout so that JS measurement APIs
/// (`getBoundingClientRect`, `offsetWidth`, `elementFromPoint`) return real values
/// without `mango_js` depending on `mango_layout`.
#[derive(Clone, Default)]
pub struct LayoutBounds(pub Rc<RefCell<std::collections::HashMap<u32, [f32; 4]>>>);

impl LayoutBounds {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(std::collections::HashMap::new())))
    }
}

impl std::ops::Deref for LayoutBounds {
    type Target = RefCell<std::collections::HashMap<u32, [f32; 4]>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Stores node used margins `[top, right, bottom, left]` keyed by DOM `NodeId::raw()`.
#[derive(Clone, Default)]
pub struct LayoutMargins(pub Rc<RefCell<std::collections::HashMap<u32, [f32; 4]>>>);

impl LayoutMargins {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(std::collections::HashMap::new())))
    }
}

impl std::ops::Deref for LayoutMargins {
    type Target = RefCell<std::collections::HashMap<u32, [f32; 4]>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Cached parsed stylesheets and author index for the document to accelerate `getComputedStyle`.
#[derive(Clone, Default)]
pub struct CachedStylesheets(pub Rc<RefCell<Option<mango_css::PageStyleIndex>>>);

impl CachedStylesheets {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(None)))
    }
}

impl std::ops::Deref for CachedStylesheets {
    type Target = RefCell<Option<mango_css::PageStyleIndex>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Current window/viewport scroll offset `(scroll_x, scroll_y)`.
pub type ViewportScroll = Rc<RefCell<(f32, f32)>>;

/// Optional layout provider callback invoked on demand when layout is dirty and
/// a measurement API (`getBoundingClientRect`, `offsetWidth`, etc.) is accessed.
pub type LayoutCallback =
    Rc<RefCell<Option<Box<dyn Fn(&Document, f32, f32) -> std::collections::HashMap<u32, [f32; 4]>>>>>;

/// Callback to hit-test a point against the laid out document, returning the deepest matching raw `NodeId`.
pub type HitTestCallback = Rc<RefCell<Option<Box<dyn Fn(&Document, f32, f32) -> Option<u32>>>>>;

/// Shared cookie jar backing `document.cookie`.
///
/// The browser owns the jar (it loads and saves it from the profile) and shares
/// that exact handle with the HTTP loader and this runtime, so a script write is
/// visible to the very next request with no copy step.
pub type CookieStore = std::sync::Arc<std::sync::Mutex<mango_net::CookieJar>>;

pub(crate) fn jar_lock(store: &CookieStore) -> std::sync::MutexGuard<'_, mango_net::CookieJar> {
    store
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
