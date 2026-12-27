use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

/// Thread-safe global pool for interned CSS Color 4 & 5 canonical computed strings.
struct ColorPool {
    strings: Vec<String>,
    lookup: HashMap<String, u32>,
}

static COLOR_POOL: LazyLock<RwLock<ColorPool>> = LazyLock::new(|| {
    RwLock::new(ColorPool {
        strings: Vec::new(),
        lookup: HashMap::new(),
    })
});

const MAX_POOL_ENTRIES: usize = 100_000;
const MAX_COLOR_STR_LEN: usize = 512;

/// Interns a canonical CSS color string and returns a non-zero 1-based ID.
pub fn intern_color_string(s: &str) -> u32 {
    if s.len() > MAX_COLOR_STR_LEN {
        return 0;
    }
    let pool = &COLOR_POOL;
    if let Ok(guard) = pool.read() {
        if let Some(&id) = guard.lookup.get(s) {
            return id;
        }
    }
    if let Ok(mut guard) = pool.write() {
        if let Some(&id) = guard.lookup.get(s) {
            return id;
        }
        if guard.strings.len() >= MAX_POOL_ENTRIES {
            return 0;
        }
        guard.strings.push(s.to_string());
        let id = guard.strings.len() as u32;
        guard.lookup.insert(s.to_string(), id);
        id
    } else {
        0
    }
}

/// Retrieves an interned canonical CSS color string by ID.
pub fn get_color_string(id: u32) -> Option<String> {
    if id == 0 {
        return None;
    }
    let guard = COLOR_POOL.read().ok()?;
    let idx = (id - 1) as usize;
    guard.strings.get(idx).cloned()
}
