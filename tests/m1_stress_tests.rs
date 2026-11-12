//! M1 boundary tests for JavaScript exception safety and large-string handling.

use mango_browser::browser::BrowserChrome;

#[test]
fn test_browser_eval_js_exceptions_and_panics() {
    let mut browser = BrowserChrome::new(800, 600);

    // 1. Basic evaluation
    let res = browser.eval_js("1 + 1");
    assert_eq!(res.as_deref(), Ok("2"));

    // 2. Syntax Error
    let res_syntax = browser.eval_js("function ( {");
    assert!(res_syntax.is_err(), "Syntax error must return Err");
    let err_str = res_syntax.unwrap_err();
    assert!(
        err_str.contains("SyntaxError") || err_str.contains("JS Error"),
        "Unexpected syntax error msg: {err_str}"
    );

    // 3. Runtime Error (throw Error)
    let res_throw = browser.eval_js("throw new Error('deliberate error')");
    assert!(res_throw.is_err(), "Thrown error must return Err");
    assert!(res_throw.unwrap_err().contains("deliberate error"));

    // 4. Throwing primitives
    let res_num = browser.eval_js("throw 42");
    assert!(res_num.is_err());
    assert!(res_num.unwrap_err().contains("42"));

    let res_null = browser.eval_js("throw null");
    assert!(res_null.is_err());
    assert!(res_null.unwrap_err().contains("null"));

    let res_undef = browser.eval_js("throw undefined");
    assert!(res_undef.is_err());
    assert!(res_undef.unwrap_err().contains("undefined"));

    // 5. Throwing in toString of returned value
    let res_tostr = browser.eval_js("({ toString() { throw new Error('poisoned toString'); } })");
    // Verify it doesn't panic
    println!("toString throwing result: {:?}", res_tostr);

    // 6. Deep recursion / stack overflow
    let res_rec = browser.eval_js("(function rec() { return rec(); })()");
    assert!(res_rec.is_err(), "Stack overflow must return Err");
    let rec_err = res_rec.unwrap_err();
    assert!(
        rec_err.contains("Maximum call stack size exceeded") || rec_err.contains("JS Error"),
        "Unexpected stack overflow msg: {rec_err}"
    );

    // 7. Post-error evaluation safety (engine must remain functional)
    let res_post = browser.eval_js("10 * 4 + 2");
    assert_eq!(
        res_post.as_deref(),
        Ok("42"),
        "Engine must recover after exceptions"
    );
}

#[test]
fn test_browser_eval_js_unicode_and_large_strings() {
    let mut browser = BrowserChrome::new(800, 600);

    // Astral plane unicode & null bytes
    let res = browser.eval_js("'\u{1F4A9} \u{0000} \u{200B}'");
    assert!(res.is_ok());
    let s = res.unwrap();
    assert!(s.contains("💩"));

    // Large string generation
    let res_large = browser.eval_js("'A'.repeat(50000)");
    assert!(res_large.is_ok());
    assert_eq!(res_large.unwrap().len(), 50000);
}
