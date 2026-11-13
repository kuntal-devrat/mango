//! Navigation subsystem for Mango Browser.
//!
//! Provides URL parsing, search query detection, percent-encoding,
//! special page routing, and connection error page generation.

/// HTML-escapes text for safe interpolation into error and status pages.
pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Percent-encodes a string for URL query parameters (RFC 1866 application/x-www-form-urlencoded).
pub fn url_encode(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len() * 2);
    for ch in input.chars() {
        match ch {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' | '~' => {
                encoded.push(ch);
            }
            ' ' => {
                encoded.push('+');
            }
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                let mut buf = [0u8; 4];
                let utf8_bytes = ch.encode_utf8(&mut buf);
                for b in utf8_bytes.bytes() {
                    encoded.push('%');
                    encoded.push(HEX[(b >> 4) as usize] as char);
                    encoded.push(HEX[(b & 0x0F) as usize] as char);
                }
            }
        }
    }
    encoded
}

/// Decodes percent-encoded bytes in a URL or fragment (e.g. `%20` -> ` `).
pub fn percent_decode(s: &str) -> String {
    let mut bytes = Vec::new();
    let input = s.as_bytes();
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' && i + 2 < input.len() {
            if let Ok(b) =
                u8::from_str_radix(std::str::from_utf8(&input[i + 1..=i + 2]).unwrap_or(""), 16)
            {
                bytes.push(b);
                i += 3;
                continue;
            }
        }
        bytes.push(input[i]);
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Determines if the given address bar input represents a search query
/// rather than a direct URL or local resource.
pub fn is_search_query(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return false;
    }

    let lower = trimmed.to_ascii_lowercase();

    // Explicit schemes (case-insensitive)
    if let Some((scheme, rest)) = lower.split_once(':')
        && !scheme.contains('/')
        && !scheme.contains(' ')
    {
        match scheme {
            "http" | "https" | "ftp" | "file" | "about" | "test" | "data" | "view-source"
            | "javascript" | "mailto" | "blob" | "tel" => {
                return false;
            }
            _ => {
                if rest.starts_with("//") {
                    return false;
                }
            }
        }
    }

    // Contains whitespace -> search query
    if trimmed.contains(char::is_whitespace) {
        return true;
    }

    // Localhost or loopback (e.g. localhost:3000, 127.0.0.1:8080)
    if lower.starts_with("localhost") || lower.starts_with("127.0.0.1") {
        return false;
    }

    // IPv6 bracketed or raw
    if trimmed.starts_with('[') {
        return false;
    }
    if lower == "::1"
        || trimmed
            .split('/')
            .next()
            .unwrap_or("")
            .parse::<std::net::Ipv6Addr>()
            .is_ok()
    {
        return false;
    }

    // Host part before path or query
    let host_part = trimmed.split(['/', '?', '#']).next().unwrap_or(trimmed);

    // IPv4 check: e.g. 192.168.1.1 or 192.168.1.1:8080
    let ip_str = if let Some((h, _)) = host_part.split_once(':') {
        h
    } else {
        host_part
    };
    if ip_str.parse::<std::net::Ipv4Addr>().is_ok() {
        return false;
    }

    // Host with explicit port e.g. my-machine:3000
    if let Some((h, port_str)) = host_part.split_once(':')
        && !h.is_empty()
        && port_str.parse::<u16>().is_ok()
    {
        return false;
    }

    // Domain check: must contain dot, and not start/end with dot
    if !host_part.contains('.') || host_part.starts_with('.') || host_part.ends_with('.') {
        return true;
    }

    false
}

/// Tests whether the input is a special protocol, raw HTML, or local test suite.
pub fn is_special_or_local_page(input: &str) -> bool {
    let lower = input.trim().to_ascii_lowercase();
    input.starts_with('<')
        || lower.starts_with("data:")
        || lower.starts_with("about:")
        || lower.starts_with("test:")
}

/// Minimal search and navigation settings used to format search URLs.
#[derive(Debug, Clone)]
pub struct NavigationConfig {
    pub search_url: String,
}

impl Default for NavigationConfig {
    fn default() -> Self {
        Self {
            search_url: "https://duckduckgo.com/html/?q=%s".to_string(),
        }
    }
}

impl NavigationConfig {
    pub fn format_search_url(&self, query: &str) -> String {
        let encoded = url_encode(query);
        if self.search_url.contains("%s") {
            self.search_url.replace("%s", &encoded)
        } else {
            format!("{}{}", self.search_url, encoded)
        }
    }
}

/// Target destination resolved from raw omnibox input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationTarget {
    SpecialOrLocal(String),
    SearchQuery(String),
    NetworkUrl(String),
}

