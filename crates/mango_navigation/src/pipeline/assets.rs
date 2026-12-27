use mango_css::{Stylesheet, parse_stylesheet};
use mango_html::dom::{Document, NodeData, NodeId};
use mango_net::{ResourceLoader, Url};

use crate::types::{SUBRESOURCE_FETCH_TIMEOUT, ScriptToRun};

pub(super) fn is_xml_mime(content_type: &str) -> bool {
    let mime = content_type.split(';').next().unwrap_or("").trim();
    mime == "application/xml"
        || mime == "text/xml"
        || mime == "application/xhtml+xml"
        || mime == "image/svg+xml"
}

pub(super) fn normalize_xml_scripts(raw: &str) -> String {
    let mut text = raw.replace("<![CDATA[", "").replace("]]>", "");
    for prefix in &["html:", "h:", "svg:"] {
        text = text.replace(&format!("<{prefix}script"), "<script");
        text = text.replace(&format!("</{prefix}script"), "</script>");
    }
    // Expand self-closing <script ... /> -> <script ...></script>
    let mut out = String::with_capacity(text.len() + 128);
    let mut remainder = text.as_str();
    while let Some(start) = remainder.find("<script") {
        out.push_str(&remainder[..start]);
        let after_start = &remainder[start..];
        if let Some(tag_end) = after_start.find('>') {
            let tag = &after_start[..=tag_end];
            let tag_trimmed = tag.trim_end_matches('>');
            if tag_trimmed.ends_with('/') {
                let open_tag = format!("{}>", tag_trimmed.trim_end_matches('/').trim_end());
                out.push_str(&open_tag);
                out.push_str("</script>");
            } else {
                out.push_str(tag);
            }
            remainder = &after_start[tag_end + 1..];
        } else {
            out.push_str(after_start);
            remainder = "";
            break;
        }
    }
    out.push_str(remainder);
    out
}

fn is_js_script_type(type_attr: Option<&str>) -> bool {
    match type_attr {
        None => true,
        Some(t) => {
            let t = t.trim().to_ascii_lowercase();
            t.is_empty()
                || t == "text/javascript"
                || t == "application/javascript"
                || t == "text/ecmascript"
                || t == "application/ecmascript"
                || t == "javascript"
                || t == "module"
        }
    }
}

pub fn collect_scripts(doc: &Document, root_id: NodeId, scripts: &mut Vec<ScriptToRun>) {
    let mut stack = vec![root_id];
    while let Some(node_id) = stack.pop() {
        if let Some(node) = doc.get(node_id)
            && let NodeData::Element(ref elem) = node.data
            && elem.tag_name.eq_ignore_ascii_case("script")
            && elem.get_attribute("nomodule").is_none()
            && is_js_script_type(elem.get_attribute("type"))
        {
            let is_module = elem
                .get_attribute("type")
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("module"));
            let is_defer = elem.get_attribute("defer").is_some() || is_module;
            let is_async = elem.get_attribute("async").is_some();
            let nonce = elem.get_attribute("nonce").map(|s| s.to_string());
            if let Some(src) = elem.get_attribute("src") {
                let trimmed = src.trim();
                if !trimmed.is_empty() {
                    scripts.push(ScriptToRun::External {
                        node_id: Some(node_id),
                        src: trimmed.to_string(),
                        is_defer,
                        is_async,
                        is_module,
                        nonce,
                    });
                }
            } else {
                let code = doc.text_content(node_id);
                if !code.trim().is_empty() {
                    scripts.push(ScriptToRun::Inline {
                        node_id: Some(node_id),
                        code,
                        is_module,
                    });
                }
            }
        }
        let mut kids: Vec<NodeId> = doc.children(node_id).map(|c| c.id).collect();
        kids.reverse();
        stack.extend(kids);
    }
}

pub fn collect_stylesheet_links(
    doc: &Document,
    root_id: NodeId,
    base_url: &Url,
    links: &mut Vec<String>,
) {
    let mut stack = vec![root_id];
    while let Some(node_id) = stack.pop() {
        if let Some(node) = doc.get(node_id)
            && let NodeData::Element(elem) = &node.data
        {
            // When JavaScript is enabled, stylesheets inside <noscript>
            // must never be collected or loaded.
            if elem.tag_name.eq_ignore_ascii_case("noscript") {
                continue;
            }
            if elem.tag_name.eq_ignore_ascii_case("link") {
                let is_stylesheet = elem
                    .get_attribute("rel")
                    .map(|r| {
                        r.split_whitespace()
                            .any(|t| t.eq_ignore_ascii_case("stylesheet"))
                    })
                    .unwrap_or(false);
                if is_stylesheet && let Some(href) = elem.get_attribute("href") {
                    let trimmed = href.trim();
                    if !trimmed.is_empty() {
                        let resolved = base_url
                            .resolve(trimmed)
                            .map(|u| u.to_string())
                            .unwrap_or_else(|_| trimmed.to_string());
                        if !links.contains(&resolved) {
                            links.push(resolved);
                        }
                    }
                }
            }
        }
        let mut kids: Vec<NodeId> = doc.children(node_id).map(|c| c.id).collect();
        kids.reverse();
        stack.extend(kids);
    }
}

