//! Simple base64 decoding helper for data URIs.

pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    mango_core::base64_decode(input)
}