/// Resolves raw omnibox input to its intended navigation destination with default configuration.
pub fn resolve_omnibox_input(input: &str) -> NavigationTarget {
    resolve_omnibox_input_with_config(input, &NavigationConfig::default())
}

/// Resolves raw omnibox input using the provided navigation configuration.
pub fn resolve_omnibox_input_with_config(
    input: &str,
    config: &NavigationConfig,
) -> NavigationTarget {
    let trimmed = input.trim();
    if is_special_or_local_page(trimmed) {
        NavigationTarget::SpecialOrLocal(trimmed.to_string())
    } else if is_search_query(trimmed) {
        NavigationTarget::SearchQuery(config.format_search_url(trimmed))
    } else {
        let url_str = if !trimmed.contains("://") && !trimmed.starts_with('/') {
            format!("https://{}", trimmed)
        } else {
            trimmed.to_string()
        };
        NavigationTarget::NetworkUrl(url_str)
    }
}

/// Generates a styled, responsive connection error page with safe HTML escaping.
pub fn error_page_html(target_url: &str, error_message: &str) -> String {
    let lower_msg = error_message.to_ascii_lowercase();
    let is_network_unreachable = lower_msg.contains("unreachable") || lower_msg.contains("offline");
    let is_dns_failure = lower_msg.contains("dns")
        || lower_msg.contains("name resolution")
        || lower_msg.contains("lookup address");
    let title_text = if is_network_unreachable {
        "Network Unreachable"
    } else if is_dns_failure {
        "DNS Resolution Error"
    } else {
        "Could Not Connect"
    };
    let help_items = if is_network_unreachable {
        r#"        <p>- Verify that your Wi-Fi, Ethernet, or mobile hotspot connection is active.</p>
        <p>- Check whether airplane mode is enabled or VPN/proxy settings are misconfigured.</p>
        <p>- Ensure your router has external internet connectivity and valid default gateway routes.</p>
        <p>- Return to Mango home by entering "about:welcome" in the address bar.</p>"#
    } else if is_dns_failure {
        r#"        <p>- Could not resolve the server's domain address.</p>
        <p>- Check your internet connection and DNS server configuration.</p>
        <p>- Verify that the domain name is spelled correctly.</p>
        <p>- Return to Mango home by entering "about:welcome" in the address bar.</p>"#
    } else {
        r#"        <p>- Verify that your internet connection is active.</p>
        <p>- Check the URL spelling (e.g. https://example.com).</p>
        <p>- If the website uses an untrusted or expired TLS certificate, Mango's pure-Rust TLS validator safely refuses connection.</p>
        <p>- Return to Mango home by entering "about:welcome" in the address bar.</p>"#
    };

    format!(
        r#"<!DOCTYPE html>
<html>
<head>
    <title>Connection Error - Mango</title>
    <style>
        body {{ background-color: #f8fafc; margin: 24px; color: #1e293b; }}
        .error-box {{
            background-color: #ffffff;
            border-left-width: 4px;
            border-left-color: #ef4444;
            border-top-width: 1px;
            border-right-width: 1px;
            border-bottom-width: 1px;
            border-top-color: #e2e8f0;
            border-right-color: #e2e8f0;
            border-bottom-color: #e2e8f0;
            padding: 20px;
            margin-bottom: 16px;
        }}
        h1 {{ font-size: 22px; color: #dc2626; margin: 0px 0px 8px 0px; }}
        .url {{ font-size: 13px; color: #64748b; margin: 0px 0px 14px 0px; }}
        .message {{
            background-color: #fef2f2;
            color: #991b1b;
            padding: 10px;
            font-size: 13px;
            margin: 8px 0px;
        }}
        .help {{
            background-color: #ffffff;
            border-top-width: 1px;
            border-right-width: 1px;
            border-bottom-width: 1px;
            border-left-width: 1px;
            border-top-color: #e2e8f0;
            border-right-color: #e2e8f0;
            border-bottom-color: #e2e8f0;
            border-left-color: #e2e8f0;
            padding: 16px;
        }}
        h2 {{ font-size: 16px; color: #334155; margin: 0px 0px 8px 0px; }}
        p {{ font-size: 13px; color: #475569; margin: 4px 0px; }}
    </style>
</head>
<body>
    <div class="error-box">
        <h1>{}</h1>
        <p class="url">Target: {}</p>
        <div class="message">{}</div>
    </div>
    <div class="help">
        <h2>Troubleshooting Suggestions</h2>
{}
    </div>
</body>
</html>"#,
        title_text,
        html_escape(target_url),
        html_escape(error_message),
        help_items
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_html_escape() {
        assert_eq!(html_escape(""), "");
        assert_eq!(html_escape("hello"), "hello");
        assert_eq!(html_escape("&"), "&amp;");
        assert_eq!(html_escape("<"), "&lt;");
        assert_eq!(html_escape(">"), "&gt;");
        assert_eq!(html_escape("\""), "&quot;");
        assert_eq!(html_escape("'"), "&#39;");
        assert_eq!(
            html_escape("<script>alert('xss & more');</script>"),
            "&lt;script&gt;alert(&#39;xss &amp; more&#39;);&lt;/script&gt;"
        );
    }

    #[test]
    fn test_url_encoding() {
        // Empty string
        assert_eq!(url_encode(""), "");

        // Unreserved characters (should not be encoded)
        let unreserved = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_.~";
        assert_eq!(url_encode(unreserved), unreserved);

        // Spaces (encoded as +)
        assert_eq!(url_encode("hello world"), "hello+world");
        assert_eq!(url_encode("   "), "+++");

        // Reserved characters and symbols
        assert_eq!(
            url_encode("!*'();:@&=+$,/?%#[]"),
            "%21%2A%27%28%29%3B%3A%40%26%3D%2B%24%2C%2F%3F%25%23%5B%5D"
        );

        // Multi-byte Unicode characters
        assert_eq!(url_encode("🦀"), "%F0%9F%A6%80");
        assert_eq!(url_encode("résumé"), "r%C3%A9sum%C3%A9");
        assert_eq!(
            url_encode("こんにちは"),
            "%E3%81%93%E3%82%93%E3%81%AB%E3%81%A1%E3%81%AF"
        );

        // Mixed content
        assert_eq!(
            url_encode("hello & 🦀 world!"),
            "hello+%26+%F0%9F%A6%80+world%21"
        );
    }

    #[test]
    fn test_search_query_detection() {
        assert!(is_search_query("what is rust"));
        assert!(is_search_query("mango"));
        assert!(!is_search_query("https://google.com"));
        assert!(!is_search_query("HTTP://google.com"));
        assert!(!is_search_query("http://localhost:8080"));
        assert!(!is_search_query("localhost:3000"));
        assert!(!is_search_query("example.com"));
        assert!(!is_search_query("192.168.1.1"));
        assert!(!is_search_query("192.168.1.1:8080"));
        assert!(!is_search_query("[::1]"));
        assert!(!is_search_query("[::1]:8080"));
        assert!(!is_search_query("::1"));
        assert!(!is_search_query("about:blank"));
        assert!(!is_search_query("test:forms"));
    }

    #[test]
    fn test_error_page_html_escaping() {
        let html = error_page_html("<script>alert(1)</script>", "error & fail");
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("error &amp; fail"));
        assert!(html.contains("Could Not Connect"));
    }

    #[test]
    fn test_error_page_html_network_unreachable() {
        let html = error_page_html(
            "https://example.com",
            "Network is unreachable (os error 101)",
        );
        assert!(html.contains("Network Unreachable"));
        assert!(html.contains("Wi-Fi, Ethernet, or mobile hotspot"));
        assert!(html.contains("Network is unreachable"));
    }

    #[test]
    fn test_resolve_omnibox_input_auto_https() {
        assert_eq!(
            resolve_omnibox_input("example.com"),
            NavigationTarget::NetworkUrl("https://example.com".to_string())
        );
        assert_eq!(
            resolve_omnibox_input("wikipedia.org/wiki/Rust"),
            NavigationTarget::NetworkUrl("https://wikipedia.org/wiki/Rust".to_string())
        );
        assert_eq!(
            resolve_omnibox_input("http://insecure.example.com"),
            NavigationTarget::NetworkUrl("http://insecure.example.com".to_string())
        );
    }

    #[test]
    fn test_is_special_or_local_page() {
        // Positive cases (special protocols and raw HTML)
        assert!(is_special_or_local_page("<html><body>"));
        assert!(is_special_or_local_page("<!DOCTYPE html>"));
        assert!(is_special_or_local_page("data:text/html,<h1>Hello</h1>"));
        assert!(is_special_or_local_page("about:blank"));
        assert!(is_special_or_local_page("about:welcome"));
        assert!(is_special_or_local_page("test:suite"));

        // Case insensitivity and whitespace trimming
        assert!(is_special_or_local_page("  ABOUT:BLANK  "));
        assert!(is_special_or_local_page("\tDaTa:text/plain,hi\n"));
        assert!(is_special_or_local_page(" TEST:forms "));

        // Negative cases
        assert!(!is_special_or_local_page("http://example.com"));
        assert!(!is_special_or_local_page("https://google.com"));
        assert!(!is_special_or_local_page("file:///var/log/syslog"));
        assert!(!is_special_or_local_page("search query"));
        assert!(!is_special_or_local_page("localhost:8080"));
        assert!(!is_special_or_local_page("example.com"));
    }
}