pub(super) fn collect_modulepreload_links(
    doc: &Document,
    root_id: NodeId,
    base_url: &Url,
    links: &mut Vec<(String, Option<String>)>,
) {
    let mut stack = vec![root_id];
    while let Some(node_id) = stack.pop() {
        if let Some(node) = doc.get(node_id)
            && let NodeData::Element(elem) = &node.data
            && elem.tag_name.eq_ignore_ascii_case("link")
        {
            let is_modulepreload = elem
                .get_attribute("rel")
                .map(|r| {
                    r.split_whitespace()
                        .any(|t| t.eq_ignore_ascii_case("modulepreload"))
                })
                .unwrap_or(false);
            if is_modulepreload && let Some(href) = elem.get_attribute("href") {
                let trimmed = href.trim();
                if !trimmed.is_empty() {
                    let resolved = base_url
                        .resolve(trimmed)
                        .map(|u| u.to_string())
                        .unwrap_or_else(|_| trimmed.to_string());
                    let nonce = elem.get_attribute("nonce").map(|s| s.to_string());
                    if !links.iter().any(|(u, _)| u == &resolved) {
                        links.push((resolved, nonce));
                    }
                }
            }
        }
        let mut kids: Vec<NodeId> = doc.children(node_id).map(|c| c.id).collect();
        kids.reverse();
        stack.extend(kids);
    }
}

fn resolve_font_faces_in_rules(rules: &mut [mango_css::parser::Rule], base_url: &Url) {
    for rule in rules {
        match rule {
            mango_css::parser::Rule::FontFace(ff) => {
                if let Ok(abs) = base_url.resolve(&ff.src_url) {
                    ff.src_url = abs.to_string();
                }
            }
            mango_css::parser::Rule::Style(sr) => {
                for decl in &mut sr.declarations {
                    resolve_val_urls(&mut decl.value, base_url);
                }
            }
            mango_css::parser::Rule::Media(mr) => {
                resolve_font_faces_in_rules(&mut mr.rules, base_url);
            }
            mango_css::parser::Rule::Layer(l) => {
                resolve_font_faces_in_rules(&mut l.rules, base_url);
            }
            _ => {}
        }
    }
}

fn resolve_val_urls(val: &mut mango_css::values::Value, base_url: &Url) {
    match val {
        mango_css::values::Value::Url(u) => {
            if let Ok(abs) = base_url.resolve(u) {
                *u = abs.to_string();
            }
        }
        mango_css::values::Value::List(items) => {
            for item in items {
                resolve_val_urls(item, base_url);
            }
        }
        _ => {}
    }
}

/// Bounded stylesheet fan-out: at most [`MAX_CONCURRENT_FETCHES`] fetches in
/// flight, per-fetch timeout, sequence-numbered results preserving document
/// order, and early epoch abandonment via `should_cancel`.
pub fn load_stylesheets_parallel_cancellable(
    loader: &ResourceLoader,
    base_url: &Url,
    links: &[String],
    visited: &mut std::collections::HashSet<String>,
    out: &mut Vec<Stylesheet>,
    should_cancel: &dyn Fn() -> bool,
) {
    if links.is_empty() || should_cancel() {
        return;
    }
    let mut to_fetch = Vec::new();
    for href in links {
        if let Ok(resolved) = base_url.resolve(href) {
            let key = resolved.to_string();
            if visited.insert(key) {
                to_fetch.push((href.clone(), resolved));
            }
        }
    }
    if to_fetch.is_empty() {
        return;
    }

    // Scoped fan-out in chunks of MAX_CONCURRENT_FETCHES so concurrency is
    // capped at 6 regardless of link count. Each chunk joins with a timeout;
    // sequence numbers (idx) restore document order.
    let mut results_map: std::collections::HashMap<usize, Result<String, mango_net::NetworkError>> =
        std::collections::HashMap::new();
    let (tx, rx) = std::sync::mpsc::channel();
    let total = to_fetch.len();
    for (idx, (href, _)) in to_fetch.iter().enumerate() {
        let tx = tx.clone();
        let loader = loader.clone();
        let base = base_url.clone();
        let href = href.clone();
        crate::types::spawn_fetch_task(move || {
            let res = loader.fetch_stylesheet(&base, &href);
            let _ = tx.send((idx, res));
        });
    }
    drop(tx);
    for _ in 0..total {
        if should_cancel() {
            break;
        }
        match rx.recv_timeout(SUBRESOURCE_FETCH_TIMEOUT + std::time::Duration::from_secs(2)) {
            Ok((idx, res)) => {
                results_map.insert(idx, res);
            }
            Err(_) => break,
        }
    }

    let mut link_sheets: Vec<(Url, Stylesheet)> = Vec::new();
    let mut import_seeds: Vec<(Url, String)> = Vec::new();
    for (idx, (_href, resolved)) in to_fetch.into_iter().enumerate() {
        if should_cancel() {
            break;
        }
        if let Some(res) = results_map.remove(&idx) {
            match res {
                Ok(css_text) => {
                    let mut sheet = parse_stylesheet(&css_text);
                    resolve_font_faces_in_rules(&mut sheet.rules, &resolved);
                    for rule in &sheet.rules {
                        if let mango_css::parser::Rule::Import(import) = rule {
                            import_seeds.push((resolved.clone(), import.url.clone()));
                        }
                    }
                    link_sheets.push((resolved, sheet));
                }
                Err(e) => {
                    log::warn!("Failed to fetch external stylesheet {}: {}", resolved, e);
                }
            }
        }
    }

    if !import_seeds.is_empty() && !should_cancel() {
        let mut fetched_imports = std::collections::HashMap::new();
        fetch_imports_into_map_cancellable(
            loader,
            import_seeds,
            &mut fetched_imports,
            should_cancel,
        );
        for (resolved, mut sheet) in link_sheets {
            sheet.resolve_imports_with_cache(
                None,
                Some(&resolved.as_str()),
                Some(&fetched_imports),
                None,
            );
            resolve_font_faces_in_rules(&mut sheet.rules, &resolved);
            out.push(sheet);
        }
    } else {
        for (_resolved, sheet) in link_sheets {
            out.push(sheet);
        }
    }
}

