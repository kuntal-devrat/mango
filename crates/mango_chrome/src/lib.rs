//! Browser UI chrome, widgets, bookmarks, history, downloads, omnibox, and pickers.
//!
//! Modular architecture:
//! - `ui`: Chrome layout metrics, colors, buttons, and hover targets.
//! - `menu`: Context menu actions, popup geometry, and item hit-testing.
//! - `forms`: Specialized interactive pickers (color, date, time, file) and validation bubbles.
//! - `bookmarks`: Bookmarks tree hierarchy, search, JSON persistence, and Netscape HTML format.
//! - `downloads`: Download manager, progress tracking, and collision resolution.
//! - `history`: Persistent browsing history store and ranking.
//! - `omnibox`: Unified omnibox autocompletion provider.

pub mod bookmarks;
pub mod downloads;
pub mod forms;
pub mod history;
pub mod menu;
pub mod omnibox;
pub mod ui;

pub use bookmarks::*;
pub use downloads::*;
pub use forms::*;
pub use history::*;
pub use menu::*;
pub use omnibox::*;
pub use ui::*;
