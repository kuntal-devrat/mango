//! HTML element classification and metadata according to WHATWG specification.

#[inline]
fn to_lower_fast<R>(tag: &str, f: impl FnOnce(&str) -> R) -> R {
    if tag.bytes().all(|b| !b.is_ascii_uppercase()) {
        f(tag)
    } else if tag.len() <= 32 {
        let mut buf = [0u8; 32];
        for (i, b) in tag.bytes().enumerate() {
            buf[i] = b.to_ascii_lowercase();
        }
        if let Ok(s) = std::str::from_utf8(&buf[..tag.len()]) {
            f(s)
        } else {
            f(&tag.to_ascii_lowercase())
        }
    } else {
        f(&tag.to_ascii_lowercase())
    }
}

/// Returns `true` if the given tag is a void element.
///
/// Void elements must not have any content and can never have a closing tag:
/// `area`, `base`, `br`, `col`, `embed`, `hr`, `img`, `input`, `link`, `meta`,
/// `param`, `source`, `track`, `wbr`.
pub fn is_void_element(tag: &str) -> bool {
    to_lower_fast(tag, |t| {
        matches!(
            t,
            "area"
                | "base"
                | "br"
                | "col"
                | "embed"
                | "hr"
                | "img"
                | "input"
                | "link"
                | "meta"
                | "param"
                | "source"
                | "track"
                | "wbr"
                | "frame"
                | "keygen"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_void_elements() {
        assert!(is_void_element("img"));
        assert!(is_void_element("BR"));
        assert!(is_void_element("input"));
        assert!(!is_void_element("div"));
        assert!(!is_void_element("span"));
    }
}
