//! Cross-platform allocator trimming and page reclamation.
//!
//! Frees cached unused heap pages back to the operating system kernel
//! via `mimalloc`'s `mi_collect` and glibc's `malloc_trim`.

/// Flushes thread-local allocator caches and returns unused physical pages to the OS.
pub fn trim_allocator_memory() {
    #[cfg(not(target_env = "msvc"))]
    {
        // SAFETY: Dynamically query for mi_collect if mimalloc is active in the process.
        // This avoids linker errors in test harnesses where the global allocator is the system allocator.
        unsafe {
            let sym = libc::dlsym(libc::RTLD_DEFAULT, b"mi_collect\0".as_ptr() as *const _);
            if !sym.is_null() {
                let mi_collect: unsafe extern "C" fn(bool) = std::mem::transmute(sym);
                mi_collect(true);
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        // SAFETY: malloc_trim is an idempotent glibc function that releases
        // unmapped top-of-heap memory back to the Linux kernel.
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        unsafe {
            malloc_trim(0);
        }
    }
}
