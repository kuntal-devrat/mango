//! Data URI parsing and decoding via Servo's `data-url` crate (WHATWG Fetch / RFC 2397)
//! and `percent-encoding`.

use crate::http::NetworkError;

/// Maximum allowed data: URI byte size (10MB) to prevent OOM denial of service.
pub const MAX_DATA_URI_BYTES: usize = 10 * 1024 * 1024;

/// Decodes a `data:` URI into raw bytes using `data-url`.
/// Format: `data:[<mediatype>][;base64],<data>`
pub fn decode_data_uri_bytes(data_uri: &str) -> Result<Vec<u8>, NetworkError> {
    let trimmed = data_uri.trim();
    if trimmed.len() > MAX_DATA_URI_BYTES {
        return Err(NetworkError::Other(
            "data: URI exceeds 10MB size limit".to_string(),
        ));
    }
    if !trimmed
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("data:"))
    {
        return Err(NetworkError::InvalidUrl("Not a data: URI".to_string()));
    }
    let url = data_url::DataUrl::process(trimmed)
        .map_err(|e| NetworkError::InvalidUrl(format!("Malformed data: URI: {e:?}")))?;
    let (body, _) = url
        .decode_to_vec()
        .map_err(|e| NetworkError::Other(format!("data: URI decode error: {e:?}")))?;
    Ok(body)
}

/// Percent-decodes an input string to raw bytes using Servo's `percent-encoding` crate.
pub fn decode_percent_bytes(input: &str) -> Vec<u8> {
    percent_encoding::percent_decode_str(input).collect()
}

/// Decodes a base64 payload (handling optional percent-encoding).
pub fn decode_base64_bytes(input: &str) -> Result<Vec<u8>, &'static str> {
    let decoded_input = if input.contains('%') {
        percent_encoding::percent_decode_str(input)
            .decode_utf8_lossy()
            .into_owned()
    } else {
        input.to_string()
    };

    mango_core::base64_decode(&decoded_input).ok_or("Invalid base64 character")
}
