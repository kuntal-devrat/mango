use rquickjs::{Context, Function, Module, Runtime};

#[test]
fn test_quickjs_types() {
    let rt = Runtime::new().unwrap();
    let ctx = Context::full(&rt).unwrap();

    ctx.with(|ctx| {
        let globals = ctx.globals();
        globals
            .set(
                "op_test_string",
                Function::new(ctx.clone(), |input: String| format!("hello {input}")).unwrap(),
            )
            .unwrap();
        globals
            .set(
                "op_test_vec",
                Function::new(ctx.clone(), |input: Vec<String>| input).unwrap(),
            )
            .unwrap();
        fn op_test_opt<'js>(
            ctx: rquickjs::Ctx<'js>,
            input: Option<String>,
        ) -> rquickjs::Result<rquickjs::Value<'js>> {
            match input {
                Some(s) => Ok(rquickjs::String::from_str(ctx, &s)?.into_value()),
                None => Ok(rquickjs::Value::new_null(ctx)),
            }
        }
        globals
            .set("op_test_opt", Function::new(ctx.clone(), op_test_opt).unwrap())
            .unwrap();

        let _: () = ctx
            .eval(
                "
                const s = op_test_string('world');
                if (s !== 'hello world') throw new Error('string mismatch: ' + s);
                const v = op_test_vec(['a', 'b']);
                if (v.length !== 2 || v[0] !== 'a') throw new Error('vec mismatch');
                const o = op_test_opt(null);
                if (o !== null) throw new Error('opt null mismatch');
                const o2 = op_test_opt('foo');
                if (o2 !== 'foo') throw new Error('opt val mismatch');
            ",
            )
            .unwrap();

        let val: i32 = ctx.eval("40 + 2").unwrap();
        assert_eq!(val, 42);
    });
}

#[test]
fn test_quickjs_module() {
    let rt = Runtime::new().unwrap();
    let ctx = Context::full(&rt).unwrap();

    ctx.with(|ctx| {
        let code = "
            globalThis.testVar = 42;
            export const x = 10;
        ";
        let _ = Module::evaluate(ctx.clone(), "mango://test_mod.js", code).unwrap();
        let val: i32 = ctx.eval("globalThis.testVar").unwrap();
        assert_eq!(val, 42);
    });
}

#[test]
fn test_arbitrary_runtimes_drop_order() {
    let rt1 = Runtime::new().unwrap();
    let ctx1 = Context::full(&rt1).unwrap();
    let rt2 = Runtime::new().unwrap();
    let ctx2 = Context::full(&rt2).unwrap();
    let rt3 = Runtime::new().unwrap();
    let ctx3 = Context::full(&rt3).unwrap();

    assert_eq!(ctx1.with(|c| c.eval::<i32, _>("1 + 1").unwrap()), 2);
    assert_eq!(ctx2.with(|c| c.eval::<i32, _>("2 + 2").unwrap()), 4);
    assert_eq!(ctx3.with(|c| c.eval::<i32, _>("3 + 3").unwrap()), 6);

    drop(ctx2);
    drop(rt2);

    assert_eq!(ctx1.with(|c| c.eval::<i32, _>("10 + 10").unwrap()), 20);
    assert_eq!(ctx3.with(|c| c.eval::<i32, _>("30 + 30").unwrap()), 60);

    drop(ctx1);
    drop(rt1);

    assert_eq!(ctx3.with(|c| c.eval::<i32, _>("100 + 100").unwrap()), 200);

    drop(ctx3);
    drop(rt3);
}
