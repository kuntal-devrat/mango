//! Cross-platform allocator trimming and page reclamation.
//!
//! Frees cached unused heap pages back to the operating system kernel
//! via `mimalloc`'s `mi_collect` and glibc's `malloc_trim`.

pub use mango_platform::trim_allocator_memory;
