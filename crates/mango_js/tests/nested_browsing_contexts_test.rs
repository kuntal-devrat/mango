use mango_js::runtime::JsRuntime;

fn create_test_runtime(html: &str, url: &str) -> JsRuntime {
    let doc = mango_html::parse_html(html);
    JsRuntime::new_with_url(doc, 800.0, 600.0, url)
}

#[test]
fn test_window_frames_hierarchy_and_indexing() {
    let html = r#"
        <!DOCTYPE html>
        <html>
        <head><title>Frames Test</title></head>
        <body>
            <iframe id="frame1" name="sub1" srcdoc="<h1>Frame 1</h1>"></iframe>
            <iframe id="frame2" name="sub2" srcdoc="<p>Frame 2</p>"></iframe>
        </body>
        </html>
    "#;
    let mut rt = create_test_runtime(html, "https://example.com/main");

    let script = r#"
        (function() {
            var f1 = document.getElementById('frame1');
            var f2 = document.getElementById('frame2');

            // 1. window.length
            if (window.length !== 2) throw new Error("window.length expected 2, got: " + window.length);

            // 2. window.frames === window
            if (window.frames !== window && window.frames.length !== 2) {
                throw new Error("window.frames mismatch");
            }

            // 3. Indexed lookup
            if (window[0] !== f1.contentWindow) throw new Error("window[0] !== f1.contentWindow");
            if (window[1] !== f2.contentWindow) throw new Error("window[1] !== f2.contentWindow");
            if (window.frames[0] !== f1.contentWindow) throw new Error("window.frames[0] mismatch");
            if (window.frames[1] !== f2.contentWindow) throw new Error("window.frames[1] mismatch");

            // 4. Hierarchy references
            if (window.frameElement !== null) throw new Error("top window.frameElement must be null");
            if (f1.contentWindow.frameElement !== f1) throw new Error("f1.contentWindow.frameElement !== f1");
            if (f1.contentWindow.top !== window) throw new Error("f1 top must be top window");
            if (f1.contentWindow.parent !== window) throw new Error("f1 parent must be top window");
            if (f1.contentWindow.self !== f1.contentWindow) throw new Error("f1 self must be itself");
            if (f1.contentWindow.window !== f1.contentWindow) throw new Error("f1 window must be itself");

            // 5. Subframe content document parsed from srcdoc
            var doc1 = f1.contentDocument;
            if (!doc1) throw new Error("f1.contentDocument is null");
            var h1 = doc1.querySelector('h1');
            if (!h1 || h1.textContent !== 'Frame 1') {
                throw new Error("h1 in f1 not parsed correctly: " + (h1 ? h1.textContent : 'null'));
            }

            return "ok";
        })()
    "#;

    let res = rt.eval(script).expect("eval script");
    assert_eq!(res, "ok");
}

#[test]
fn test_wpt_cross_origin_messaging_post_message() {
    let html = r#"
        <!DOCTYPE html>
        <html>
        <head><title>Messaging Test</title></head>
        <body>
            <iframe id="frame1" srcdoc="
                <script>
                    window.receivedMessage = null;
                    window.addEventListener('message', function(ev) {
                        window.receivedMessage = ev.data;
                        if (ev.source && ev.source.postMessage) {
                            ev.source.postMessage({ reply: 'pong from subframe', echoed: ev.data }, '*');
                        }
                    });
                </script>
            "></iframe>
        </body>
        </html>
    "#;
    let mut rt = create_test_runtime(html, "https://example.com/main");

    rt.eval(
        r#"
        var frame = document.getElementById('frame1');
        var cw = frame.contentWindow;

        window.parentReplies = [];
        window.addEventListener('message', function(ev) {
            window.parentReplies.push(ev.data);
        });

        // 1. Invalid targetOrigin syntax should throw SyntaxError DOMException
        var threwSyntaxError = false;
        try {
            cw.postMessage("ping", "not-a-valid-url-or-origin");
        } catch (e) {
            threwSyntaxError = (e.name === 'SyntaxError');
        }
        if (!threwSyntaxError) throw new Error("Expected SyntaxError on malformed targetOrigin");

        // 2. Mismatching target origin should be silently discarded
        window.mismatchReceived = false;
        cw.addEventListener('message', function(ev) {
            if (ev.data === 'should-be-dropped') {
                window.mismatchReceived = true;
            }
        });
        cw.postMessage("should-be-dropped", "https://unrelated-domain-999.org");

        // 3. Post valid message to child frame using targetOrigin '*'
        cw.postMessage({ greeting: "hello from parent" }, "*");

        // 4. Post using options bag
        cw.postMessage({ mode: "options_bag" }, { targetOrigin: "*" });
    "#,
    )
    .expect("postMessage suite execution");

    // Process microtasks and timers
    rt.tick();

    let check_script = r#"
        (function() {
            var frame = document.getElementById('frame1');
            var cw = frame.contentWindow;

            // Verify dropped message was not received
            if (window.mismatchReceived) {
                throw new Error("Mismatching targetOrigin message was NOT dropped!");
            }

            // Verify child frame received message
            if (!cw.receivedMessage) {
                throw new Error("Child frame did not receive message!");
            }

            // Verify parent received bidirectional reply from child
            if (window.parentReplies.length === 0) {
                throw new Error("Parent did not receive pong reply from subframe! replies: " + JSON.stringify(window.parentReplies));
            }

            var firstReply = window.parentReplies[0];
            if (!firstReply || firstReply.reply !== 'pong from subframe') {
                throw new Error("Unexpected reply content: " + JSON.stringify(firstReply));
            }

            return "verified";
        })()
    "#;

    let res = rt.eval(check_script).expect("eval verify");
    assert_eq!(res, "verified");
}