pub fn fetch_imports_into_map(
    loader: &ResourceLoader,
    pending_imports: Vec<(Url, String)>,
    out_map: &mut std::collections::HashMap<String, String>,
) {
    fetch_imports_into_map_cancellable(loader, pending_imports, out_map, &|| false);
}

pub(super) fn fetch_imports_into_map_cancellable(
    loader: &ResourceLoader,
    mut pending_imports: Vec<(Url, String)>,
    out_map: &mut std::collections::HashMap<String, String>,
    should_cancel: &dyn Fn() -> bool,
) {
    let mut visited = std::collections::HashSet::new();
    while !pending_imports.is_empty() && !should_cancel() {
        let current_batch = std::mem::take(&mut pending_imports);
        let mut to_fetch = Vec::new();
        for (base, href) in current_batch {
            if let Ok(resolved) = base.resolve(&href) {
                let key = resolved.to_string();
                if !out_map.contains_key(&key) && visited.insert(key) {
                    to_fetch.push((base, href, resolved));
                }
            }
        }
        if to_fetch.is_empty() {
            break;
        }
        let mut results: Vec<(usize, Url, Result<String, mango_net::NetworkError>)> = Vec::new();
        let (tx, rx) = std::sync::mpsc::channel();
        let total = to_fetch.len();
        for (idx, (base, href, resolved)) in to_fetch.into_iter().enumerate() {
            let tx = tx.clone();
            let loader = loader.clone();
            crate::types::spawn_fetch_task(move || {
                let res = loader.fetch_stylesheet(&base, &href);
                let _ = tx.send((idx, resolved, res));
            });
        }
        drop(tx);
        for _ in 0..total {
            if should_cancel() {
                break;
            }
            match rx.recv_timeout(SUBRESOURCE_FETCH_TIMEOUT + std::time::Duration::from_secs(2)) {
                Ok(item) => results.push(item),
                Err(_) => break,
            }
        }
        results.sort_by_key(|(idx, _, _)| *idx);
        for (_idx, resolved, res) in results {
            if should_cancel() {
                break;
            }
            if let Ok(css_text) = res {
                let mut sheet = parse_stylesheet(&css_text);
                resolve_font_faces_in_rules(&mut sheet.rules, &resolved);
                for rule in &sheet.rules {
                    if let mango_css::parser::Rule::Import(import) = rule {
                        pending_imports.push((resolved.clone(), import.url.clone()));
                    }
                }
                out_map.insert(resolved.to_string(), css_text);
            }
        }
    }
}

pub fn load_imported_stylesheets_parallel(
    loader: &ResourceLoader,
    pending_imports: Vec<(Url, String)>,
    visited: &mut std::collections::HashSet<String>,
    out: &mut Vec<Stylesheet>,
) {
    load_imported_stylesheets_parallel_cancellable(loader, pending_imports, visited, out, &|| {
        false
    });
}

