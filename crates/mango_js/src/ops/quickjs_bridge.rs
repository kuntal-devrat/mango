//! QuickJS (`rquickjs`) op bridge for `mango_js`.
//!
//! Exposes every `op_mango_*` function on `globalThis.Deno.core.ops` so that
//! Mango's JavaScript prelude, DOM bindings, and Web API shims run directly on QuickJS.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rquickjs::function::{Opt, Rest};
use rquickjs::{
    Array, ArrayBuffer, Coerced, Ctx, FromJs, Function, Object, Result as QjsResult, TypedArray,
    Value,
};

use crate::op_compat::OpState;
use crate::ops::{console, dom, realm, web};

pub trait FromQjsArg<'js>: Sized {
    fn from_qjs_arg(ctx: &Ctx<'js>, val: Value<'js>) -> QjsResult<Self>;
}

impl<'js> FromQjsArg<'js> for bool {
    fn from_qjs_arg(_ctx: &Ctx<'js>, val: Value<'js>) -> QjsResult<Self> {
        if let Some(b) = val.as_bool() {
            Ok(b)
        } else if let Some(n) = val.as_number() {
            Ok(n != 0.0 && !n.is_nan())
        } else if let Some(s) = val.as_string() {
            Ok(!s.to_string()?.is_empty())
        } else {
            Ok(!val.is_null() && !val.is_undefined())
        }
    }
}

impl<'js> FromQjsArg<'js> for u32 {
    fn from_qjs_arg(_ctx: &Ctx<'js>, val: Value<'js>) -> QjsResult<Self> {
        if let Some(i) = val.as_int() {
            Ok(i as u32)
        } else if let Some(f) = val.as_float() {
            Ok(if f.is_finite() { (f as i64) as u32 } else { 0 })
        } else {
            Ok(0)
        }
    }
}

impl<'js> FromQjsArg<'js> for i32 {
    fn from_qjs_arg(_ctx: &Ctx<'js>, val: Value<'js>) -> QjsResult<Self> {
        if let Some(i) = val.as_int() {
            Ok(i)
        } else if let Some(f) = val.as_float() {
            Ok(if f.is_finite() { f as i32 } else { 0 })
        } else {
            Ok(0)
        }
    }
}

impl<'js> FromQjsArg<'js> for f32 {
    fn from_qjs_arg(_ctx: &Ctx<'js>, val: Value<'js>) -> QjsResult<Self> {
        Ok(val.as_number().map(|n| n as f32).unwrap_or(0.0))
    }
}

impl<'js> FromQjsArg<'js> for Option<f64> {
    fn from_qjs_arg(_ctx: &Ctx<'js>, val: Value<'js>) -> QjsResult<Self> {
        if val.is_null() || val.is_undefined() {
            Ok(None)
        } else {
            Ok(val.as_number())
        }
    }
}

impl<'js> FromQjsArg<'js> for String {
    fn from_qjs_arg(ctx: &Ctx<'js>, val: Value<'js>) -> QjsResult<Self> {
        if val.is_null() || val.is_undefined() {
            Ok(String::new())
        } else if let Some(s) = val.as_string() {
            s.to_string()
        } else {
            Ok(Coerced::<String>::from_js(ctx, val)?.0)
        }
    }
}

impl<'js> FromQjsArg<'js> for Option<String> {
    fn from_qjs_arg(ctx: &Ctx<'js>, val: Value<'js>) -> QjsResult<Self> {
        if val.is_null() || val.is_undefined() {
            Ok(None)
        } else {
            Ok(Some(String::from_qjs_arg(ctx, val)?))
        }
    }
}

impl<'js> FromQjsArg<'js> for Vec<String> {
    fn from_qjs_arg(ctx: &Ctx<'js>, val: Value<'js>) -> QjsResult<Self> {
        if let Some(arr) = val.as_array() {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr.iter::<Value<'js>>() {
                out.push(String::from_qjs_arg(ctx, item?)?);
            }
            Ok(out)
        } else {
            Ok(Vec::new())
        }
    }
}

