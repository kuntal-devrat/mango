//! Navigation subsystem, actor pipeline, URL parsing, and background document preparation.
//!
//! Modular architecture:
//! - `types`: Core data structures (`PreparedDocument`, `ScriptToRun`), timeouts, and UI thread safety.
//! - `url`: URL detection, canonicalization, percent-encoding/decoding, special page routing, error pages.
//! - `redirect`: URL tracking unwrappers and `<meta http-equiv="refresh">` detection.
//! - `resources`: Web font async loading, image source harvesting, and page title extraction.
//! - `pipeline`: Background document pipeline, parallel stylesheet fetching, and module import scanning.
//! - `actor`: Multithreaded `NavigationActor` worker pool with sequence-based cancellation.

pub mod actor;
pub mod pipeline;
pub mod redirect;
pub mod resources;
pub mod types;
pub mod url;

pub use actor::*;
pub use pipeline::*;
pub use redirect::*;
pub use resources::*;
pub use types::*;
pub use url::*;
