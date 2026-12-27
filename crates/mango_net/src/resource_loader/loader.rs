use std::sync::Arc;

use super::data_uri::decode_data_uri_bytes;
use super::preload::{PreloadScanResult, origin_of, scan_html_for_preloads};
use crate::cache::ResourceCache;
use crate::http::{HttpClient, HttpResponse, NetworkError};
use crate::url::Url;

/// Represents a successfully fetched HTML document with its final URL and metadata.
#[derive(Debug, Clone)]
pub struct FetchedDocument {
    pub url: Url,
    pub html: String,
    pub status: u16,
    pub content_type: String,
    pub encoding: crate::encoding::Encoding,
}

/// Coordinates network resource loading for HTML pages, external CSS, and images.
#[derive(Clone)]
pub struct ResourceLoader {
    pub(crate) client: HttpClient,
    pub(crate) cache: Arc<ResourceCache>,
    /// HSTS policy store (RFC 6797) — upgrades `http://` navigations for known hosts.
    pub(crate) hsts: Arc<std::sync::Mutex<crate::security::HstsStore>>,
    /// Active `Content-Security-Policy` policies, keyed by page origin.
    /// Populated as documents load; consulted before every subresource fetch.
    pub(crate) csp_by_origin:
        Arc<std::sync::Mutex<std::collections::HashMap<String, Vec<crate::security::CspPolicy>>>>,
    /// HTTP/2 multiplexing connection pool with stream priority scheduling.
    pub http2_pool: Arc<std::sync::Mutex<crate::http2::Http2ConnectionPool>>,
}

impl Default for ResourceLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceLoader {
    /// Creates a new `ResourceLoader` with standard HTTP client and in-memory cache.
    pub fn new() -> Self {
        Self::with_cookie_jar(Arc::new(std::sync::Mutex::new(
            crate::cookies::CookieJar::new(),
        )))
    }

    /// Creates a `ResourceLoader` backed by a caller-owned cookie jar.
    ///
    /// Passing a shared jar lets the browser persist cookies across restarts
    /// and expose the same jar to `document.cookie`.
    pub fn with_cookie_jar(jar: Arc<std::sync::Mutex<crate::cookies::CookieJar>>) -> Self {
        let pool = Arc::new(std::sync::Mutex::new(
            crate::http2::Http2ConnectionPool::new(),
        ));
        Self {
            client: HttpClient::with_http2_pool(
                std::time::Duration::from_secs(30),
                jar,
                pool.clone(),
            ),
            cache: Arc::new(ResourceCache::new()),
            hsts: Arc::new(std::sync::Mutex::new(crate::security::HstsStore::new())),
            csp_by_origin: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            http2_pool: pool,
        }
    }

    /// Returns a handle to the HTTP/2 connection pool.
    pub fn http2_pool(&self) -> Arc<std::sync::Mutex<crate::http2::Http2ConnectionPool>> {
        self.http2_pool.clone()
    }

    /// Maps a CSP resource directive to the corresponding HTTP/2 stream priority.
    pub fn priority_for_directive(
        directive: crate::security::ResourceDirective,
    ) -> crate::http2::StreamPriority {
        match directive {
            crate::security::ResourceDirective::Style => crate::http2::StreamPriority::STYLE,
            crate::security::ResourceDirective::Script => crate::http2::StreamPriority::SCRIPT,
            crate::security::ResourceDirective::Font => crate::http2::StreamPriority::FONT,
            crate::security::ResourceDirective::Image
            | crate::security::ResourceDirective::Media => crate::http2::StreamPriority::IMAGE,
            _ => crate::http2::StreamPriority::LOW,
        }
    }

    /// Maps a CSP resource directive to a `SubresourcePriority` classification.
    pub fn subresource_priority(
        directive: crate::security::ResourceDirective,
    ) -> crate::http2::SubresourcePriority {
        match directive {
            crate::security::ResourceDirective::Style => crate::http2::SubresourcePriority::Style,
            crate::security::ResourceDirective::Script => crate::http2::SubresourcePriority::Script,
            crate::security::ResourceDirective::Font => crate::http2::SubresourcePriority::Font,
            crate::security::ResourceDirective::Image => crate::http2::SubresourcePriority::Image,
            _ => crate::http2::SubresourcePriority::Other,
        }
    }

