//! Document preparation pipeline: background parsing, parallel stylesheet downloading, and script harvesting.

use mango_html::dom::{Document, NodeData, NodeId};
use mango_net::{FetchedDocument, ResourceLoader, Url};

use crate::resources::{collect_image_sources, load_web_fonts};
use crate::types::{PreparedDocument, ScriptToRun};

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
    // Avoid a redundant full-HTML preload scan when `IncrementalParser` already produced hints.
    let preload_scan = if early_hints.is_empty() {
        loader.scan_and_preload(&html, &final_url, None)
    } else {
        mango_net::PreloadScanResult::default()
    };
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

    let mut doc = doc;
    if doc.document_url.is_none() {
        doc.document_url = Some(final_url.as_str().to_string());
    }
    let stage_started = std::time::Instant::now();
    let inline_sheets_initial = mango_layout::extract_style_elements(&doc);
    let mut import_seeds = Vec::new();
    for sheet in &inline_sheets_initial {
        for rule in &sheet.rules {
            if let mango_css::parser::Rule::Import(import) = rule {
                import_seeds.push((final_url.clone(), import.url.clone()));
            }
        }
    }
    let inline_sheets = if !is_progressive && !import_seeds.is_empty() && !should_cancel() {
        let mut fetched_map = std::collections::HashMap::new();
        fetch_imports_into_map(loader, import_seeds, &mut fetched_map);
        if !fetched_map.is_empty() {
            doc.imported_stylesheet_texts.extend(fetched_map);
            mango_layout::extract_style_elements(&doc)
        } else {
            inline_sheets_initial
        }
    } else {
        inline_sheets_initial
    };
    if trace {
        eprintln!(
            "[NAV PIPELINE TRACE] stage=inline_styles_imports elapsed={:?} inline={} imports={}",
            stage_started.elapsed(),
            inline_sheets.len(),
            doc.imported_stylesheet_texts.len()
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

    const SCRIPT_FETCH_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(5000);
    let mut to_fetch: Vec<(usize, String, Option<String>)> = Vec::new();
    if !is_progressive {
        for (idx, s) in raw_scripts.iter().enumerate() {
            if let ScriptToRun::External { src, nonce, .. } = s {
                // Only pass the element's own CSP nonce; never propagate one script's nonce to others.
                to_fetch.push((idx, src.clone(), nonce.clone()));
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
            modulepreload_links.push((item.url.clone(), None));
        }
    }
    if !is_progressive && !should_cancel() {
        for (url, nonce) in modulepreload_links {
            if loader.cache().get(&url).is_none() {
                let loader = loader.clone();
                let base = final_url.clone();
                let effective_nonce = nonce;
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
                        current_batch.push((
                            final_url.clone(),
                            target_url_str.to_string(),
                            None,
                        ));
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
                    let script_nonce = s
                        .nonce()
                        .map(|n| n.to_string());
                    for import_path in imports {
                        if let Ok(resolved) = module_base.resolve(&import_path)
                            && visited_urls.insert(resolved.as_str().to_string())
                            && loader.cache().get(&resolved.as_str()).is_none()
                        {
                            current_batch.push((
                                module_base.clone(),
                                import_path,
                                script_nonce.clone(),
                            ));
                        }
                    }
                }
            }
        }
        for s in &raw_scripts {
            if let ScriptToRun::Inline {
                code, is_module, ..
            } = s
                && (*is_module || code.contains("import") || code.contains("export"))
            {
                for import_path in scan_es_module_imports(code) {
                    if let Ok(resolved) = final_url.resolve(&import_path)
                        && visited_urls.insert(resolved.as_str().to_string())
                        && loader.cache().get(&resolved.as_str()).is_none()
                    {
                        current_batch.push((final_url.clone(), import_path, None));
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
                    let res = loader.fetch_script_with_nonce(
                        &module_base,
                        &import_path,
                        nonce.as_deref(),
                    );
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
                                    current_batch.push((
                                        base_resolved.clone(),
                                        sub_import,
                                        eff_nonce.clone(),
                                    ));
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

mod assets;
#[allow(unused_imports)]
pub(crate) use assets::scan_es_module_imports;
use assets::{collect_modulepreload_links, is_xml_mime, normalize_xml_scripts};
pub use assets::{
    collect_scripts, collect_stylesheet_links, fetch_imports_into_map,
    load_imported_stylesheets_parallel, load_stylesheets_parallel_cancellable,
};
