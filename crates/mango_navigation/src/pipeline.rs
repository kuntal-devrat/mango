//! Document preparation pipeline: background parsing, parallel stylesheet downloading, and script harvesting.

use mango_css::{Stylesheet, parse_stylesheet};
use mango_html::dom::{Document, NodeData, NodeId};
use mango_net::{FetchedDocument, ResourceLoader, Url};

use crate::resources::{collect_image_sources, load_web_fonts};
use crate::types::{PreparedDocument, SUBRESOURCE_FETCH_TIMEOUT, ScriptToRun};

fn pipeline_trace_enabled() -> bool {
    static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACE
        .get_or_init(|| std::env::var_os("MANGO_PIPELINE_TRACE").is_some_and(|value| value == "1"))
}

/// Prepares a fetched document on a background worker thread: parsing HTML, prefetching
/// external stylesheets, web fonts, and scripts, so the main UI thread never blocks on I/O.
pub fn prepare_document_pipeline(
    loader: &ResourceLoader,
    doc_result: FetchedDocument,
) -> PreparedDocument {
    prepare_document_pipeline_cancellable(loader, doc_result, &|| false)
}

/// Prepares an incremental DOM document snapshot for progressive rendering (FCP).
pub fn prepare_document_pipeline_from_doc(
    loader: &ResourceLoader,
    doc: mango_html::Document,
    final_url: Url,
    should_cancel: &dyn Fn() -> bool,
) -> PreparedDocument {
    prepare_document_pipeline_internal(
        loader,
        doc,
        final_url,
        String::new(),
        200,
        "text/html".to_string(),
        mango_net::encoding::Encoding::Utf8,
        Vec::new(),
        should_cancel,
        true,
    )
}

/// Cancellable variant of [`prepare_document_pipeline`].
///
/// `should_cancel` is polled before every fetch batch and after every batch;
/// when it returns true the pipeline abandons remaining subresource fetches
/// and returns a partial document immediately, so superseded navigations free
/// their worker without wasting network/time on a dead page.
pub fn prepare_document_pipeline_cancellable(
    loader: &ResourceLoader,
    doc_result: FetchedDocument,
    should_cancel: &dyn Fn() -> bool,
) -> PreparedDocument {
    let trace = pipeline_trace_enabled();
    let pipeline_started = std::time::Instant::now();
    let input_html_bytes = doc_result.html.len();

    // Mango parses every navigation with the HTML parser, but XML/XHTML/SVG
    // documents commonly wrap inline scripts in CDATA sections. The HTML script
    // data state would feed `<![CDATA[` to JavaScript verbatim (a syntax error),
    // so unwrap those sections before parsing. The markup itself is otherwise
    // left untouched.
    let is_xml = is_xml_mime(&doc_result.content_type)
        || doc_result.url.path.ends_with(".xml")
        || doc_result.url.path.ends_with(".xhtml")
        || doc_result.url.path.ends_with(".xht")
        || doc_result.url.path.ends_with(".svg")
        || doc_result.html.trim_start().starts_with("<?xml")
        || doc_result.html.trim_start().starts_with("<svg");

    let FetchedDocument {
        url: final_url,
        html: raw_html,
        status,
        content_type,
        encoding,
    } = doc_result;

    let html = if is_xml {
        normalize_xml_scripts(&raw_html)
    } else {
        raw_html
    };

    // Speculative Preload Scanner & Incremental Parser
    let mut inc_parser = mango_html::IncrementalParser::new();
    let parse_started = std::time::Instant::now();
    let early_hints = inc_parser.feed_str(&html);
    let scan_elapsed = parse_started.elapsed();

    let parse_started = std::time::Instant::now();
    let mut doc = inc_parser.finish();
    let parse_elapsed = parse_started.elapsed();
    doc.character_set = encoding.name().to_string();
    doc.content_type = content_type.clone();
    if trace {
        eprintln!(
            "[NAV PIPELINE TRACE] stage=html_input bytes={} hint_scan={:?} parse={:?} nodes={} hints={} progressive=false",
            input_html_bytes,
            scan_elapsed,
            parse_elapsed,
            doc.live_node_count(),
            early_hints.len()
        );
    }

    let prepared = prepare_document_pipeline_internal(
        loader,
        doc,
        final_url,
        html,
        status,
        content_type,
        encoding,
        early_hints,
        should_cancel,
        false,
    );
    if trace {
        eprintln!(
            "[NAV PIPELINE TRACE] stage=complete progressive=false total={:?} bytes={} nodes={}",
            pipeline_started.elapsed(),
            input_html_bytes,
            prepared.doc.live_node_count()
        );
    }
    prepared
}

