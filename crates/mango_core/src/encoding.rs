//! Shared encoding and escaping helpers (`base64`, `html_escape`) used across Mango crates.

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes raw bytes as standard unchunked RFC 4648 base64 with `=` padding.
pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_ALPHABET[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Decodes RFC 4648 base64 (both standard `+`/`/` and URL-safe `-`/`_`),
/// skipping ASCII whitespace and optional `=` padding. Returns `None` on invalid input.
pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    let mut pad_count = 0usize;
    let mut seen_std = false;
    let mut seen_url = false;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            pad_count += 1;
            if pad_count > 2 {
                return None;
            }
            continue;
        }
        if pad_count > 0 {
            return None;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => {
                seen_std = true;
                62
            }
            b'-' => {
                seen_url = true;
                62
            }
            b'/' => {
                seen_std = true;
                63
            }
            b'_' => {
                seen_url = true;
                63
            }
            _ => return None,
        };
        if seen_std && seen_url {
            return None;
        }
        acc = (acc << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    // Length mod 4 == 1 (bits == 6) is invalid base64.
    if bits == 6 {
        return None;
    }
    // Reject mismatched padding count if padding was present.
    if pad_count > 0 && ((bits == 4 && pad_count != 2) || (bits == 2 && pad_count != 1) || bits == 0)
    {
        return None;
    }
    Some(out)
}

/// Escapes `&`, `<`, `>`, `"`, and `'` for safe inclusion in HTML text and attributes.
pub fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base64_and_html_escape() {
        assert_eq!(base64_encode(b"Hello!"), "SGVsbG8h");
        assert_eq!(base64_decode("SGVsbG8h"), Some(b"Hello!".to_vec()));
        assert_eq!(base64_decode("SGVsbG8"), Some(b"Hello".to_vec()));
        assert_eq!(base64_decode("_-8="), Some(vec![0xff, 0xef]));
        assert_eq!(base64_decode("bad!char"), None);
        assert_eq!(
            html_escape(r#"<a href="x&y">'z'</a>"#),
            "&lt;a href=&quot;x&amp;y&quot;&gt;&#39;z&#39;&lt;/a&gt;"
        );
    }
}