    /// Registers a prioritized HTTP/2 request on the origin's session and returns the stream ID and priority.
    pub fn register_http2_request(
        &self,
        origin: &str,
        path: &str,
        resource_type: crate::http2::SubresourcePriority,
    ) -> (u32, crate::http2::StreamPriority) {
        let session_arc = self
            .http2_pool
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_create(origin);
        let mut session = session_arc.lock().unwrap_or_else(|e| e.into_inner());
        let priority = crate::http2::StreamPriority::for_resource_type(resource_type);
        let headers = [(":method", "GET"), (":path", path), (":scheme", "https")];
        let stream_id = session.send_request_with_priority(&headers, true, priority);
        (stream_id, priority)
    }

    /// Returns a handle to the shared cookie jar used for requests.
    pub fn cookie_jar(&self) -> Arc<std::sync::Mutex<crate::cookies::CookieJar>> {
        self.client.cookie_jar.clone()
    }

    /// Decodes a network body using the full charset precedence chain:
    /// BOM → `Content-Type; charset=` → `<meta charset>` prescan → UTF-8.
    ///
    /// Stylesheets, scripts, and documents all follow the same rules as HTML
    /// (`<meta charset>` detection, BOM sniffing, and Content-Type charset handling).
    pub(crate) fn decode_text(body: &[u8], content_type: Option<&str>) -> String {
        let encoding = crate::encoding::detect_encoding(body, content_type);
        crate::encoding::decode_with(body, encoding)
    }

    /// Records all `Content-Security-Policy` headers of a just-loaded document,
    /// keyed by normalized document URL (fragment stripped) and bounded to prevent
    /// unbounded growth or cross-path policy overwrites within the same origin.
    pub(crate) fn remember_csp(
        &self,
        page_url: &crate::url::Url,
        headers: &std::collections::HashMap<String, String>,
    ) {
        const MAX_CSP_ENTRIES: usize = 256;
        let security = crate::security::SecurityHeaders::from_headers(headers);
        let key = crate::cache::normalize_cache_key(&page_url.to_string()).to_string();
        if let Ok(mut map) = self.csp_by_origin.lock() {
            if security.content_security_policies.is_empty() {
                map.remove(&key);
                return;
            }
            if !map.contains_key(&key)
                && map.len() >= MAX_CSP_ENTRIES
                && let Some(evict) = map.keys().next().cloned()
            {
                map.remove(&evict);
            }
            map.insert(key, security.content_security_policies);
        }
    }

    /// Returns the primary effective CSP for the page a subresource belongs to.
    pub fn csp_for(&self, page_url: &crate::url::Url) -> Option<crate::security::CspPolicy> {
        self.csp_policies_for(page_url).into_iter().next()
    }

    /// Returns all effective CSP policies for the page a subresource belongs to.
    pub fn csp_policies_for(&self, page_url: &crate::url::Url) -> Vec<crate::security::CspPolicy> {
        let key = crate::cache::normalize_cache_key(&page_url.to_string()).to_string();
        self.csp_by_origin
            .lock()
            .ok()
            .and_then(|map| map.get(&key).cloned())
            .unwrap_or_default()
    }

    /// Blocks a subresource when CSP or mixed-content rules forbid it.
    ///
    /// When multiple CSP policies exist, all enforced policies must allow the resource.
    /// `active` is `true` for scripts, styles, and fonts (always blocked on an
    /// HTTPS page when served over HTTP) and `false` for images/media.
    pub(crate) fn guard_subresource(
        &self,
        directive: crate::security::ResourceDirective,
        page_url: &crate::url::Url,
        resource_url: &str,
        active: bool,
    ) -> Result<(), NetworkError> {
        self.guard_subresource_with_nonce(directive, page_url, resource_url, active, None)
    }

    /// Blocks a subresource when CSP or mixed-content rules forbid it, checking both URL and optional nonce.
    pub(crate) fn guard_subresource_with_nonce(
        &self,
        directive: crate::security::ResourceDirective,
        page_url: &crate::url::Url,
        resource_url: &str,
        active: bool,
        nonce: Option<&str>,
    ) -> Result<(), NetworkError> {
        let policies = self.csp_policies_for(page_url);
        if !policies.is_empty() {
            let origin = origin_of(page_url).unwrap_or_default();
            for policy in &policies {
                let allowed_by_url = policy.is_allowed(directive, resource_url, &origin);
                let allowed_by_nonce = nonce.is_some_and(|n| policy.allows_nonce(directive, n));
                if !allowed_by_url && !allowed_by_nonce {
                    log::debug!("CSP blocked {:?} resource {}", directive, resource_url);
                    return Err(NetworkError::Other(format!(
                        "Blocked by Content-Security-Policy: {resource_url}"
                    )));
                }
            }
        }
        if crate::security::blocks_mixed_content(&page_url.as_str(), resource_url, active) {
            log::warn!("Blocked mixed content: {resource_url}");
            return Err(NetworkError::Other(format!(
                "Blocked mixed content: {resource_url}"
            )));
        }
        Ok(())
    }