#[test]
fn test_subframe_dynamic_navigation_and_onload() {
    let html = r#"
        <!DOCTYPE html>
        <html>
        <head><title>Navigation Test</title></head>
        <body>
            <iframe id="test_frame"></iframe>
        </body>
        </html>
    "#;
    let mut rt = create_test_runtime(html, "https://example.com/app");

    let script = r#"
        (function() {
            var frame = document.getElementById('test_frame');
            window.loadEventsCount = 0;
            frame.onload = function(e) {
                window.loadEventsCount++;
                window.lastLoadedSrc = frame.srcdoc || frame.src;
            };

            // Dynamically navigate frame by setting srcdoc
            frame.srcdoc = "<h2>Dynamically Loaded Content</h2>";

            return "navigated";
        })()
    "#;

    let res = rt.eval(script).expect("eval nav");
    assert_eq!(res, "navigated");

    rt.tick();

    let verify_script = r#"
        (function() {
            var frame = document.getElementById('test_frame');
            if (window.loadEventsCount === 0) {
                throw new Error("iframe.onload was not triggered after setting srcdoc!");
            }

            var doc = frame.contentDocument;
            if (!doc) throw new Error("contentDocument is null after navigation");
            var h2 = doc.querySelector('h2');
            if (!h2 || h2.textContent !== 'Dynamically Loaded Content') {
                throw new Error("Inner element not found after dynamic navigation");
            }

            // Location inside child frame reflects subframe URL
            var cw = frame.contentWindow;
            if (cw.location.href !== 'about:srcdoc') {
                throw new Error("cw.location.href expected about:srcdoc, got: " + cw.location.href);
            }

            return "ok";
        })()
    "#;

    let res = rt.eval(verify_script).expect("eval verify");
    assert_eq!(res, "ok");
}

#[test]
fn test_reference_doc_surround_contents_pattern() {
    let html = r#"
        <!DOCTYPE html>
        <html>
        <head><title>Surround Test</title></head>
        <body>
        </body>
        </html>
    "#;
    let mut rt = create_test_runtime(
        html,
        "http://web-platform.test:8000/dom/ranges/Range-surroundContents.html",
    );

    let script = r#"
        (function() {
            window.log = [];
            var actualIframe = document.createElement("iframe");
            actualIframe.style.display = "none";
            actualIframe.id = "actual";
            document.body.appendChild(actualIframe);

            var expectedIframe = document.createElement("iframe");
            expectedIframe.style.display = "none";
            expectedIframe.id = "expected";
            document.body.appendChild(expectedIframe);

            var referenceDoc = document.implementation.createHTMLDocument("");
            referenceDoc.removeChild(referenceDoc.documentElement);

            actualIframe.onload = function() {
                window.log.push("actual.onload");
                try {
                    var actDoc = actualIframe.contentDocument;
                    window.log.push("actDoc: " + (actDoc ? "exists" : "null"));
                    var actEl = actDoc ? actDoc.documentElement : null;
                    window.log.push("actDoc.documentElement: " + (actEl ? actEl.tagName : "null"));
                    var cloned = actEl ? actEl.cloneNode(true) : null;
                    window.log.push("cloned: " + (cloned ? cloned.tagName : "null"));
                    referenceDoc.appendChild(cloned);
                    window.log.push("after append, refDoc.documentElement: " + (referenceDoc.documentElement ? referenceDoc.documentElement.tagName : "null"));
                } catch(e) {
                    window.log.push("actual.onload error: " + e.message);
                }

                expectedIframe.onload = function() {
                    window.log.push("expected.onload");
                    try {
                        window.log.push("in expected.onload, refDoc.documentElement: " + (referenceDoc.documentElement ? referenceDoc.documentElement.tagName : "null"));
                    } catch(e) {
                        window.log.push("expected.onload error: " + e.message);
                    }
                };
                expectedIframe.src = "data:text/html,<html><body>expected</body></html>";
            };
            actualIframe.src = "data:text/html,<html><body>actual</body></html>";
            return "ok";
        })()
    "#;

    rt.eval(script).expect("eval setup");
    for _ in 0..10 {
        rt.tick();
    }
    let log_str = rt.eval("JSON.stringify(window.log)").expect("eval log");
    assert!(log_str.contains("\"after append, refDoc.documentElement: HTML\""));
    assert!(log_str.contains("\"in expected.onload, refDoc.documentElement: HTML\""));
}
