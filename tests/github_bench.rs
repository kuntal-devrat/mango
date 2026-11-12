use mango_core::Size;
use std::time::Instant;

#[test]
#[ignore = "bench requiring local HTML in /tmp"]
fn test_github_bench() {
    let html = std::fs::read_to_string("/tmp/github_rust.html").expect("read html");
    println!("Read html: {} bytes", html.len());

    let t0 = Instant::now();
    let doc = mango_html::parse_html(&html);
    println!("Document::parse took {:?}", t0.elapsed());

    let t1 = Instant::now();
    let embedded_sheets = mango_layout::extract_style_elements(&doc);
    println!(
        "Extracted {} sheets in {:?}",
        embedded_sheets.len(),
        t1.elapsed()
    );

    let mut stylesheet_links = Vec::new();
    let base_url = mango_net::Url::parse("https://github.com/rust-lang/rust").unwrap();
    mango_browser::browser::navigation::pipeline::collect_stylesheet_links(
        &doc,
        doc.root(),
        &base_url,
        &mut stylesheet_links,
    );
    println!("Found {} external stylesheet links", stylesheet_links.len());

    let loader = mango_net::ResourceLoader::new();
    let mut visited = std::collections::HashSet::new();
    let mut external_sheets = Vec::new();
    let t_fetch = Instant::now();
    mango_browser::browser::navigation::pipeline::load_stylesheets_parallel_cancellable(
        &loader,
        &base_url,
        &stylesheet_links,
        &mut visited,
        &mut external_sheets,
        &|| false,
    );
    println!(
        "Fetched {} external sheets in {:?}",
        external_sheets.len(),
        t_fetch.elapsed()
    );

    let t2 = Instant::now();
    let mut all_sheets = external_sheets;
    all_sheets.extend(embedded_sheets);
    let style_index = mango_layout::PageStyleIndex::from_stylesheets(
        all_sheets,
        mango_css::current_media_environment(),
    );
    println!(
        "PageStyleIndex::from_stylesheets ({} sheets) took {:?}",
        style_index.stylesheet_count(),
        t2.elapsed()
    );

    let t3 = Instant::now();
    let viewport = Size::new(1280.0, 1200.0);
    let mut env = mango_css::current_media_environment();
    env.viewport_width = viewport.width;
    env.viewport_height = viewport.height;
    let styled_root =
        mango_layout::build_style_tree_with_cached_index(&doc, style_index.index(), &env)
            .expect("styled root");
    println!("build_style_tree took {:?}", t3.elapsed());

    let t4 = Instant::now();
    let (root_box, _dl) = mango_layout::layout_styled_document(&doc, styled_root, &env, 0.0, 0.0);
    println!("layout_styled_document took {:?}", t4.elapsed());

    fn dump_path(
        b: &mango_layout::LayoutBox,
        path: &mut Vec<(
            Option<mango_html::Atom>,
            Option<String>,
            mango_core::Point,
            (f32, f32),
        )>,
    ) {
        path.push((
            b.tag_name.clone(),
            b.get_attribute("class").map(|s| s.to_string()),
            b.dimensions.content.origin,
            (
                b.dimensions.content.size.width,
                b.dimensions.content.size.height,
            ),
        ));
        if let Some(cls) = b.get_attribute("class") {
            if cls == "menuWrapper__Vmk5KX" || cls == "menu__2EHTkB" {
                if let Some(s) = &b.style {
                    println!(
                        "DUMP STYLE {}: height={:?} min_h={:?} max_h={:?} flex_grow={} flex_shrink={} flex_dir={:?} align_items={:?} justify_content={:?}",
                        cls,
                        s.height,
                        s.min_height,
                        s.max_height,
                        s.flex_grow(),
                        s.flex_shrink(),
                        s.flex_direction(),
                        s.align_items(),
                        s.justify_content()
                    );
                }
            }
        }
        for c in &b.children {
            dump_path(c, path);
        }
        path.pop();
    }
    let mut path = Vec::new();
    dump_path(&root_box, &mut path);
}

#[test]
#[ignore = "bench requiring local HTML in /tmp"]
fn test_nvidia_js_execution() {
    let html = std::fs::read_to_string("/tmp/nvidia.html").unwrap();
    let doc = mango_html::parse_html(&html);
    let mut rt =
        mango_js::JsRuntime::new_with_url(doc, 1280.0, 800.0, "https://www.nvidia.com/en-us/");

    let jq_code = std::fs::read_to_string("/tmp/jquery.js").unwrap();
    rt.execute_script_with_name_and_timeout(
        "jquery.js",
        &jq_code,
        std::time::Duration::from_secs(10),
    )
    .unwrap();

    rt.execute_script("
        var a = document.getElementsByTagName('script');
        var s1 = a[1];
        console.log('s1 constructor:', s1.constructor.name);
        console.log('s1 proto:', Object.getPrototypeOf(s1).constructor.name);
        console.log('s1 proto proto:', Object.getPrototypeOf(Object.getPrototypeOf(s1)).constructor.name);
        console.log('s1 own src desc:', JSON.stringify(Object.getOwnPropertyDescriptor(s1, 'src')));
        console.log('s1 proto src desc:', JSON.stringify(Object.getOwnPropertyDescriptor(Object.getPrototypeOf(s1), 'src')));
        console.log('document.baseURI:', document.baseURI);
        console.log('location.href:', location.href);
        console.log('s1.src:', s1.src);
        console.log('new URL src:', new URL(s1.getAttribute('src'), document.baseURI).href);
    ").unwrap();
    let msgs = rt.drain_console_messages();
    for m in msgs {
        println!("  {}", m.text);
    }

    if let Ok(granite_code) = std::fs::read_to_string("/tmp/granite.js") {
        let t0 = std::time::Instant::now();
        let res = rt.execute_script_with_name_and_timeout(
            "granite.js",
            &granite_code,
            std::time::Duration::from_secs(10),
        );
        println!("granite.js took {:?}, res: {:?}", t0.elapsed(), res);
    }

    if let Ok(site_code) = std::fs::read_to_string("/tmp/site.js") {
        rt.execute_script("window.NVIDIAGDC = window.NVIDIAGDC || {};")
            .unwrap();
        let t0 = std::time::Instant::now();
        let res = rt.execute_script_with_name_and_timeout(
            "clientlib-site.min.js",
            &site_code,
            std::time::Duration::from_secs(15),
        );
        println!("site.js took {:?}, res: {:?}", t0.elapsed(), res);
        let msgs = rt.drain_console_messages();
        for m in msgs {
            println!("  {}", m.text);
        }
    }

    if let Ok(cs_code) = std::fs::read_to_string("/tmp/cs.js") {
        let t0 = std::time::Instant::now();
        let res = rt.execute_script_with_name_and_timeout(
            "countrySelector.js",
            &cs_code,
            std::time::Duration::from_secs(10),
        );
        println!("countrySelector.js took {:?}, res: {:?}", t0.elapsed(), res);
    }
}