#[allow(clippy::too_many_arguments)]
fn prepare_document_pipeline_internal(
    loader: &ResourceLoader,
    doc: mango_html::Document,
    final_url: Url,
    html: String,
    status: u16,
    content_type: String,
    encoding: mango_net::encoding::Encoding,
    early_hints: Vec<mango_html::PreloadHint>,
    should_cancel: &dyn Fn() -> bool,
    is_progressive: bool,
) -> PreparedDocument {
    let trace = pipeline_trace_enabled();
    let pipeline_started = std::time::Instant::now();
    let stage_started = std::time::Instant::now();
    let preload_scan = loader.scan_and_preload(&html, &final_url, None);
    if trace {
        eprintln!(
            "[NAV PIPELINE TRACE] stage=preload_scan elapsed={:?} bytes={} hints={}",
            stage_started.elapsed(),
            html.len(),
            preload_scan.preloads.len()
        );
    }

    let stage_started = std::time::Instant::now();
    let mut stylesheet_links = Vec::new();
    collect_stylesheet_links(&doc, doc.root(), &final_url, &mut stylesheet_links);
    for hint in early_hints {
        if hint.kind == mango_html::PreloadHintKind::Style && !stylesheet_links.contains(&hint.url)
        {
            stylesheet_links.push(hint.url);
        }
    }
    for item in &preload_scan.preloads {
        if item.kind == mango_net::PreloadKind::Style && !stylesheet_links.contains(&item.url) {
            stylesheet_links.push(item.url.clone());
        }
    }
    let mut visited_css = std::collections::HashSet::new();
    let mut cached_stylesheets = Vec::new();
    // Progressive navigation owns only the already-parsed document snapshot.
    // Do not parse the complete external stylesheet graph twice: the final
    // preparation below will fetch and parse every stylesheet exactly once.
    // This is deferral, not stylesheet filtering; the final document still
    // receives the complete author stylesheet set.
    if !is_progressive && !should_cancel() {
        load_stylesheets_parallel_cancellable(
            loader,
            &final_url,
            &stylesheet_links,
            &mut visited_css,
            &mut cached_stylesheets,
            should_cancel,
        );
    }
    if trace {
        eprintln!(
            "[NAV PIPELINE TRACE] stage=stylesheets elapsed={:?} links={} loaded={}",
            stage_started.elapsed(),
            stylesheet_links.len(),
            cached_stylesheets.len()
        );
    }

    let stage_started = std::time::Instant::now();
    let inline_sheets = mango_layout::extract_style_elements(&doc);
    let mut import_links = Vec::new();
    for sheet in &inline_sheets {
        for rule in &sheet.rules {
            if let mango_css::parser::Rule::Import(import) = rule {
                import_links.push(import.url.clone());
            }
        }
    }
    if !is_progressive && !import_links.is_empty() && !should_cancel() {
        load_stylesheets_parallel_cancellable(
            loader,
            &final_url,
            &import_links,
            &mut visited_css,
            &mut cached_stylesheets,
            should_cancel,
        );
    }
    if trace {
        eprintln!(
            "[NAV PIPELINE TRACE] stage=inline_styles_imports elapsed={:?} inline={} imports={}",
            stage_started.elapsed(),
            inline_sheets.len(),
            import_links.len()
        );
    }

    if !is_progressive && !should_cancel() {
        let mut all_sheets = Vec::with_capacity(cached_stylesheets.len() + inline_sheets.len());
        all_sheets.extend_from_slice(&cached_stylesheets);
        all_sheets.extend_from_slice(&inline_sheets);
        load_web_fonts(loader, Some(&final_url), &all_sheets);
    }

    let mut raw_scripts = Vec::new();
    let stage_started = std::time::Instant::now();
    collect_scripts(&doc, doc.root(), &mut raw_scripts);
    if trace {
        eprintln!(
            "[NAV PIPELINE TRACE] stage=script_discovery elapsed={:?} scripts={}",
            stage_started.elapsed(),
            raw_scripts.len()
        );
    }

    // Identify active document-level CSP nonce from discovered scripts or preload hints
    let doc_nonce: Option<String> = raw_scripts.iter().find_map(|s| match s {
        ScriptToRun::External { nonce: Some(n), .. } if !n.is_empty() => Some(n.clone()),
        _ => None,
    });

    const SCRIPT_FETCH_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(5000);
    let mut to_fetch: Vec<(usize, String, Option<String>)> = Vec::new();
    if !is_progressive {
        for (idx, s) in raw_scripts.iter().enumerate() {
            if let ScriptToRun::External { src, nonce, .. } = s {
                // Discovery is complete and independent of execution policy.
                // The bounded fetch pool limits concurrency; this queue must
                // not silently drop scripts from large applications.
                let effective_nonce = nonce.clone().or_else(|| doc_nonce.clone());
                to_fetch.push((idx, src.clone(), effective_nonce));
            }
        }
    }

    // High-throughput parallel script prefetch across the worker pool:
    // Dispatches all discovered external scripts concurrently to avoid lock-step chunk stalls.
    let mut fetched_scripts: std::collections::HashMap<
        usize,
        Result<String, mango_net::NetworkError>,
    > = std::collections::HashMap::new();
    if !to_fetch.is_empty() && !should_cancel() {
        let stage_started = std::time::Instant::now();
        let (tx, rx) = std::sync::mpsc::channel();
        let total = to_fetch.len();
        for (idx, src, nonce) in &to_fetch {
            let tx = tx.clone();
            let loader = loader.clone();
            let base = final_url.clone();
            let src = src.clone();
            let nonce = nonce.clone();
            let idx = *idx;
            crate::types::spawn_fetch_task(move || {
                let res = loader.fetch_script_with_nonce(&base, &src, nonce.as_deref());
                if let Err(ref err) = res {
                    log::warn!("Background fetch_script error for {src}: {err}");
                }
                let _ = tx.send((idx, res));
            });
        }
        drop(tx);
        let deadline = std::time::Instant::now() + SCRIPT_FETCH_TIMEOUT;
        while fetched_scripts.len() < total {
            if should_cancel() {
                break;
            }
            let now = std::time::Instant::now();
            if now >= deadline {
                break;
            }
            let remaining = deadline - now;
            match rx.recv_timeout(remaining.min(std::time::Duration::from_millis(500))) {
                Ok((idx, res)) => {
                    log::info!("Fetched script {idx} (ok: {})", res.is_ok());
                    fetched_scripts.insert(idx, res);
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    continue;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    break;
                }
            }
        }
        if trace {
            eprintln!(
                "[NAV PIPELINE TRACE] stage=script_fetch elapsed={:?} requested={} received={}",
                stage_started.elapsed(),
                total,
                fetched_scripts.len()
            );
        }
    }

    // Discover and prefetch <link rel="modulepreload"> dependencies in background
    let mut modulepreload_links = Vec::new();
    collect_modulepreload_links(&doc, doc.root(), &final_url, &mut modulepreload_links);
    for item in &preload_scan.preloads {
        if item.kind == mango_net::PreloadKind::Script
            && !modulepreload_links.iter().any(|(u, _)| u == &item.url)
        {
            modulepreload_links.push((item.url.clone(), doc_nonce.clone()));
        }
    }
    if !is_progressive && !should_cancel() {
        for (url, nonce) in modulepreload_links {
            if loader.cache().get(&url).is_none() {
                let loader = loader.clone();
                let base = final_url.clone();
                let effective_nonce = nonce.or_else(|| doc_nonce.clone());
                crate::types::spawn_fetch_task(move || {
                    let _ = loader.fetch_script_with_nonce(&base, &url, effective_nonce.as_deref());
                });
            }
        }
    }

/// Collects `<script type="importmap">` text contents from the document tree.
pub fn collect_import_maps(doc: &Document, node_id: NodeId, out: &mut Vec<String>) {
    if let Some(node) = doc.get(node_id) {
        if let NodeData::Element(elem) = &node.data
            && elem.tag_name.eq_ignore_ascii_case("script")
            && elem
                .get_attribute("type")
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("importmap"))
        {
            let content = doc.text_content(node_id);
            if !content.trim().is_empty() {
                out.push(content);
            }
        }
        for child in doc.children(node_id) {
            collect_import_maps(doc, child.id, out);
        }
    }
}

    // Prefetch transitive ES module imports concurrently across the worker pool
    if !should_cancel() {
        let mut visited_urls = std::collections::HashSet::new();
        let mut current_batch: Vec<(Url, String, Option<String>)> = Vec::new();

        let mut import_maps = Vec::new();
        collect_import_maps(&doc, doc.root(), &mut import_maps);
        for map_json in &import_maps {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(map_json)
                && let Some(imports) = val.get("imports").and_then(|v| v.as_object())
            {
                for (_k, target) in imports {
                    if let Some(target_url_str) = target.as_str()
                        && let Ok(resolved) = final_url.resolve(target_url_str)
                        && visited_urls.insert(resolved.as_str().to_string())
                            && loader.cache().get(&resolved.as_str()).is_none()
                        {
                            current_batch.push((final_url.clone(), target_url_str.to_string(), doc_nonce.clone()));
                        }
                }
            }
        }

        for (idx, res) in fetched_scripts.iter() {
            if let Ok(code) = res
                && let Some(s) = raw_scripts.get(*idx)
            {
                let is_es = s.is_module() || code.contains("import") || code.contains("export");
                if is_es {
                    let imports = scan_es_module_imports(code);
                    let module_base = s
                        .src()
                        .and_then(|src| final_url.resolve(src).ok())
                        .unwrap_or_else(|| final_url.clone());
                    let script_nonce = s.nonce().map(|n| n.to_string()).or_else(|| doc_nonce.clone());
                    for import_path in imports {
                        if let Ok(resolved) = module_base.resolve(&import_path)
                            && visited_urls.insert(resolved.as_str().to_string())
                                && loader.cache().get(&resolved.as_str()).is_none()
                            {
                                current_batch.push((module_base.clone(), import_path, script_nonce.clone()));
                            }
                    }
                }
            }
        }
        for s in &raw_scripts {
            if let ScriptToRun::Inline {
                code, is_module, ..
            } = s
                && (*is_module || code.contains("import") || code.contains("export")) {
                    for import_path in scan_es_module_imports(code) {
                        if let Ok(resolved) = final_url.resolve(&import_path)
                            && visited_urls.insert(resolved.as_str().to_string())
                                && loader.cache().get(&resolved.as_str()).is_none()
                            {
                                current_batch.push((final_url.clone(), import_path, doc_nonce.clone()));
                            }
                    }
                }
        }

        for _depth in 0..4 {
            if current_batch.is_empty() || should_cancel() {
                break;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let total = current_batch.len();
            for (module_base, import_path, nonce) in current_batch.drain(..) {
                let tx = tx.clone();
                let loader = loader.clone();
                crate::types::spawn_fetch_task(move || {
                    let res = loader.fetch_script_with_nonce(&module_base, &import_path, nonce.as_deref());
                    let _ = tx.send((module_base, import_path, nonce, res));
                });
            }
            drop(tx);

            let deadline = std::time::Instant::now() + SCRIPT_FETCH_TIMEOUT;
            let mut received = 0;
            while received < total {
                if should_cancel() {
                    break;
                }
                let now = std::time::Instant::now();
                if now >= deadline {
                    break;
                }
                let remaining = deadline - now;
                match rx.recv_timeout(remaining.min(std::time::Duration::from_millis(500))) {
                    Ok((base, path, eff_nonce, Ok(script_code))) => {
                        received += 1;
                        if let Ok(base_resolved) = base.resolve(&path) {
                            for sub_import in scan_es_module_imports(&script_code) {
                                if let Ok(sub_resolved) = base_resolved.resolve(&sub_import)
                                    && visited_urls.insert(sub_resolved.as_str().to_string())
                                        && loader.cache().get(&sub_resolved.as_str()).is_none()
                                    {
                                        current_batch.push((base_resolved.clone(), sub_import, eff_nonce.clone()));
                                    }
                            }
                        }
                    }
                    Ok((_, _, _, Err(_))) => {
                        received += 1;
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        continue;
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        break;
                    }
                }
            }
        }
    }

    let mut preloaded_scripts = Vec::with_capacity(raw_scripts.len());
    for (idx, s) in raw_scripts.into_iter().enumerate() {
        match s {
            ScriptToRun::Inline {
                node_id,
                code,
                is_module,
            } => {
                preloaded_scripts.push(ScriptToRun::Inline {
                    node_id,
                    code,
                    is_module,
                });
            }
            ScriptToRun::External {
                node_id,
                src,
                is_defer,
                is_async,
                is_module,
                nonce,
            } => {
                if let Some(Ok(code)) = fetched_scripts.remove(&idx) {
                    preloaded_scripts.push(ScriptToRun::Preloaded {
                        node_id,
                        src,
                        code,
                        is_defer,
                        is_async,
                        is_module,
                        nonce,
                    });
                } else {
                    preloaded_scripts.push(ScriptToRun::External {
                        node_id,
                        src,
                        is_defer,
                        is_async,
                        is_module,
                        nonce,
                    });
                }
            }
            ScriptToRun::Preloaded {
                node_id,
                src,
                code,
                is_defer,
                is_async,
                is_module,
                nonce,
            } => {
                preloaded_scripts.push(ScriptToRun::Preloaded {
                    node_id,
                    src,
                    code,
                    is_defer,
                    is_async,
                    is_module,
                    nonce,
                });
            }
        }
    }

    let mut doc_images = Vec::new();
    let stage_started = std::time::Instant::now();
    collect_image_sources(&doc, doc.root(), &mut doc_images);
    for item in &preload_scan.preloads {
        if item.kind == mango_net::PreloadKind::Image && !doc_images.contains(&item.url) {
            doc_images.push(item.url.clone());
        }
    }

    // CSS background URLs are resolved lazily after layout/visibility is known.
    // Harvesting every URL in every stylesheet eagerly decodes off-screen
    // theme textures and can dominate memory on modern sites.
    let mut image_sources = doc_images;

    let mut seen = std::collections::HashSet::new();
    let mut keep = Vec::with_capacity(image_sources.len());
    for src in &image_sources {
        keep.push(seen.insert(src.as_str()));
    }
    if trace {
        eprintln!(
            "[NAV PIPELINE TRACE] stage=image_discovery elapsed={:?} images={} total={:?} progressive={}",
            stage_started.elapsed(),
            keep.len(),
            pipeline_started.elapsed(),
            is_progressive
        );
    }
    drop(seen);
    let mut iter = keep.into_iter();
    image_sources.retain(|_| iter.next().unwrap_or(false));

    PreparedDocument {
        url: final_url,
        doc,
        html,
        status,
        content_type,
        encoding,
        cached_stylesheets,
        preloaded_scripts,
        image_sources,
    }
}

fn is_xml_mime(content_type: &str) -> bool {
    let mime = content_type.split(';').next().unwrap_or("").trim();
    mime == "application/xml"
        || mime == "text/xml"
        || mime == "application/xhtml+xml"
        || mime == "image/svg+xml"
}

fn normalize_xml_scripts(raw: &str) -> String {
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

fn collect_modulepreload_links(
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
                for sr in &mut mr.rules {
                    for decl in &mut sr.declarations {
                        resolve_val_urls(&mut decl.value, base_url);
                    }
                }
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

    let mut import_rules = Vec::new();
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
                            import_rules.push((resolved.clone(), import.url.clone()));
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

    if !should_cancel() {
        load_imported_stylesheets_parallel_cancellable(
            loader,
            import_rules,
            visited,
            out,
            should_cancel,
        );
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

fn load_imported_stylesheets_parallel_cancellable(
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
                if end < len && bytes[end] == quote && end > start
                    && let Ok(path) = std::str::from_utf8(&bytes[start..end]) {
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
                if end < len && bytes[end] == quote && end > start
                    && let Ok(path) = std::str::from_utf8(&bytes[start..end]) {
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