pub(super) fn load_imported_stylesheets_parallel_cancellable(
    loader: &ResourceLoader,
    mut pending_imports: Vec<(Url, String)>,
    visited: &mut std::collections::HashSet<String>,
    out: &mut Vec<Stylesheet>,
    should_cancel: &dyn Fn() -> bool,
) {
    while !pending_imports.is_empty() && !should_cancel() {
        let current_batch = std::mem::take(&mut pending_imports);
        let mut to_fetch = Vec::new();

        for (base, href) in current_batch {
            if let Ok(resolved) = base.resolve(&href) {
                let key = resolved.to_string();
                if visited.insert(key) {
                    to_fetch.push((base, href, resolved));
                }
            }
        }

        if to_fetch.is_empty() {
            break;
        }

        // Fan-out to worker pool preserving order via sequence numbers.
        let mut results: Vec<(usize, Url, Result<String, mango_net::NetworkError>)> = Vec::new();
        let (tx, rx) = std::sync::mpsc::channel();
        let total = to_fetch.len();
        for (idx, (base, href, resolved)) in to_fetch.into_iter().enumerate() {
            let tx = tx.clone();
            let loader = loader.clone();
            crate::types::spawn_fetch_task(move || {
                let res = loader.fetch_stylesheet(&base, &href);
                let _ = tx.send((idx, resolved, res));
            });
        }
        drop(tx);
        for _ in 0..total {
            if should_cancel() {
                break;
            }
            match rx.recv_timeout(SUBRESOURCE_FETCH_TIMEOUT + std::time::Duration::from_secs(2)) {
                Ok(item) => results.push(item),
                Err(_) => break,
            }
        }

        results.sort_by_key(|(idx, _, _)| *idx);

        for (_idx, resolved, res) in results {
            if should_cancel() {
                break;
            }
            match res {
                Ok(css_text) => {
                    let mut sheet = parse_stylesheet(&css_text);
                    resolve_font_faces_in_rules(&mut sheet.rules, &resolved);
                    for rule in &sheet.rules {
                        if let mango_css::parser::Rule::Import(import) = rule {
                            pending_imports.push((resolved.clone(), import.url.clone()));
                        }
                    }
                    out.push(sheet);
                }
                Err(e) => {
                    log::warn!("Failed to fetch external stylesheet {}: {}", resolved, e);
                }
            }
        }
    }
}

fn skip_ws_and_comments(bytes: &[u8], mut j: usize) -> usize {
    let len = bytes.len();
    while j < len {
        if bytes[j].is_ascii_whitespace() {
            j += 1;
        } else if j + 1 < len && bytes[j] == b'/' && bytes[j + 1] == b'*' {
            j += 2;
            while j + 1 < len && !(bytes[j] == b'*' && bytes[j + 1] == b'/') {
                j += 1;
            }
            j = (j + 2).min(len);
        } else if j + 1 < len && bytes[j] == b'/' && bytes[j + 1] == b'/' {
            j += 2;
            while j < len && bytes[j] != b'\n' {
                j += 1;
            }
        } else {
            break;
        }
    }
    j
}

pub(crate) fn scan_es_module_imports(source: &str) -> Vec<String> {
    let mut imports = Vec::new();
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        if i + 4 <= len && &bytes[i..i + 4] == b"from" {
            let j = skip_ws_and_comments(bytes, i + 4);
            if j < len && (bytes[j] == b'\'' || bytes[j] == b'"' || bytes[j] == b'`') {
                let quote = bytes[j];
                let start = j + 1;
                let mut end = start;
                while end < len && bytes[end] != quote && bytes[end] != b'\n' {
                    end += 1;
                }
                if end < len
                    && bytes[end] == quote
                    && end > start
                    && let Ok(path) = std::str::from_utf8(&bytes[start..end])
                {
                    let path = path.trim();
                    if !path.is_empty()
                        && !path.contains("${")
                        && !imports.contains(&path.to_string())
                    {
                        imports.push(path.to_string());
                    }
                }
                i = end + 1;
                continue;
            }
        } else if i + 6 <= len && &bytes[i..i + 6] == b"import" {
            let mut j = skip_ws_and_comments(bytes, i + 6);
            if j < len && bytes[j] == b'(' {
                j = skip_ws_and_comments(bytes, j + 1);
            }
            if j < len && (bytes[j] == b'\'' || bytes[j] == b'"' || bytes[j] == b'`') {
                let quote = bytes[j];
                let start = j + 1;
                let mut end = start;
                while end < len && bytes[end] != quote && bytes[end] != b'\n' {
                    end += 1;
                }
                if end < len
                    && bytes[end] == quote
                    && end > start
                    && let Ok(path) = std::str::from_utf8(&bytes[start..end])
                {
                    let path = path.trim();
                    if !path.is_empty()
                        && !path.contains("${")
                        && !imports.contains(&path.to_string())
                    {
                        imports.push(path.to_string());
                    }
                }
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    imports
}
