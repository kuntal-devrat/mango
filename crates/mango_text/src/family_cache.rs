//! Thread-local direct-mapped L1 caches for font family resolution and line metrics.
//!
//! Avoids global `RwLock` contention and `SipHash` overhead when Rayon layout
//! workers resolve the same handful of font families and sizes per frame.

use std::cell::RefCell;

use smol_str::SmolStr;

use super::types::{FontFamily, FontWeight};

const L1_SIZE: usize = 64;
const L1_MASK: usize = L1_SIZE - 1;

#[derive(Clone)]
struct FamilyL1Entry {
    epoch: u64,
    mgr_ptr: usize,
    key: SmolStr,
    family: FontFamily,
}

#[derive(Clone, Copy)]
struct MetricsL1Entry {
    epoch: u64,
    mgr_ptr: usize,
    family: FontFamily,
    weight: FontWeight,
    font_size_bits: u32,
    metrics: (f32, f32, f32),
}

thread_local! {
    static FAMILY_L1: RefCell<[Option<FamilyL1Entry>; L1_SIZE]> =
        const { RefCell::new([const { None }; L1_SIZE]) };
    static METRICS_L1: RefCell<[Option<MetricsL1Entry>; L1_SIZE]> =
        const { RefCell::new([const { None }; L1_SIZE]) };
}

#[inline(always)]
fn hash_str(s: &str) -> usize {
    let mut h: usize = 0xcbf29ce484222325u64 as usize;
    for &b in s.as_bytes() {
        h ^= b as usize;
        h = h.wrapping_mul(0x100000001b3u64 as usize);
    }
    h
}

#[inline(always)]
fn hash_metrics_key(family: FontFamily, weight: FontWeight, font_size_bits: u32) -> usize {
    let fam_bits: usize = match family {
        FontFamily::SansSerif => 0x1111,
        FontFamily::Serif => 0x2222,
        FontFamily::Monospace => 0x3333,
        FontFamily::Custom(id) => 0x4444_0000 ^ (id as usize),
    };
    let wt_bits: usize = match weight {
        FontWeight::Regular => 0,
        FontWeight::Bold => 1,
    };
    (font_size_bits as usize)
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(fam_bits)
        .wrapping_add(wt_bits.wrapping_mul(0x517c_c1b7))
}

#[inline]
pub(crate) fn get_cached_family(
    mgr_ptr: usize,
    epoch: u64,
    family_str: &str,
) -> Option<FontFamily> {
    let idx = hash_str(family_str) & L1_MASK;
    FAMILY_L1.with(|cache| {
        let cache = cache.borrow();
        if let Some(entry) = &cache[idx]
            && entry.epoch == epoch
            && entry.mgr_ptr == mgr_ptr
            && entry.key.as_str() == family_str
        {
            return Some(entry.family);
        }
        None
    })
}

#[inline]
pub(crate) fn put_cached_family(mgr_ptr: usize, epoch: u64, family_str: &str, family: FontFamily) {
    let idx = hash_str(family_str) & L1_MASK;
    FAMILY_L1.with(|cache| {
        if let Ok(mut cache) = cache.try_borrow_mut() {
            cache[idx] = Some(FamilyL1Entry {
                epoch,
                mgr_ptr,
                key: SmolStr::new(family_str),
                family,
            });
        }
    });
}

#[inline]
pub(crate) fn get_cached_metrics(
    mgr_ptr: usize,
    epoch: u64,
    family: FontFamily,
    weight: FontWeight,
    font_size_bits: u32,
) -> Option<(f32, f32, f32)> {
    let idx = hash_metrics_key(family, weight, font_size_bits) & L1_MASK;
    METRICS_L1.with(|cache| {
        let cache = cache.borrow();
        if let Some(entry) = cache[idx]
            && entry.epoch == epoch
            && entry.mgr_ptr == mgr_ptr
            && entry.family == family
            && entry.weight == weight
            && entry.font_size_bits == font_size_bits
        {
            return Some(entry.metrics);
        }
        None
    })
}

#[inline]
pub(crate) fn put_cached_metrics(
    mgr_ptr: usize,
    epoch: u64,
    family: FontFamily,
    weight: FontWeight,
    font_size_bits: u32,
    metrics: (f32, f32, f32),
) {
    let idx = hash_metrics_key(family, weight, font_size_bits) & L1_MASK;
    METRICS_L1.with(|cache| {
        if let Ok(mut cache) = cache.try_borrow_mut() {
            cache[idx] = Some(MetricsL1Entry {
                epoch,
                mgr_ptr,
                family,
                weight,
                font_size_bits,
                metrics,
            });
        }
    });
}
