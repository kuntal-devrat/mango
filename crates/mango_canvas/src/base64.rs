//! Simple base64 encoding helper.

pub fn base64_encode(input: &[u8]) -> String {
    const CHARSET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let (chunks, rem) = input.as_chunks::<3>();
    for chunk in chunks {
        let b0 = chunk[0] as usize;
        let b1 = chunk[1] as usize;
        let b2 = chunk[2] as usize;
        out.push(CHARSET[b0 >> 2] as char);
        out.push(CHARSET[((b0 & 3) << 4) | (b1 >> 4)] as char);
        out.push(CHARSET[((b1 & 15) << 2) | (b2 >> 6)] as char);
        out.push(CHARSET[b2 & 63] as char);
    }
    match rem.len() {
        1 => {
            let b0 = rem[0] as usize;
            out.push(CHARSET[b0 >> 2] as char);
            out.push(CHARSET[(b0 & 3) << 4] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let b0 = rem[0] as usize;
            let b1 = rem[1] as usize;
            out.push(CHARSET[b0 >> 2] as char);
            out.push(CHARSET[((b0 & 3) << 4) | (b1 >> 4)] as char);
            out.push(CHARSET[(b1 & 15) << 2] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}
