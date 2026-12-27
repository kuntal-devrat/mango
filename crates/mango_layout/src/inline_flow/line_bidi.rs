use super::atom::{InlineAtom, InlineAtomKind};
use super::shaping::is_rtl_char;

/// Resolves per-atom bidi direction (`true` = RTL) for `effective_atoms`,
/// returning `None` when the entire line is pure LTR (requiring no segment splitting).
pub(super) fn resolve_line_atom_dirs(
    effective_atoms: &[&InlineAtom],
    is_rtl: bool,
) -> Option<smallvec::SmallVec<[bool; 32]>> {
    let has_bidi = is_rtl
        || effective_atoms.iter().any(|atom| {
            matches!(
                atom.style.unicode_bidi,
                mango_css::values::UnicodeBidi::BidiOverride
                    | mango_css::values::UnicodeBidi::IsolateOverride
            ) || match &atom.kind {
                InlineAtomKind::Text { text, is_space } => {
                    !*is_space && !text.is_ascii() && text.chars().any(is_rtl_char)
                }
                InlineAtomKind::AtomicBox(b) => b
                    .style
                    .as_ref()
                    .is_some_and(|s| s.direction == mango_css::values::Direction::Rtl),
                _ => false,
            }
        });
    if !has_bidi {
        return None;
    }

    let raw_dirs: smallvec::SmallVec<[Option<bool>; 32]> = effective_atoms
        .iter()
        .map(|atom| {
            let is_override = matches!(
                atom.style.unicode_bidi,
                mango_css::values::UnicodeBidi::BidiOverride
                    | mango_css::values::UnicodeBidi::IsolateOverride
            );
            if is_override {
                return Some(atom.style.direction == mango_css::values::Direction::Rtl);
            }
            match &atom.kind {
                InlineAtomKind::Text { text, is_space } => {
                    if *is_space {
                        None
                    } else if !text.is_ascii() && text.chars().any(is_rtl_char) {
                        Some(true)
                    } else if text
                        .chars()
                        .any(|c| crate::bidi::bidi_class(c) == crate::bidi::BidiClass::L)
                    {
                        Some(false)
                    } else {
                        None
                    }
                }
                InlineAtomKind::AtomicBox(b) => Some(
                    b.style
                        .as_ref()
                        .map(|s| s.direction == mango_css::values::Direction::Rtl)
                        .unwrap_or(is_rtl),
                ),
                _ => None,
            }
        })
        .collect();

    let n = raw_dirs.len();
    let mut resolved = smallvec::smallvec![is_rtl; n];
    let mut i = 0;
    while i < n {
        if let Some(d) = raw_dirs[i] {
            resolved[i] = d;
            i += 1;
        } else {
            let start = i;
            while i < n && raw_dirs[i].is_none() {
                i += 1;
            }
            let end = i;
            let prev_dir = if start > 0 {
                Some(resolved[start - 1])
            } else {
                None
            };
            let next_dir = if end < n { raw_dirs[end] } else { None };
            let neutral_dir = match (prev_dir, next_dir) {
                (Some(p), Some(nxt)) if p == nxt => p,
                (Some(p), None) => p,
                (None, Some(nxt)) => nxt,
                _ => is_rtl,
            };
            for k in start..end {
                resolved[k] = neutral_dir;
            }
        }
    }
    Some(resolved)
}