impl<'js> FromQjsArg<'js> for Vec<u8> {
    fn from_qjs_arg(_ctx: &Ctx<'js>, val: Value<'js>) -> QjsResult<Self> {
        if let Some(arr) = val.as_array() {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr.iter::<Value<'js>>() {
                let v = item?;
                let n = v.as_number().unwrap_or(0.0);
                out.push(if n.is_finite() { (n as i64) as u8 } else { 0 });
            }
            Ok(out)
        } else if let Ok(ta) = TypedArray::<u8>::from_value(val.clone()) {
            // SAFETY: QuickJS does not run JS code while copying out of the TypedArray slice.
            Ok(unsafe { ta.as_bytes() }
                .map(|b| b.to_vec())
                .unwrap_or_default())
        } else if let Ok(ta) = TypedArray::<i8>::from_value(val.clone()) {
            // SAFETY: QuickJS does not run JS code while copying out of the TypedArray slice.
            Ok(unsafe { ta.as_bytes() }
                .map(|b| b.to_vec())
                .unwrap_or_default())
        } else if let Some(ab) = ArrayBuffer::from_value(val) {
            // SAFETY: QuickJS does not run JS code while copying out of the ArrayBuffer slice.
            Ok(unsafe { ab.as_bytes() }
                .map(|b| b.to_vec())
                .unwrap_or_default())
        } else {
            Ok(Vec::new())
        }
    }
}

pub trait IntoQjsRet<'js> {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>>;
}

impl<'js> IntoQjsRet<'js> for () {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        Ok(Value::new_undefined(ctx.clone()))
    }
}

impl<'js> IntoQjsRet<'js> for bool {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        Ok(Value::new_bool(ctx.clone(), self))
    }
}

impl<'js> IntoQjsRet<'js> for u8 {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        Ok(Value::new_int(ctx.clone(), self as i32))
    }
}

impl<'js> IntoQjsRet<'js> for u16 {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        Ok(Value::new_int(ctx.clone(), self as i32))
    }
}

impl<'js> IntoQjsRet<'js> for i32 {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        Ok(Value::new_int(ctx.clone(), self))
    }
}

impl<'js> IntoQjsRet<'js> for u32 {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        if self <= i32::MAX as u32 {
            Ok(Value::new_int(ctx.clone(), self as i32))
        } else {
            Ok(Value::new_float(ctx.clone(), self as f64))
        }
    }
}

impl<'js> IntoQjsRet<'js> for f32 {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        Ok(Value::new_float(ctx.clone(), self as f64))
    }
}

impl<'js> IntoQjsRet<'js> for String {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        Ok(rquickjs::String::from_str(ctx.clone(), &self)?.into_value())
    }
}

impl<'js> IntoQjsRet<'js> for Option<String> {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        match self {
            Some(s) => s.into_qjs_ret(ctx),
            None => Ok(Value::new_null(ctx.clone())),
        }
    }
}

impl<'js, T: IntoQjsRet<'js>> IntoQjsRet<'js> for Vec<T> {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        let arr = Array::new(ctx.clone())?;
        for (i, item) in self.into_iter().enumerate() {
            arr.set(i, item.into_qjs_ret(ctx)?)?;
        }
        Ok(arr.into_value())
    }
}

impl<'js> IntoQjsRet<'js> for (String, String) {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        let arr = Array::new(ctx.clone())?;
        arr.set(0, self.0.into_qjs_ret(ctx)?)?;
        arr.set(1, self.1.into_qjs_ret(ctx)?)?;
        Ok(arr.into_value())
    }
}

impl<'js, T: IntoQjsRet<'js>> IntoQjsRet<'js> for Option<Vec<T>> {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        match self {
            Some(v) => v.into_qjs_ret(ctx),
            None => Ok(Value::new_null(ctx.clone())),
        }
    }
}

impl<'js> IntoQjsRet<'js> for HashMap<String, String> {
    fn into_qjs_ret(self, ctx: &Ctx<'js>) -> QjsResult<Value<'js>> {
        let obj = Object::new(ctx.clone())?;
        for (k, v) in self {
            obj.set(k, v)?;
        }
        Ok(obj.into_value())
    }
}

/// Ensures `globalThis.Deno.core.ops` exists and returns the `ops` object.
pub fn ensure_deno_ops_object<'js>(ctx: &Ctx<'js>) -> QjsResult<Object<'js>> {
    let globals = ctx.globals();
    let ops = Object::new(ctx.clone())?;
    let core = Object::new(ctx.clone())?;
    core.set("ops", ops.clone())?;
    let deno = Object::new(ctx.clone())?;
    deno.set("core", core)?;
    globals.set("Deno", deno)?;
    Ok(ops)
}

/// Helper tying `Ctx<'js>`, `Rest<Value<'js>>`, and return `Value<'js>` to the same `'js` lifetime.
pub fn make_js_op<'js, F>(ctx: &Ctx<'js>, f: F) -> QjsResult<Function<'js>>
where
    F: Fn(Ctx<'js>, Rest<Value<'js>>) -> QjsResult<Value<'js>> + 'js,
{
    Function::new(ctx.clone(), f)
}

