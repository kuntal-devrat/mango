use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use crate::op_compat::OpState;
use mango_net::http::HttpClient;
use mango_net::url::Url;

use crate::dom_bindings::CookieStore;
use crate::web_apis::SharedEventLoop;
use crate::worker::BlobRegistry;

// ── Bounded Background Fetch Worker Pool ─────────────────────────────────────

const FETCH_WORKER_COUNT: usize = 6;

type FetchJob = Box<dyn FnOnce() + Send + 'static>;

fn fetch_pool_tx() -> &'static mpsc::Sender<FetchJob> {
    static TX: OnceLock<mpsc::Sender<FetchJob>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<FetchJob>();
        let shared_rx = Arc::new(Mutex::new(rx));
        for i in 0..FETCH_WORKER_COUNT {
            let rx_clone = Arc::clone(&shared_rx);
            let _ = std::thread::Builder::new()
                .name(format!("mango-js-fetch-{i}"))
                .spawn(move || {
                    loop {
                        let job = {
                            let Ok(guard) = rx_clone.lock() else {
                                break;
                            };
                            guard.recv()
                        };
                        match job {
                            Ok(f) => f(),
                            Err(_) => break,
                        }
                    }
                });
        }
        tx
    })
}

// ── Fetch ────────────────────────────────────────────────────────────────────

fn parse_headers_json(json: &str) -> Vec<(String, String)> {
    let trimmed = json.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return Vec::new();
    }
    if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(trimmed) {
        return map
            .into_iter()
            .filter_map(|(k, v)| {
                let val = match v {
                    serde_json::Value::String(s) => s,
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::Bool(b) => b.to_string(),
                    _ => return None,
                };
                if k.is_empty() { None } else { Some((k, val)) }
            })
            .collect();
    }
    Vec::new()
}

fn encode_base64_bytes(bytes: &[u8]) -> String {
    crate::web_apis::encode_base64_bytes(bytes)
}