    /// Records an HSTS policy from a response's `Strict-Transport-Security` header.
    pub fn record_hsts(&self, host: &str, header_value: &str) {
        if let Some(directive) = crate::security::HstsDirective::parse(header_value)
            && let Ok(mut store) = self.hsts.lock()
        {
            store.record(host, directive);
        }
    }

    /// Returns true when `url` should be upgraded to HTTPS because of HSTS.
    pub fn requires_https_upgrade(&self, url: &str) -> bool {
        self.hsts
            .lock()
            .map(|store| store.should_upgrade(url))
            .unwrap_or(false)
    }

    /// Number of active HSTS policies (diagnostics/tests).
    pub fn hsts_policy_count(&self) -> usize {
        self.hsts.lock().map(|s| s.len()).unwrap_or(0)
    }

    /// Upgrades `http://` URLs to `https://` for preloaded or dynamically learned HSTS hosts.
    pub(crate) fn resolve_hsts_url(&self, url: &Url) -> Url {
        if !url.scheme.eq_ignore_ascii_case("http") {
            return url.clone();
        }
        let host = url.host.as_deref().unwrap_or("");
        if matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
            return url.clone();
        }
        let url_str = url.as_str();
        if crate::tls::requires_https(url) || self.requires_https_upgrade(&url_str) {
            let upgraded = url_str.replacen("http://", "https://", 1);
            if let Ok(u) = Url::parse(&upgraded) {
                return u;
            }
        }
        url.clone()
    }

    fn record_response_security(
        &self,
        effective_url: &Url,
        headers: &std::collections::HashMap<String, String>,
    ) {
        if effective_url.scheme.eq_ignore_ascii_case("https")
            && let Some(hsts_header) = headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("strict-transport-security"))
                .map(|(_, v)| v.as_str())
            && let Some(host) = effective_url.host.as_deref()
        {
            self.record_hsts(host, hsts_header);
        }
        self.remember_csp(effective_url, headers);
    }

    fn cached_document(&self, url: &Url) -> Option<FetchedDocument> {
        let url_key = url.as_str();
        let cached = self.cache.get(&url_key)?;
        let effective_url = cached
            .final_url
            .as_deref()
            .and_then(|u| Url::parse(u).ok())
            .unwrap_or_else(|| url.clone());
        self.record_response_security(&effective_url, &cached.headers);
        let (html, encoding) = crate::encoding::decode_html_bytes_with_encoding(
            &cached.body,
            Some(cached.content_type.as_str()),
        );
        Some(FetchedDocument {
            url: effective_url,
            html,
            status: cached.status,
            content_type: cached.content_type.clone(),
            encoding,
        })
    }

    fn finish_document_response(
        &self,
        url_key: &str,
        resp: HttpResponse,
        store_in_cache: bool,
    ) -> FetchedDocument {
        let content_type = resp.content_type().unwrap_or("text/html").to_string();
        let final_url = resp.final_url.clone();
        self.record_response_security(&final_url, &resp.headers);
        let (html, encoding) = crate::encoding::decode_html_bytes_with_encoding(
            &resp.body,
            Some(content_type.as_str()),
        );
        if store_in_cache {
            let final_key = final_url.as_str();
            self.cache.insert_with_final_url(
                url_key,
                &final_key,
                &content_type,
                resp.status,
                resp.headers,
                resp.body,
            );
        }
        FetchedDocument {
            url: final_url,
            html,
            status: resp.status,
            content_type,
            encoding,
        }
    }

    /// Fetches an HTML document from the given URL, following redirects.
    pub fn fetch_document(&self, url: &Url) -> Result<FetchedDocument, NetworkError> {
        if url.scheme.eq_ignore_ascii_case("data") {
            let bytes = decode_data_uri_bytes(&url.as_str())?;
            let (html, encoding) =
                crate::encoding::decode_html_bytes_with_encoding(&bytes, Some("text/html"));
            return Ok(FetchedDocument {
                url: url.clone(),
                html,
                status: 200,
                content_type: "text/html".to_string(),
                encoding,
            });
        }

        let effective_url = self.resolve_hsts_url(url);
        let url_key = effective_url.as_str();
        if let Some(doc) = self.cached_document(&effective_url) {
            return Ok(doc);
        }

        let resp = self.client.fetch(&effective_url)?;
        Ok(self.finish_document_response(&url_key, resp, true))
    }

    /// Fetches an HTML document while streaming incoming chunks to `on_chunk`.
    ///
    /// This enables progressive speculative preload scanning and incremental
    /// HTML parsing during network transfer.
    pub fn fetch_document_streaming<F: FnMut(&[u8]) -> bool>(
        &self,
        url: &Url,
        on_chunk: F,
    ) -> Result<FetchedDocument, NetworkError> {
        if url.scheme.eq_ignore_ascii_case("data") {
            let bytes = decode_data_uri_bytes(&url.as_str())?;
            let (html, encoding) =
                crate::encoding::decode_html_bytes_with_encoding(&bytes, Some("text/html"));
            return Ok(FetchedDocument {
                url: url.clone(),
                html,
                status: 200,
                content_type: "text/html".to_string(),
                encoding,
            });
        }

        let effective_url = self.resolve_hsts_url(url);
        let url_key = effective_url.as_str();
        if let Some(doc) = self.cached_document(&effective_url) {
            return Ok(doc);
        }

        let resp = self.client.fetch_streaming(&effective_url, on_chunk)?;
        Ok(self.finish_document_response(&url_key, resp, true))
    }

    /// Submits a form or data via HTTP POST and returns the fetched document.
    pub fn post_document(
        &self,
        url: &Url,
        body: &[u8],
        content_type: &str,
    ) -> Result<FetchedDocument, NetworkError> {
        let effective_url = self.resolve_hsts_url(url);
        let url_key = effective_url.as_str();
        let resp = self
            .client
            .post_with_body(&effective_url, body, content_type)?;
        Ok(self.finish_document_response(&url_key, resp, false))
    }

    /// Fetches an external stylesheet, resolving `href` relative to `base_url`.
    ///
    /// Utilizes the in-memory cache to avoid duplicate downloads of identical stylesheets.
    pub fn fetch_stylesheet(&self, base_url: &Url, href: &str) -> Result<String, NetworkError> {
        let trimmed = href.trim();
        if trimmed.starts_with("data:") {
            self.guard_subresource(
                crate::security::ResourceDirective::Style,
                base_url,
                trimmed,
                true,
            )?;
            let bytes = decode_data_uri_bytes(trimmed)?;
            return Ok(Self::decode_text(&bytes, Some("text/css")));
        }

        let resolved_url = self.resolve_hsts_url(
            &base_url
                .resolve(trimmed)
                .map_err(|e| NetworkError::InvalidUrl(e.to_string()))?,
        );
        self.guard_subresource(
            crate::security::ResourceDirective::Style,
            base_url,
            &resolved_url.as_str(),
            true,
        )?;
        let url_key = resolved_url.as_str();

        if resolved_url.scheme == "file" {
            if base_url.scheme != "file" {
                return Err(NetworkError::Other(
                    "Blocked cross-scheme file:// subresource fetch".to_string(),
                ));
            }
            let path = url_key
                .strip_prefix("file://")
                .or_else(|| url_key.strip_prefix("file:"))
                .unwrap_or(&resolved_url.path);
            let decoded_bytes = super::data_uri::decode_percent_bytes(path);
            let decoded = String::from_utf8_lossy(&decoded_bytes);
            let bytes = std::fs::read(decoded.as_ref())
                .map_err(|e| NetworkError::Other(format!("file read failed: {e}")))?;
            if bytes.len() > 16 * 1024 * 1024 {
                return Err(NetworkError::Other(
                    "file:// subresource exceeds 16MB limit".to_string(),
                ));
            }
            return Ok(String::from_utf8_lossy(&bytes).into_owned());
        }

        // 1. Check cache
        if let Some(cached) = self.cache.get(&url_key) {
            return Ok(Self::decode_text(
                &cached.body,
                Some(cached.content_type.as_str()),
            ));
        }

        // 2. Fetch over network as subresource (is_top_level=false with initiator)
        let resp = self.client.fetch_with_context_and_priority(
            &resolved_url,
            Some(base_url),
            false,
            true,
            crate::http2::SubresourcePriority::Style,
        )?;
        if !resp.is_success() {
            return Err(NetworkError::HttpError(resp.status, resp.status_text));
        }

        let css_text = Self::decode_text(&resp.body, resp.content_type());
        let content_type = resp.content_type().unwrap_or("text/css").to_string();
        let status = resp.status;
        let headers = resp.headers;
        let body = resp.body;

        // 3. Store in cache
        self.cache
            .insert(&url_key, &content_type, status, headers, body, None);

        Ok(css_text)
    }

    /// Fetches an external script, resolving `src` relative to `base_url`.
    ///
    /// Utilizes the in-memory cache and validates content type to avoid executing HTML 404 pages.
    pub fn fetch_script(&self, base_url: &Url, src: &str) -> Result<String, NetworkError> {
        self.fetch_script_with_nonce(base_url, src, None)
    }

    /// Fetches an external script with an optional CSP nonce, resolving `src` relative to `base_url`.
    pub fn fetch_script_with_nonce(
        &self,
        base_url: &Url,
        src: &str,
        nonce: Option<&str>,
    ) -> Result<String, NetworkError> {
        let trimmed = src.trim();
        if trimmed.starts_with("data:") {
            self.guard_subresource_with_nonce(
                crate::security::ResourceDirective::Script,
                base_url,
                trimmed,
                true,
                nonce,
            )?;
            let bytes = decode_data_uri_bytes(trimmed)?;
            return Ok(Self::decode_text(&bytes, Some("application/javascript")));
        }

        let resolved_url = self.resolve_hsts_url(
            &base_url
                .resolve(trimmed)
                .map_err(|e| NetworkError::InvalidUrl(e.to_string()))?,
        );
        self.guard_subresource_with_nonce(
            crate::security::ResourceDirective::Script,
            base_url,
            &resolved_url.as_str(),
            true,
            nonce,
        )?;
        let url_key = resolved_url.as_str();

        if resolved_url.scheme == "file" {
            if base_url.scheme != "file" {
                return Err(NetworkError::Other(
                    "Blocked cross-scheme file:// subresource fetch".to_string(),
                ));
            }
            let path = url_key
                .strip_prefix("file://")
                .or_else(|| url_key.strip_prefix("file:"))
                .unwrap_or(&resolved_url.path);
            let decoded_bytes = super::data_uri::decode_percent_bytes(path);
            let decoded = String::from_utf8_lossy(&decoded_bytes);
            let bytes = std::fs::read(decoded.as_ref())
                .map_err(|e| NetworkError::Other(format!("file read failed: {e}")))?;
            if bytes.len() > 16 * 1024 * 1024 {
                return Err(NetworkError::Other(
                    "file:// subresource exceeds 16MB limit".to_string(),
                ));
            }
            return Ok(String::from_utf8_lossy(&bytes).into_owned());
        }

        // 1. Check cache
        if let Some(cached) = self.cache.get(&url_key) {
            return Ok(Self::decode_text(
                &cached.body,
                Some(cached.content_type.as_str()),
            ));
        }

        // 2. Fetch over network as subresource (is_top_level=false with initiator)
        let resp = self.client.fetch_with_context_and_priority(
            &resolved_url,
            Some(base_url),
            false,
            true,
            crate::http2::SubresourcePriority::Script,
        )?;
        if !resp.is_success() {
            return Err(NetworkError::HttpError(resp.status, resp.status_text));
        }

        let ct = resp.content_type().unwrap_or("").to_ascii_lowercase();
        if ct.contains("text/html") {
            return Err(NetworkError::Other(
                "Refusing to execute HTML response as script".to_string(),
            ));
        }

        let script_text = Self::decode_text(&resp.body, resp.content_type());
        let content_type = resp
            .content_type()
            .unwrap_or("application/javascript")
            .to_string();
        let status = resp.status;
        let headers = resp.headers;
        let body = resp.body;

        // 3. Store in cache
        self.cache
            .insert(&url_key, &content_type, status, headers, body, None);

        Ok(script_text)
    }

    /// Fetches image bytes, resolving `src` relative to `base_url`.
    ///
    /// Supports `data:` URIs directly without network calls, and caches remote HTTP/HTTPS images.
    pub fn fetch_image_bytes(&self, base_url: &Url, src: &str) -> Result<Vec<u8>, NetworkError> {
        let trimmed = src.trim();

        // Data URIs are self-contained but must satisfy CSP
        if trimmed.starts_with("data:") {
            self.guard_subresource(
                crate::security::ResourceDirective::Image,
                base_url,
                trimmed,
                false,
            )?;
            return decode_data_uri_bytes(trimmed);
        }

        let resolved_url = self.resolve_hsts_url(
            &base_url
                .resolve(trimmed)
                .map_err(|e| NetworkError::InvalidUrl(e.to_string()))?,
        );
        self.guard_subresource(
            crate::security::ResourceDirective::Image,
            base_url,
            &resolved_url.as_str(),
            false,
        )?;
        let url_key = resolved_url.as_str();

        if resolved_url.scheme == "file" {
            if base_url.scheme != "file" {
                return Err(NetworkError::Other(
                    "Blocked cross-scheme file:// subresource fetch".to_string(),
                ));
            }
            let path = url_key
                .strip_prefix("file://")
                .or_else(|| url_key.strip_prefix("file:"))
                .unwrap_or(&resolved_url.path);
            let decoded_bytes = super::data_uri::decode_percent_bytes(path);
            let decoded = String::from_utf8_lossy(&decoded_bytes);
            let bytes = std::fs::read(decoded.as_ref())
                .map_err(|e| NetworkError::Other(format!("file read failed: {e}")))?;
            if bytes.len() > 16 * 1024 * 1024 {
                return Err(NetworkError::Other(
                    "file:// subresource exceeds 16MB limit".to_string(),
                ));
            }
            return Ok(bytes);
        }

        // 1. Check cache
        if let Some(cached) = self.cache.get(&url_key) {
            return Ok(cached.body.to_vec());
        }

        // 2. Fetch over network as subresource (is_top_level=false with initiator)
        let resp: HttpResponse = self.client.fetch_with_context_and_priority(
            &resolved_url,
            Some(base_url),
            false,
            true,
            crate::http2::SubresourcePriority::Image,
        )?;
        if !resp.is_success() {
            return Err(NetworkError::HttpError(resp.status, resp.status_text));
        }

        let content_type = resp.content_type().unwrap_or("image/png").to_string();
        let status = resp.status;
        let headers = resp.headers;
        let body = resp.body;
        let out = body.to_vec();

        // 3. Store in cache (zero-copy Bytes clone)
        self.cache
            .insert(&url_key, &content_type, status, headers, body, None);

        Ok(out)
    }

    /// Fetches font bytes, resolving `src` relative to `base_url`.
    ///
    /// Supports `data:` URIs directly without network calls, and caches remote HTTP/HTTPS fonts.
    pub fn fetch_font_bytes(&self, base_url: &Url, src: &str) -> Result<Vec<u8>, NetworkError> {
        let trimmed = src.trim();

        // Data URIs are self-contained but must satisfy CSP
        if trimmed.starts_with("data:") {
            self.guard_subresource(
                crate::security::ResourceDirective::Font,
                base_url,
                trimmed,
                true,
            )?;
            return decode_data_uri_bytes(trimmed);
        }

        let resolved_url = self.resolve_hsts_url(
            &base_url
                .resolve(trimmed)
                .map_err(|e| NetworkError::InvalidUrl(e.to_string()))?,
        );
        self.guard_subresource(
            crate::security::ResourceDirective::Font,
            base_url,
            &resolved_url.as_str(),
            true,
        )?;
        let url_key = resolved_url.as_str();

        if resolved_url.scheme == "file" {
            if base_url.scheme != "file" {
                return Err(NetworkError::Other(
                    "Blocked cross-scheme file:// subresource fetch".to_string(),
                ));
            }
            let path = url_key
                .strip_prefix("file://")
                .or_else(|| url_key.strip_prefix("file:"))
                .unwrap_or(&resolved_url.path);
            let decoded_bytes = super::data_uri::decode_percent_bytes(path);
            let decoded = String::from_utf8_lossy(&decoded_bytes);
            let bytes = std::fs::read(decoded.as_ref())
                .map_err(|e| NetworkError::Other(format!("file read failed: {e}")))?;
            if bytes.len() > 16 * 1024 * 1024 {
                return Err(NetworkError::Other(
                    "file:// subresource exceeds 16MB limit".to_string(),
                ));
            }
            return Ok(bytes);
        }

        // 1. Check cache
        if let Some(cached) = self.cache.get(&url_key) {
            return Ok(cached.body.to_vec());
        }

        // 2. Fetch over network as subresource (is_top_level=false with initiator)
        let resp: HttpResponse = self.client.fetch_with_context_and_priority(
            &resolved_url,
            Some(base_url),
            false,
            true,
            crate::http2::SubresourcePriority::Font,
        )?;
        if !resp.is_success() {
            return Err(NetworkError::HttpError(resp.status, resp.status_text));
        }

        let content_type = resp.content_type().unwrap_or("font/woff2").to_string();
        if content_type.starts_with("text/html")
            || resp.body.starts_with(b"<!DOC")
            || resp.body.starts_with(b"<!doc")
            || resp.body.starts_with(b"<html")
            || resp.body.starts_with(b"<HTML")
        {
            return Err(NetworkError::Other(
                "Received HTML instead of binary font data".into(),
            ));
        }
        let status = resp.status;
        let headers = resp.headers;
        let body = resp.body;
        let out = body.to_vec();

        // 3. Store in cache (zero-copy Bytes)
        self.cache
            .insert(&url_key, &content_type, status, headers, body, None);

        Ok(out)
    }

    /// Access the underlying cache directly.
    pub fn cache(&self) -> &ResourceCache {
        &self.cache
    }

    /// Returns a cloned Arc handle to the underlying resource cache.
    pub fn cache_arc(&self) -> Arc<ResourceCache> {
        self.cache.clone()
    }

    /// Fetches multiple subresources concurrently multiplexed over HTTP/2 sessions with stream priority scheduling.
    pub fn fetch_subresources_multiplexed(
        &self,
        base_url: &Url,
        resources: &[(&str, crate::http2::SubresourcePriority)],
    ) -> Vec<Result<Vec<u8>, NetworkError>> {
        if resources.is_empty() {
            return Vec::new();
        }

        let mut multiplexed_reqs = Vec::new();
        for (src, prio) in resources {
            if let Ok(resolved) = base_url.resolve(src) {
                multiplexed_reqs.push(crate::http2::MultiplexedRequest::get(resolved, *prio));
            }
        }

        // Dispatch batch across the HTTP/2 connection pool
        let _stream_map =
            crate::http2::dispatch_multiplexed_batch(&self.http2_pool, &multiplexed_reqs);

        // Fetch each resource respecting cache and priority
        let mut results = Vec::with_capacity(resources.len());
        for (src, prio) in resources {
            let res = match prio {
                crate::http2::SubresourcePriority::Style => {
                    self.fetch_stylesheet(base_url, src).map(|s| s.into_bytes())
                }
                crate::http2::SubresourcePriority::Script => {
                    self.fetch_script(base_url, src).map(|s| s.into_bytes())
                }
                crate::http2::SubresourcePriority::Font => self.fetch_font_bytes(base_url, src),
                _ => self.fetch_image_bytes(base_url, src),
            };
            results.push(res);
        }

        results
    }

    /// Executes the fast preload scanner on an HTML document (PRD 10.3)
    /// and pre-resolves DNS for preconnect/dns-prefetch targets.
    pub fn scan_and_preload(
        &self,
        html: &str,
        base_url: &Url,
        dns_cache: Option<&crate::dns::DnsCache>,
    ) -> PreloadScanResult {
        let scan = scan_html_for_preloads(html, base_url);

        // Pre-resolve DNS for preconnect and dns-prefetch hosts.
        // Bounded 2s timeout + singleflight: never stall page load on dead DNS.
        if let Some(dns) = dns_cache {
            let dns_timeout = std::time::Duration::from_secs(2);
            for host in &scan.dns_prefetch_hosts {
                let _ = dns.resolve_singleflight(host, 443, dns_timeout);
            }
            for preconnect in &scan.preconnect_urls {
                if let Ok(u) = Url::parse(preconnect)
                    && let Some(h) = &u.host
                {
                    let port = u.port.unwrap_or(if u.scheme == "https" { 443 } else { 80 });
                    let _ = dns.resolve_singleflight(h, port, dns_timeout);
                }
            }
        }

        scan
    }
}