macro_rules! bind_state_op {
    ($ctx:expr, $ops:expr, $state:expr, $name:literal, $func:path, []) => {{
        let st = Rc::clone(&$state);
        let f = Function::new($ctx.clone(), move |ctx: Ctx<'js>| {
            let res = {
                let mut guard = st.borrow_mut();
                $func(&mut guard)
            };
            res.into_qjs_ret(&ctx)
        })?;
        $ops.set($name, f)?;
    }};
    ($ctx:expr, $ops:expr, $state:expr, $name:literal, $func:path, [ ($a0:ident : 0 : $t0:ty) ]) => {{
        let st = Rc::clone(&$state);
        let f = Function::new($ctx.clone(), move |ctx: Ctx<'js>, v0: Opt<Value<'js>>| {
            let $a0 = <$t0 as FromQjsArg>::from_qjs_arg(&ctx, v0.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let res = {
                let mut guard = st.borrow_mut();
                $func(&mut guard, $a0)
            };
            res.into_qjs_ret(&ctx)
        })?;
        $ops.set($name, f)?;
    }};
    ($ctx:expr, $ops:expr, $state:expr, $name:literal, $func:path, [ ($a0:ident : 0 : $t0:ty), ($a1:ident : 1 : $t1:ty) ]) => {{
        let st = Rc::clone(&$state);
        let f = Function::new($ctx.clone(), move |ctx: Ctx<'js>, v0: Opt<Value<'js>>, v1: Opt<Value<'js>>| {
            let $a0 = <$t0 as FromQjsArg>::from_qjs_arg(&ctx, v0.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a1 = <$t1 as FromQjsArg>::from_qjs_arg(&ctx, v1.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let res = {
                let mut guard = st.borrow_mut();
                $func(&mut guard, $a0, $a1)
            };
            res.into_qjs_ret(&ctx)
        })?;
        $ops.set($name, f)?;
    }};
    ($ctx:expr, $ops:expr, $state:expr, $name:literal, $func:path, [ ($a0:ident : 0 : $t0:ty), ($a1:ident : 1 : $t1:ty), ($a2:ident : 2 : $t2:ty) ]) => {{
        let st = Rc::clone(&$state);
        let f = Function::new($ctx.clone(), move |ctx: Ctx<'js>, v0: Opt<Value<'js>>, v1: Opt<Value<'js>>, v2: Opt<Value<'js>>| {
            let $a0 = <$t0 as FromQjsArg>::from_qjs_arg(&ctx, v0.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a1 = <$t1 as FromQjsArg>::from_qjs_arg(&ctx, v1.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a2 = <$t2 as FromQjsArg>::from_qjs_arg(&ctx, v2.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let res = {
                let mut guard = st.borrow_mut();
                $func(&mut guard, $a0, $a1, $a2)
            };
            res.into_qjs_ret(&ctx)
        })?;
        $ops.set($name, f)?;
    }};
    ($ctx:expr, $ops:expr, $state:expr, $name:literal, $func:path, [ ($a0:ident : 0 : $t0:ty), ($a1:ident : 1 : $t1:ty), ($a2:ident : 2 : $t2:ty), ($a3:ident : 3 : $t3:ty) ]) => {{
        let st = Rc::clone(&$state);
        let f = Function::new($ctx.clone(), move |ctx: Ctx<'js>, v0: Opt<Value<'js>>, v1: Opt<Value<'js>>, v2: Opt<Value<'js>>, v3: Opt<Value<'js>>| {
            let $a0 = <$t0 as FromQjsArg>::from_qjs_arg(&ctx, v0.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a1 = <$t1 as FromQjsArg>::from_qjs_arg(&ctx, v1.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a2 = <$t2 as FromQjsArg>::from_qjs_arg(&ctx, v2.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a3 = <$t3 as FromQjsArg>::from_qjs_arg(&ctx, v3.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let res = {
                let mut guard = st.borrow_mut();
                $func(&mut guard, $a0, $a1, $a2, $a3)
            };
            res.into_qjs_ret(&ctx)
        })?;
        $ops.set($name, f)?;
    }};
    ($ctx:expr, $ops:expr, $state:expr, $name:literal, $func:path, [ ($a0:ident : 0 : $t0:ty), ($a1:ident : 1 : $t1:ty), ($a2:ident : 2 : $t2:ty), ($a3:ident : 3 : $t3:ty), ($a4:ident : 4 : $t4:ty) ]) => {{
        let st = Rc::clone(&$state);
        let f = Function::new($ctx.clone(), move |ctx: Ctx<'js>, v0: Opt<Value<'js>>, v1: Opt<Value<'js>>, v2: Opt<Value<'js>>, v3: Opt<Value<'js>>, v4: Opt<Value<'js>>| {
            let $a0 = <$t0 as FromQjsArg>::from_qjs_arg(&ctx, v0.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a1 = <$t1 as FromQjsArg>::from_qjs_arg(&ctx, v1.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a2 = <$t2 as FromQjsArg>::from_qjs_arg(&ctx, v2.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a3 = <$t3 as FromQjsArg>::from_qjs_arg(&ctx, v3.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a4 = <$t4 as FromQjsArg>::from_qjs_arg(&ctx, v4.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let res = {
                let mut guard = st.borrow_mut();
                $func(&mut guard, $a0, $a1, $a2, $a3, $a4)
            };
            res.into_qjs_ret(&ctx)
        })?;
        $ops.set($name, f)?;
    }};
    ($ctx:expr, $ops:expr, $state:expr, $name:literal, $func:path, [ $( ($arg:ident : $idx:literal : $ty:ty) ),* ]) => {{
        let st = Rc::clone(&$state);
        let f = make_js_op(
            $ctx,
            move |ctx, args| {
                let _ = &args;
                $(
                    let raw = args
                        .0
                        .get($idx)
                        .cloned()
                        .unwrap_or_else(|| Value::new_undefined(ctx.clone()));
                    let $arg = <$ty as FromQjsArg>::from_qjs_arg(&ctx, raw)?;
                )*
                let res = {
                    let mut guard = st.borrow_mut();
                    $func(&mut guard, $( $arg ),*)
                };
                res.into_qjs_ret(&ctx)
            },
        )?;
        $ops.set($name, f)?;
    }};
}

macro_rules! bind_plain_op {
    ($ctx:expr, $ops:expr, $name:literal, $func:path, [ ($a0:ident : 0 : $t0:ty) ]) => {{
        let f = Function::new($ctx.clone(), move |ctx: Ctx<'js>, v0: Opt<Value<'js>>| {
            let $a0 = <$t0 as FromQjsArg>::from_qjs_arg(&ctx, v0.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let res = $func($a0);
            res.into_qjs_ret(&ctx)
        })?;
        $ops.set($name, f)?;
    }};
    ($ctx:expr, $ops:expr, $name:literal, $func:path, [ ($a0:ident : 0 : $t0:ty), ($a1:ident : 1 : $t1:ty) ]) => {{
        let f = Function::new($ctx.clone(), move |ctx: Ctx<'js>, v0: Opt<Value<'js>>, v1: Opt<Value<'js>>| {
            let $a0 = <$t0 as FromQjsArg>::from_qjs_arg(&ctx, v0.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let $a1 = <$t1 as FromQjsArg>::from_qjs_arg(&ctx, v1.0.unwrap_or_else(|| Value::new_undefined(ctx.clone())))?;
            let res = $func($a0, $a1);
            res.into_qjs_ret(&ctx)
        })?;
        $ops.set($name, f)?;
    }};
    ($ctx:expr, $ops:expr, $name:literal, $func:path, [ $( ($arg:ident : $idx:literal : $ty:ty) ),* ]) => {{
        let f = make_js_op(
            $ctx,
            move |ctx, args| {
                let _ = &args;
                $(
                    let raw = args
                        .0
                        .get($idx)
                        .cloned()
                        .unwrap_or_else(|| Value::new_undefined(ctx.clone()));
                    let $arg = <$ty as FromQjsArg>::from_qjs_arg(&ctx, raw)?;
                )*
                let res = $func($( $arg ),*);
                res.into_qjs_ret(&ctx)
            },
        )?;
        $ops.set($name, f)?;
    }};
}

/// Installs all Mango DOM, Canvas, Console, Realm, and Web API ops onto `globalThis.Deno.core.ops`.
pub fn install_ops<'js>(ctx: &Ctx<'js>, op_state: Rc<RefCell<OpState>>) -> QjsResult<()> {
    let ops = ensure_deno_ops_object(ctx)?;

    // Console
    bind_state_op!(ctx, ops, op_state, "op_mango_console", console::op_mango_console, [(a0: 0: u32), (a1: 1: String)]);

    // Origin / COI
    bind_state_op!(ctx, ops, op_state, "op_mango_get_cross_origin_isolated", web::op_mango_get_cross_origin_isolated, []);

    // Cross-realm QuickJS contexts
    {
        let st = Rc::clone(&op_state);
        let f = make_js_op(ctx, move |ctx, _args| realm::op_mango_create_realm(&ctx, &st))?;
        ops.set("op_mango_create_realm", f)?;
    }
    {
        let st = Rc::clone(&op_state);
        let f = make_js_op(ctx, move |ctx, args| {
            let val = args
                .0
                .first()
                .cloned()
                .unwrap_or_else(|| Value::new_undefined(ctx.clone()));
            let id = realm::op_mango_get_value_realm_id(&ctx, &st, val);
            id.into_qjs_ret(&ctx)
        })?;
        ops.set("op_mango_get_value_realm_id", f)?;
    }
    {
        let st = Rc::clone(&op_state);
        let f = make_js_op(ctx, move |ctx, args| {
            let get = |i: usize| {
                args.0
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| Value::new_undefined(ctx.clone()))
            };
            let realm_id = u32::from_qjs_arg(&ctx, get(0))?;
            let code = String::from_qjs_arg(&ctx, get(1))?;
            realm::op_mango_eval_in_realm(
                &ctx, &st, realm_id, code, get(2), get(3), get(4), get(5), get(6), get(7),
            )
        })?;
        ops.set("op_mango_eval_in_realm", f)?;
    }
    {
        let st = Rc::clone(&op_state);
        let f = make_js_op(ctx, move |ctx, args| {
            let get = |i: usize| {
                args.0
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| Value::new_undefined(ctx.clone()))
            };
            let realm_id = u32::from_qjs_arg(&ctx, get(0))?;
            realm::op_mango_call_in_realm(&ctx, &st, realm_id, get(1), get(2), get(3))
        })?;
        ops.set("op_mango_call_in_realm", f)?;
    }

    // Timers & Web APIs
    bind_state_op!(ctx, ops, op_state, "op_mango_schedule_timer", web::op_mango_schedule_timer, [(a0: 0: u32), (a1: 1: u32), (a2: 2: bool), (a3: 3: bool)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_cancel_timer", web::op_mango_cancel_timer, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_notify_raf_queued", web::op_mango_notify_raf_queued, []);
    bind_state_op!(ctx, ops, op_state, "op_mango_set_observers_active", web::op_mango_set_observers_active, [(a0: 0: bool)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_alert", web::op_mango_alert, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_navigate", web::op_mango_navigate, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_open_window", web::op_mango_open_window, [(a0: 0: String), (a1: 1: String), (a2: 2: String)]);
    bind_plain_op!(ctx, ops, "op_mango_random_bytes", web::op_mango_random_bytes, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_ls_get", web::op_mango_ls_get, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_ls_set", web::op_mango_ls_set, [(a0: 0: String), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_ls_remove", web::op_mango_ls_remove, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_ls_clear", web::op_mango_ls_clear, []);
    bind_state_op!(ctx, ops, op_state, "op_mango_ls_keys", web::op_mango_ls_keys, []);
    bind_state_op!(ctx, ops, op_state, "op_mango_ss_get", web::op_mango_ss_get, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_ss_set", web::op_mango_ss_set, [(a0: 0: String), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_ss_remove", web::op_mango_ss_remove, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_ss_clear", web::op_mango_ss_clear, []);
    bind_state_op!(ctx, ops, op_state, "op_mango_ss_keys", web::op_mango_ss_keys, []);
    bind_state_op!(ctx, ops, op_state, "op_mango_idb_load", web::op_mango_idb_load, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_idb_save", web::op_mango_idb_save, [(a0: 0: String), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_idb_delete", web::op_mango_idb_delete, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_idb_list", web::op_mango_idb_list, []);
    bind_state_op!(ctx, ops, op_state, "op_mango_worker_create", web::op_mango_worker_create, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_worker_post_message", web::op_mango_worker_post_message, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_worker_terminate", web::op_mango_worker_terminate, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_blob_register", web::op_mango_blob_register, [(a0: 0: String), (a1: 1: String)]);
    {
        let st = Rc::clone(&op_state);
        let f = make_js_op(ctx, move |ctx, args| {
            let get = |i: usize| {
                args.0
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| Value::new_undefined(ctx.clone()))
            };
            let blob_id = String::from_qjs_arg(&ctx, get(0))?;
            let data = Vec::<u8>::from_qjs_arg(&ctx, get(1))?;
            let content_type = String::from_qjs_arg(&ctx, get(2))?;
            let mut guard = st.borrow_mut();
            web::op_mango_blob_register_bytes(&mut guard, blob_id, &data, content_type);
            ().into_qjs_ret(&ctx)
        })?;
        ops.set("op_mango_blob_register_bytes", f)?;
    }
    bind_state_op!(ctx, ops, op_state, "op_mango_blob_revoke", web::op_mango_blob_revoke, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_ws_connect", web::op_mango_ws_connect, [(a0: 0: u32), (a1: 1: String), (a2: 2: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_ws_send", web::op_mango_ws_send, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_ws_close", web::op_mango_ws_close, [(a0: 0: u32), (a1: 1: u32), (a2: 2: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_fetch", web::op_mango_fetch, [(a0: 0: String), (a1: 1: String), (a2: 2: String), (a3: 3: Option<String>), (a4: 4: String), (a5: 5: String), (a6: 6: bool)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_start_fetch", web::op_mango_start_fetch, [(a0: 0: u32), (a1: 1: String), (a2: 2: String), (a3: 3: String), (a4: 4: String), (a5: 5: String), (a6: 6: String), (a7: 7: bool)]);

    // BroadcastChannel, SharedWorker & Web Locks
    bind_state_op!(ctx, ops, op_state, "op_mango_broadcast_create", web::op_mango_broadcast_create, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_broadcast_post", web::op_mango_broadcast_post, [(a0: 0: u32), (a1: 1: String), (a2: 2: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_broadcast_close", web::op_mango_broadcast_close, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_shared_worker_connect", web::op_mango_shared_worker_connect, [(a0: 0: u32), (a1: 1: String), (a2: 2: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_shared_worker_post", web::op_mango_shared_worker_post, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_shared_worker_close_port", web::op_mango_shared_worker_close_port, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_locks_request", web::op_mango_locks_request, [(a0: 0: String), (a1: 1: String), (a2: 2: bool), (a3: 3: bool), (a4: 4: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_locks_release", web::op_mango_locks_release, [(a0: 0: String), (a1: 1: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_locks_abort", web::op_mango_locks_abort, [(a0: 0: String), (a1: 1: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_locks_query", web::op_mango_locks_query, []);

    // DOM Creation & Mutation
    bind_state_op!(ctx, ops, op_state, "op_mango_create_element", dom::op_mango_create_element, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_create_element_ns", dom::op_mango_create_element_ns, [(a0: 0: Option<String>), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_create_text_node", dom::op_mango_create_text_node, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_create_comment", dom::op_mango_create_comment, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_create_fragment", dom::op_mango_create_fragment, []);
    bind_state_op!(ctx, ops, op_state, "op_mango_register_subframe_html", dom::op_mango_register_subframe_html, [(a0: 0: String), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_register_subframe_policy", dom::op_mango_register_subframe_policy, [(a0: 0: String), (a1: 1: Option<String>)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_mark_dom_dirty", dom::op_mango_mark_dom_dirty, []);
    bind_state_op!(ctx, ops, op_state, "op_mango_attach_shadow", dom::op_mango_attach_shadow, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_shadow_root", dom::op_mango_get_shadow_root, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_shadow_root_mode", dom::op_mango_get_shadow_root_mode, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_shadow_host", dom::op_mango_get_shadow_host, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_clone_node", dom::op_mango_clone_node, [(a0: 0: u32), (a1: 1: bool)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_append_child", dom::op_mango_append_child, [(a0: 0: u32), (a1: 1: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_remove_child", dom::op_mango_remove_child, [(a0: 0: u32), (a1: 1: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_insert_before", dom::op_mango_insert_before, [(a0: 0: u32), (a1: 1: u32), (a2: 2: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_move_before", dom::op_mango_move_before, [(a0: 0: u32), (a1: 1: u32), (a2: 2: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_replace_child", dom::op_mango_replace_child, [(a0: 0: u32), (a1: 1: u32), (a2: 2: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_retain_js_wrapper", dom::op_mango_retain_js_wrapper, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_release_js_wrapper", dom::op_mango_release_js_wrapper, [(a0: 0: u32)]);

    // DOM Query
    bind_state_op!(ctx, ops, op_state, "op_mango_get_element_by_id", dom::op_mango_get_element_by_id, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_element_namespace", dom::op_mango_get_element_namespace, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_query_selector", dom::op_mango_query_selector, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_query_selector_all", dom::op_mango_query_selector_all, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_document_elements", dom::op_mango_get_document_elements, [(a0: 0: String)]);

    // DOM Text & HTML
    bind_state_op!(ctx, ops, op_state, "op_mango_get_text_content", dom::op_mango_get_text_content, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_set_text_content", dom::op_mango_set_text_content, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_inner_html", dom::op_mango_get_inner_html, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_set_inner_html", dom::op_mango_set_inner_html, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_outer_html", dom::op_mango_get_outer_html, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_set_outer_html", dom::op_mango_set_outer_html, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_template_content", dom::op_mango_get_template_content, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_set_adopted_stylesheets", dom::op_mango_set_adopted_stylesheets, [(a0: 0: u32), (a1: 1: Vec<String>)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_register_external_stylesheet", dom::op_mango_register_external_stylesheet, [(a0: 0: u32), (a1: 1: String), (a2: 2: String)]);

    // DOM Attributes
    bind_state_op!(ctx, ops, op_state, "op_mango_get_attribute", dom::op_mango_get_attribute, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_set_attribute", dom::op_mango_set_attribute, [(a0: 0: u32), (a1: 1: String), (a2: 2: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_remove_attribute", dom::op_mango_remove_attribute, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_has_attribute", dom::op_mango_has_attribute, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_attribute_names", dom::op_mango_get_attribute_names, [(a0: 0: u32)]);

    // DOM Metadata & Traversal
    bind_state_op!(ctx, ops, op_state, "op_mango_get_tag_name", dom::op_mango_get_tag_name, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_local_name", dom::op_mango_get_local_name, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_node_type", dom::op_mango_get_node_type, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_node_name", dom::op_mango_get_node_name, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_doctype_public_id", dom::op_mango_get_doctype_public_id, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_doctype_system_id", dom::op_mango_get_doctype_system_id, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_node_value", dom::op_mango_get_node_value, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_set_node_value", dom::op_mango_set_node_value, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_parent", dom::op_mango_get_parent, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_parent_node", dom::op_mango_get_parent_node, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_children", dom::op_mango_get_children, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_child_node_ids", dom::op_mango_get_child_node_ids, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_first_element_child", dom::op_mango_get_first_element_child, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_last_element_child", dom::op_mango_get_last_element_child, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_next_element_sibling", dom::op_mango_get_next_element_sibling, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_previous_element_sibling", dom::op_mango_get_previous_element_sibling, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_first_child", dom::op_mango_get_first_child, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_last_child", dom::op_mango_get_last_child, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_next_sibling", dom::op_mango_get_next_sibling, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_previous_sibling", dom::op_mango_get_previous_sibling, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_compat_mode", dom::op_mango_get_compat_mode, []);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_character_set", dom::op_mango_get_character_set, []);
    bind_plain_op!(ctx, ops, "op_mango_canonical_charset", dom::op_mango_canonical_charset, [(a0: 0: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_content_type", dom::op_mango_get_content_type, []);

    // Dataset
    bind_state_op!(ctx, ops, op_state, "op_mango_get_dataset_value", dom::op_mango_get_dataset_value, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_set_dataset_value", dom::op_mango_set_dataset_value, [(a0: 0: u32), (a1: 1: String), (a2: 2: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_remove_dataset_value", dom::op_mango_remove_dataset_value, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_dataset_keys", dom::op_mango_get_dataset_keys, [(a0: 0: u32)]);

    // Element Matches & Layout
    bind_state_op!(ctx, ops, op_state, "op_mango_element_contains", dom::op_mango_element_contains, [(a0: 0: u32), (a1: 1: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_compare_document_position", dom::op_mango_compare_document_position, [(a0: 0: u32), (a1: 1: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_element_matches", dom::op_mango_element_matches, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_element_closest", dom::op_mango_element_closest, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_element_rect", dom::op_mango_get_element_rect, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_element_scroll_size", dom::op_mango_get_element_scroll_size, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_element_from_point", dom::op_mango_element_from_point, [(a0: 0: f32), (a1: 1: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_elements_from_point", dom::op_mango_elements_from_point, [(a0: 0: f32), (a1: 1: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_set_focus_state", dom::op_mango_set_focus_state, [(a0: 0: u32), (a1: 1: bool)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_set_hover_state", dom::op_mango_set_hover_state, [(a0: 0: u32), (a1: 1: bool)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_scroll_into_view", dom::op_mango_scroll_into_view, [(a0: 0: u32), (a1: 1: bool)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_scroll_to", dom::op_mango_scroll_to, [(a0: 0: f32), (a1: 1: f32), (a2: 2: bool)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_computed_style", dom::op_mango_get_computed_style, [(a0: 0: u32), (a1: 1: Option<f64>), (a2: 2: Option<f64>)]);
    bind_plain_op!(ctx, ops, "op_mango_css_parse_declaration", dom::op_mango_css_parse_declaration, [(a0: 0: String), (a1: 1: String)]);
    bind_plain_op!(ctx, ops, "op_mango_css_supports", dom::op_mango_css_supports, [(a0: 0: String), (a1: 1: Option<String>)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_get_css_animations", dom::op_mango_get_css_animations, [(a0: 0: u32)]);

    // Cookies
    bind_state_op!(ctx, ops, op_state, "op_mango_cookie_get", dom::op_mango_cookie_get, []);
    bind_state_op!(ctx, ops, op_state, "op_mango_cookie_set", dom::op_mango_cookie_set, [(a0: 0: String)]);

    // Canvas 2D
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_remove", dom::op_mango_canvas_remove, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_resize", dom::op_mango_canvas_resize, [(a0: 0: u32), (a1: 1: u32), (a2: 2: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_set_fill_style", dom::op_mango_canvas_set_fill_style, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_set_stroke_style", dom::op_mango_canvas_set_stroke_style, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_set_line_width", dom::op_mango_canvas_set_line_width, [(a0: 0: u32), (a1: 1: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_set_line_cap", dom::op_mango_canvas_set_line_cap, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_set_line_join", dom::op_mango_canvas_set_line_join, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_set_miter_limit", dom::op_mango_canvas_set_miter_limit, [(a0: 0: u32), (a1: 1: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_set_global_alpha", dom::op_mango_canvas_set_global_alpha, [(a0: 0: u32), (a1: 1: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_set_font", dom::op_mango_canvas_set_font, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_set_text_align", dom::op_mango_canvas_set_text_align, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_set_text_baseline", dom::op_mango_canvas_set_text_baseline, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_fill_rect", dom::op_mango_canvas_fill_rect, [(a0: 0: u32), (a1: 1: f32), (a2: 2: f32), (a3: 3: f32), (a4: 4: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_stroke_rect", dom::op_mango_canvas_stroke_rect, [(a0: 0: u32), (a1: 1: f32), (a2: 2: f32), (a3: 3: f32), (a4: 4: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_clear_rect", dom::op_mango_canvas_clear_rect, [(a0: 0: u32), (a1: 1: f32), (a2: 2: f32), (a3: 3: f32), (a4: 4: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_begin_path", dom::op_mango_canvas_begin_path, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_close_path", dom::op_mango_canvas_close_path, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_move_to", dom::op_mango_canvas_move_to, [(a0: 0: u32), (a1: 1: f32), (a2: 2: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_line_to", dom::op_mango_canvas_line_to, [(a0: 0: u32), (a1: 1: f32), (a2: 2: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_arc", dom::op_mango_canvas_arc, [(a0: 0: u32), (a1: 1: f32), (a2: 2: f32), (a3: 3: f32), (a4: 4: f32), (a5: 5: f32), (a6: 6: bool)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_fill", dom::op_mango_canvas_fill, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_stroke", dom::op_mango_canvas_stroke, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_fill_text", dom::op_mango_canvas_fill_text, [(a0: 0: u32), (a1: 1: String), (a2: 2: f32), (a3: 3: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_stroke_text", dom::op_mango_canvas_stroke_text, [(a0: 0: u32), (a1: 1: String), (a2: 2: f32), (a3: 3: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_measure_text", dom::op_mango_canvas_measure_text, [(a0: 0: u32), (a1: 1: String)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_save", dom::op_mango_canvas_save, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_restore", dom::op_mango_canvas_restore, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_translate", dom::op_mango_canvas_translate, [(a0: 0: u32), (a1: 1: f32), (a2: 2: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_rotate", dom::op_mango_canvas_rotate, [(a0: 0: u32), (a1: 1: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_scale", dom::op_mango_canvas_scale, [(a0: 0: u32), (a1: 1: f32), (a2: 2: f32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_get_image_data", dom::op_mango_canvas_get_image_data, [(a0: 0: u32), (a1: 1: u32), (a2: 2: u32), (a3: 3: u32), (a4: 4: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_put_image_data", dom::op_mango_canvas_put_image_data, [(a0: 0: u32), (a1: 1: Vec<u8>), (a2: 2: i32), (a3: 3: i32), (a4: 4: i32), (a5: 5: i32), (a6: 6: u32), (a7: 7: u32), (a8: 8: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_to_data_url", dom::op_mango_canvas_to_data_url, [(a0: 0: u32)]);
    bind_state_op!(ctx, ops, op_state, "op_mango_canvas_draw_canvas", dom::op_mango_canvas_draw_canvas, [(a0: 0: u32), (a1: 1: u32), (a2: 2: f32), (a3: 3: f32), (a4: 4: f32), (a5: 5: f32), (a6: 6: f32), (a7: 7: f32), (a8: 8: f32), (a9: 9: f32)]);

    Ok(())
}
