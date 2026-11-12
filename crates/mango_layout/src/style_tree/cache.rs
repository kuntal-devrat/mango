//! Owns a page stylesheet set and the index borrowing it.
//!
//! `RuleIndex` intentionally borrows parsed stylesheet rules. `PageStyleIndex`
//! keeps both objects together so the browser can reuse the index across
//! relayouts without leaking stylesheet memory or rebuilding the index every
//! frame.

pub use mango_css::PageStyleIndex;