fn format_fetch_response_json(
    result: Result<mango_net::HttpResponse, String>,
    requested_url: &str,
) -> String {
    match result {
        Ok(resp) => {
            // Only emit base64 for non-UTF-8 binary payloads; valid UTF-8 text/JSON/HTML/JS
            // avoids double memory + base64 encoding overhead.
            let (body_str, body_b64) = match std::str::from_utf8(&resp.body) {
                Ok(utf8) => (utf8.to_string(), String::new()),
                Err(_) => (resp.body_as_string(), encode_base64_bytes(&resp.body)),
            };
            let ct = resp
                .headers
                .get("content-type")
                .cloned()
                .unwrap_or_else(|| "text/plain".to_string());
            let final_url = resp.final_url.as_str();
            let redirected = !final_url.is_empty() && final_url != requested_url;
            let v = serde_json::json!({
                "ok": resp.is_success(),
                "status": resp.status,
                "statusText": resp.status_text,
                "url": final_url,
                "redirected": redirected,
                "contentType": ct,
                "headers": resp.headers,
                "body": body_str,
                "bodyBase64": body_b64,
                "error": null,
            });
            serde_json::to_string(&v).unwrap_or_else(|_| "{}".to_string())
        }
        Err(e) => {
            let v = serde_json::json!({
                "ok": false,
                "status": 0,
                "statusText": "",
                "url": "",
                "redirected": false,
                "contentType": "",
                "headers": {},
                "body": "",
                "bodyBase64": "",
                "error": e,
            });
            serde_json::to_string(&v).unwrap_or_else(|_| "{}".to_string())
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_fetch_request(
    client: &HttpClient,
    blobs: Option<&BlobRegistry>,
    url_str: &str,
    method_str: &str,
    headers_json: &str,
    body_str: &str,
    origin_str: &str,
    mode_str: &str,
    creds_bool: bool,
) -> Result<mango_net::HttpResponse, String> {
    let method_upper = method_str.to_uppercase();
    let mode_lower = mode_str.to_lowercase();

    if url_str.starts_with("blob:") {
        if method_upper != "GET" && method_upper != "HEAD" {
            return Err(format!("Unsupported method {method_upper} for blob: URL"));
        }
        let entry = blobs
            .and_then(|reg| reg.lock().ok())
            .and_then(|map| map.get(url_str).cloned())
            .ok_or_else(|| format!("Blob URL not found: {url_str}"))?;
        let mut headers = HashMap::new();
        let ct = if entry.content_type.is_empty() {
            "application/octet-stream".to_string()
        } else {
            entry.content_type
        };
        headers.insert("content-type".to_string(), ct);
        headers.insert("content-length".to_string(), entry.bytes.len().to_string());
        let body = if method_upper == "HEAD" {
            Vec::new()
        } else {
            entry.bytes
        };
        return Ok(mango_net::HttpResponse {
            final_url: Url::parse(url_str).unwrap_or_else(|_| Url::parse("about:blank").unwrap()),
            status: 200,
            status_text: "OK".to_string(),
            headers,
            version: mango_net::http2::HttpVersion::Http11,
            body: body.into(),
        });
    }

    let mut custom_headers = parse_headers_json(headers_json);
    let url = Url::parse(url_str).map_err(|e| format!("Invalid URL: {e}"))?;

    let is_cross_origin =
        !origin_str.is_empty() && !mango_net::security::is_same_origin(origin_str, url_str);

    if is_cross_origin {
        if mode_lower == "same-origin" {
            return Err(
                "Same-Origin Policy: request to cross-origin resource blocked in same-origin mode"
                    .to_string(),
            );
        }

        if mode_lower == "cors" {
            let headers_map: HashMap<String, String> = custom_headers.iter().cloned().collect();
            let is_simple =
                mango_net::security::is_cors_simple_request(&method_upper, &headers_map);
            if !is_simple {
                let mut preflight_headers = Vec::new();
                preflight_headers.push(("Origin".to_string(), origin_str.to_string()));
                preflight_headers.push((
                    "Access-Control-Request-Method".to_string(),
                    method_upper.clone(),
                ));
                let req_h_keys: Vec<String> =
                    custom_headers.iter().map(|(k, _)| k.clone()).collect();
                if !req_h_keys.is_empty() {
                    preflight_headers.push((
                        "Access-Control-Request-Headers".to_string(),
                        req_h_keys.join(", "),
                    ));
                }
                let preflight_resp = client
                    .request("OPTIONS", &url, &preflight_headers, None)
                    .map_err(|e| format!("CORS preflight failed: {e}"))?;

                let header_refs: Vec<&str> = req_h_keys.iter().map(|s| s.as_str()).collect();
                mango_net::security::validate_cors_preflight(
                    preflight_resp.status,
                    &preflight_resp.headers,
                    origin_str,
                    &method_upper,
                    &header_refs,
                )
                .map_err(|e| format!("CORS preflight validation rejected: {e}"))?;
            }
            custom_headers.retain(|(k, _)| !k.eq_ignore_ascii_case("Origin"));
            custom_headers.push(("Origin".to_string(), origin_str.to_string()));
        }
    }

    let body_opt = if body_str.is_empty() {
        None
    } else {
        Some(body_str.as_bytes())
    };

    let mut resp = client
        .request(&method_upper, &url, &custom_headers, body_opt)
        .map_err(|e| e.to_string())?;

    if is_cross_origin && mode_lower == "cors" {
        let exposed =
            mango_net::security::validate_cors_response(&resp.headers, origin_str, creds_bool)
                .map_err(|e| format!("CORS response validation failed: {e}"))?;
        resp.headers
            .retain(|k, _| exposed.contains(&k.to_ascii_lowercase()));
    }

    Ok(resp)
}

pub fn op_mango_fetch(
    state: &mut OpState,
    url_str: String,
    method_str: String,
    headers_json: String,
    body_str: Option<String>,
    origin_str: String,
    mode_str: String,
    creds_bool: bool,
) -> String {
    let _ = origin_str; // Never trust JS-supplied Origin; derive from Rust OpState.
    let trusted_origin = crate::ops::web::origin::get_page_origin(state);
    let body_str = body_str.unwrap_or_default();
    let blobs = state
        .try_borrow::<crate::worker::WorkerManager>()
        .map(|wm| wm.blob_urls());
    let client = if let Some(shared) = state.try_borrow::<HttpClient>() {
        shared.clone()
    } else {
        let cj = state
            .try_borrow::<CookieStore>()
            .cloned()
            .unwrap_or_else(|| Arc::new(Mutex::new(mango_net::CookieJar::new())));
        HttpClient::with_timeout_and_cookie_jar(std::time::Duration::from_secs(30), cj)
    };
    let result = execute_fetch_request(
        &client,
        blobs.as_ref(),
        &url_str,
        &method_str,
        &headers_json,
        &body_str,
        &trusted_origin,
        &mode_str,
        creds_bool,
    );
    format_fetch_response_json(result, &url_str)
}

pub fn op_mango_start_fetch(
    state: &mut OpState,
    id: u32,
    url_str: String,
    method_str: String,
    headers_json: String,
    body_str: String,
    origin_str: String,
    mode_str: String,
    creds_bool: bool,
) {
    let _ = origin_str; // Never trust JS-supplied Origin; derive from Rust OpState.
    let trusted_origin = crate::ops::web::origin::get_page_origin(state);
    let event_loop = match state.try_borrow::<SharedEventLoop>() {
        Some(el) => el.clone(),
        None => return,
    };
    let blobs = state
        .try_borrow::<crate::worker::WorkerManager>()
        .map(|wm| wm.blob_urls());
    let client = if let Some(shared) = state.try_borrow::<HttpClient>() {
        shared.clone()
    } else {
        let cj = state
            .try_borrow::<CookieStore>()
            .cloned()
            .unwrap_or_else(|| Arc::new(Mutex::new(mango_net::CookieJar::new())));
        HttpClient::with_cookie_jar(cj)
    };

    let tasks = event_loop.borrow().task_queue();

    let _ = fetch_pool_tx().send(Box::new(move || {
        let result = execute_fetch_request(
            &client,
            blobs.as_ref(),
            &url_str,
            &method_str,
            &headers_json,
            &body_str,
            &trusted_origin,
            &mode_str,
            creds_bool,
        );
        let json = format_fetch_response_json(result, &url_str);
        let js = format!(
            "if (typeof globalThis._mangoResolveFetch === 'function') globalThis._mangoResolveFetch({id}, {json});"
        );
        if let Ok(mut q) = tasks.lock() {
            q.push(js);
        }
        mango_core::wake_event_loop();
    }));
}
