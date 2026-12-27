//! DOM API bindings that bridge JavaScript to Mango's arena-based DOM.

use std::cell::RefCell;
use std::rc::Rc;

use mango_html::dom::Document;

/// Shared document reference accessible from JS callbacks.
pub type SharedDocument = Rc<RefCell<Document>>;

/// Flag indicating the DOM was mutated and needs re-layout.
pub type DomDirtyFlag = Rc<RefCell<bool>>;

/// Flag tracking whether host `BrowserChrome` needs a relayout even if JS queries
/// cleared `DomDirtyFlag` on a temporary layout pass.
#[derive(Clone, Default)]
pub struct HostRelayoutFlag(pub Rc<RefCell<bool>>);

impl HostRelayoutFlag {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(false)))
    }
}

impl std::ops::Deref for HostRelayoutFlag {
    type Target = RefCell<bool>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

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

/// Stores resolved CSSOM `(grid-template-columns, grid-template-rows)` keyed by DOM `NodeId::raw()`.
#[derive(Clone, Default)]
pub struct LayoutGridTracks(pub Rc<RefCell<std::collections::HashMap<u32, (String, String)>>>);

/// Stores scrollable extents `[scroll_width, scroll_height]` keyed by DOM `NodeId::raw()`.
#[derive(Clone, Default)]
pub struct LayoutScrollSizes(pub Rc<RefCell<std::collections::HashMap<u32, [f32; 2]>>>);

impl LayoutScrollSizes {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(std::collections::HashMap::new())))
    }
}

impl std::ops::Deref for LayoutScrollSizes {
    type Target = RefCell<std::collections::HashMap<u32, [f32; 2]>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl LayoutGridTracks {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(std::collections::HashMap::new())))
    }
}

impl std::ops::Deref for LayoutGridTracks {
    type Target = RefCell<std::collections::HashMap<u32, (String, String)>>;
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

/// External `<link rel="stylesheet">` stylesheets supplied by the browser for `getComputedStyle`.
#[derive(Clone, Default)]
pub struct ExternalStylesheets(pub Rc<RefCell<Vec<mango_css::parser::Stylesheet>>>);

impl ExternalStylesheets {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(Vec::new())))
    }
}

impl std::ops::Deref for ExternalStylesheets {
    type Target = RefCell<Vec<mango_css::parser::Stylesheet>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Current window/viewport scroll offset `(scroll_x, scroll_y)`.
pub type ViewportScroll = Rc<RefCell<(f32, f32)>>;

/// Optional layout provider callback invoked on demand when layout is dirty and
/// a measurement API (`getBoundingClientRect`, `offsetWidth`, etc.) is accessed.
pub type LayoutCallback = Rc<
    RefCell<Option<Box<dyn Fn(&Document, f32, f32) -> std::collections::HashMap<u32, [f32; 4]>>>>,
>;

/// Layout callback returning both box bounds and used margins `[top, right, bottom, left]`.
pub type LayoutWithMarginsCallback = Rc<
    RefCell<
        Option<
            Box<
                dyn Fn(
                    &Document,
                    f32,
                    f32,
                ) -> (
                    std::collections::HashMap<u32, [f32; 4]>,
                    std::collections::HashMap<u32, [f32; 4]>,
                ),
            >,
        >,
    >,
>;

/// Layout callback returning bounds, used margins, resolved grid track lists, and scroll extents.
pub type LayoutFullCallback = Rc<
    RefCell<
        Option<
            Box<
                dyn Fn(
                    &Document,
                    f32,
                    f32,
                ) -> (
                    std::collections::HashMap<u32, [f32; 4]>,
                    std::collections::HashMap<u32, [f32; 4]>,
                    std::collections::HashMap<u32, (String, String)>,
                    std::collections::HashMap<u32, [f32; 2]>,
                ),
            >,
        >,
    >,
>;

/// Shared CSS `@keyframes` animation state mirrored from the browser animation engine.
#[derive(Debug, Default, Clone)]
pub struct CssAnimationsData {
    pub snapshots: std::collections::HashMap<u32, Vec<mango_css::CssAnimationSnapshot>>,
    pub keyframe_names: std::collections::HashSet<String>,
    /// Set to `true` once script inspects animations via `getAnimations()`.
    pub has_js_observers: bool,
}

#[derive(Clone, Default)]
pub struct CssAnimationsState(pub Rc<RefCell<CssAnimationsData>>);

impl CssAnimationsState {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(CssAnimationsData::default())))
    }
}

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
