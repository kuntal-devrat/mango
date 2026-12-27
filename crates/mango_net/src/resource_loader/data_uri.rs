//! Data URI parsing and decoding (RFC 2397).

use crate::http::NetworkError;

/// Maximum allowed data: URI byte size (10MB) to prevent OOM denial of service.
pub const MAX_DATA_URI_BYTES: usize = 10 * 1024 * 1024;

/// Finds the comma separating metadata and payload in a data: URI,
/// ignoring any commas inside quoted parameter values (e.g., `charset="a,b"`).
fn find_data_uri_comma(input: &str) -> Option<usize> {
    let mut in_quotes = false;
    let mut escaped = false;
    for (i, b) in input.bytes().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if b == b'\\' && in_quotes {
            escaped = true;
            continue;
        }
        if b == b'"' {
            in_quotes = !in_quotes;
            continue;
        }
        if b == b',' && !in_quotes {
            return Some(i);
        }
    }
    None
}

/// Checks whether the metadata portion of a data: URI specifies base64 encoding.
fn is_base64_metadata(metadata: &str) -> bool {
    let trimmed = metadata.trim();
    if trimmed.eq_ignore_ascii_case("base64") {
        return true;
    }
    let mut in_quotes = false;
    let mut escaped = false;
    let mut start = 0;
    for (i, b) in metadata.bytes().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if b == b'\\' && in_quotes {
            escaped = true;
            continue;
        }
        if b == b'"' {
            in_quotes = !in_quotes;
            continue;
        }
        if b == b';' && !in_quotes {
            let param = metadata[start..i].trim();
            if param.eq_ignore_ascii_case("base64") {
                return true;
            }
            start = i + 1;
        }
    }
    let param = metadata[start..].trim();
    param.eq_ignore_ascii_case("base64")
}

/// Supports both base64-encoded and plain text / percent-encoded data URIs.
/// Format: `data:[<mediatype>][;base64],<data>`
pub fn decode_data_uri_bytes(data_uri: &str) -> Result<Vec<u8>, NetworkError> {
    let trimmed = data_uri.trim();
    if trimmed.len() > MAX_DATA_URI_BYTES {
        return Err(NetworkError::Other(
            "data: URI exceeds 10MB size limit".to_string(),
        ));
    }
    let rest = if trimmed.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("data:")) {
        &trimmed[5..]
    } else {
        return Err(NetworkError::InvalidUrl("Not a data: URI".to_string()));
    };
    if let Some(comma_pos) = find_data_uri_comma(rest) {
        let metadata = &rest[..comma_pos];
        let payload = &rest[comma_pos + 1..];
        let is_base64 = is_base64_metadata(metadata);
        if is_base64 {
            decode_base64_bytes(payload.trim())
                .map_err(|e| NetworkError::Other(format!("Base64 decode error: {e}")))
        } else {
            Ok(decode_percent_bytes(payload))
        }
    } else {
        Err(NetworkError::InvalidUrl(
            "Malformed data: URI — missing comma separator".to_string(),
        ))
    }
}

pub fn decode_percent_bytes(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(d1), Some(d2)) = (h1, h2) {
                out.push(((d1 << 4) | d2) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

pub fn decode_base64_bytes(input: &str) -> Result<Vec<u8>, &'static str> {
    let decoded_input = if input.contains('%') {
        String::from_utf8_lossy(&decode_percent_bytes(input)).into_owned()
    } else {
        input.to_string()
    };

    mango_core::base64_decode(&decoded_input).ok_or("Invalid base64 character")
}
