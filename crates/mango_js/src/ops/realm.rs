use std::cell::RefCell;
use std::ffi::CString;
use std::ptr::NonNull;
use std::rc::Rc;

use rquickjs::{Array, Ctx, Error as QjsError, Object, Result as QjsResult, Value, qjs};

use crate::op_compat::OpState;

const REALM_BUILTINS: &[&str] = &[
    "Object",
    "Function",
    "Array",
    "Error",
    "TypeError",
    "RangeError",
    "SyntaxError",
    "ReferenceError",
    "URIError",
    "EvalError",
    "Proxy",
    "Reflect",
    "Promise",
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "RegExp",
    "Date",
    "JSON",
    "Symbol",
    "Number",
    "String",
    "Boolean",
    "Math",
    "parseInt",
    "parseFloat",
    "isNaN",
    "isFinite",
    "encodeURIComponent",
    "decodeURIComponent",
    "encodeURI",
    "decodeURI",
    "escape",
    "unescape",
    "eval",
];

struct RealmEntry {
    ctx: NonNull<qjs::JSContext>,
    object_proto_ptr: *mut std::ffi::c_void,
    function_proto_ptr: *mut std::ffi::c_void,
}

#[derive(Default)]
pub struct RealmTable {
    realms: Vec<RealmEntry>,
}

impl RealmTable {
    pub fn clear(&mut self) {
        for entry in self.realms.drain(..) {
            // SAFETY: Each `entry.ctx` was created with `qjs::JS_NewContext` on the
            // owning runtime and has not been freed yet.
            unsafe {
                qjs::JS_FreeContext(entry.ctx.as_ptr());
            }
        }
    }
}

impl Drop for RealmTable {
    fn drop(&mut self) {
        self.clear();
    }
}

fn value_object_ptr(v: qjs::JSValue) -> *mut std::ffi::c_void {
    // Only object-tagged JSValues carry a heap pointer.
    unsafe {
        if qjs::JS_IsObject(v) {
            // On NaN-boxed 32-bit QuickJS this extracts ptr; on 64-bit `u.ptr` is the JSObject*.
            #[cfg(target_pointer_width = "64")]
            {
                v.u.ptr
            }
            #[cfg(not(target_pointer_width = "64"))]
            {
                (v as usize) as *mut std::ffi::c_void
            }
        } else {
            std::ptr::null_mut()
        }
    }
}

fn ok_tuple<'js>(ctx: &Ctx<'js>, ok: bool, val: Value<'js>) -> QjsResult<Value<'js>> {
    let arr = Array::new(ctx.clone())?;
    arr.set(0, ok)?;
    arr.set(1, val)?;
    Ok(arr.into_value())
}

fn format_qjs_error_value<'js>(ctx: &Ctx<'js>, raw_ctx: *mut qjs::JSContext) -> Value<'js> {
    // SAFETY: `raw_ctx` is valid and belongs to the same `JSRuntime` as `ctx`.
    unsafe {
        let exc = qjs::JS_GetException(raw_ctx);
        Value::from_raw(ctx.clone(), exc)
    }
}

/// Creates a new QuickJS realm (`JSContext`) sharing the same runtime heap, returning
/// an object exposing that realm's distinct intrinsics plus `realmId`.
pub fn op_mango_create_realm<'js>(
    ctx: &Ctx<'js>,
    state: &Rc<RefCell<OpState>>,
) -> QjsResult<Value<'js>> {
    let main_raw = ctx.as_raw().as_ptr();
    // SAFETY: `main_raw` is valid for the duration of this call; `JS_NewContext` creates
    // a new realm with fresh intrinsic builtins inside the same `JSRuntime`.
    let raw_realm = unsafe { qjs::JS_NewContext(qjs::JS_GetRuntime(main_raw)) };
    let Some(realm_ptr) = NonNull::new(raw_realm) else {
        return Err(QjsError::Unknown);
    };

    let out = Object::new(ctx.clone())?;
    let mut object_proto_ptr = std::ptr::null_mut();
    let mut function_proto_ptr = std::ptr::null_mut();

    // SAFETY: `raw_realm` is a freshly created valid QuickJS context with standard builtins.
    unsafe {
        let realm_global = qjs::JS_GetGlobalObject(raw_realm);
        for name in REALM_BUILTINS {
            let cname = CString::new(*name).unwrap();
            let prop = qjs::JS_GetPropertyStr(raw_realm, realm_global, cname.as_ptr());
            if qjs::JS_IsException(prop) {
                let exc = qjs::JS_GetException(raw_realm);
                qjs::JS_FreeValue(raw_realm, exc);
                continue;
            }
            if *name == "Object" && qjs::JS_IsObject(prop) {
                let pkey = c"prototype";
                let proto = qjs::JS_GetPropertyStr(raw_realm, prop, pkey.as_ptr());
                object_proto_ptr = value_object_ptr(proto);
                qjs::JS_FreeValue(raw_realm, proto);
            } else if *name == "Function" && qjs::JS_IsObject(prop) {
                let pkey = c"prototype";
                let proto = qjs::JS_GetPropertyStr(raw_realm, prop, pkey.as_ptr());
                function_proto_ptr = value_object_ptr(proto);
                qjs::JS_FreeValue(raw_realm, proto);
            }
            let val = Value::from_raw(ctx.clone(), prop);
            out.set(*name, val)?;
        }
        qjs::JS_FreeValue(raw_realm, realm_global);
    }

    let realm_id = {
        let mut op_state = state.borrow_mut();
        if !op_state.has::<RealmTable>() {
            op_state.put(RealmTable::default());
        }
        let table = op_state.borrow_mut::<RealmTable>();
        table.realms.push(RealmEntry {
            ctx: realm_ptr,
            object_proto_ptr,
            function_proto_ptr,
        });
        table.realms.len() as u32
    };

    out.set("realmId", realm_id)?;
    Ok(out.into_value())
}

/// Returns the 1-based realm ID owning `val`, or `0` if it belongs to the main realm.
pub fn op_mango_get_value_realm_id<'js>(
    ctx: &Ctx<'js>,
    state: &Rc<RefCell<OpState>>,
    val: Value<'js>,
) -> u32 {
    if !val.is_object() {
        return 0;
    }
    let op_state = state.borrow();
    let Some(table) = op_state.try_borrow::<RealmTable>() else {
        return 0;
    };
    if table.realms.is_empty() {
        return 0;
    }

    let raw_ctx = ctx.as_raw().as_ptr();
    // SAFETY: Walk the prototype chain to match against each realm's root `Object.prototype`
    // or `Function.prototype` pointer. Bounded to avoid cycles.
    unsafe {
        let mut cur = qjs::JS_DupValue(raw_ctx, val.as_raw());
        for _ in 0..32 {
            let ptr = value_object_ptr(cur);
            if !ptr.is_null() {
                for (idx, entry) in table.realms.iter().enumerate() {
                    if ptr == entry.object_proto_ptr || ptr == entry.function_proto_ptr {
                        qjs::JS_FreeValue(raw_ctx, cur);
                        return (idx + 1) as u32;
                    }
                }
            }
            let next = qjs::JS_GetPrototype(raw_ctx, cur);
            qjs::JS_FreeValue(raw_ctx, cur);
            if qjs::JS_IsException(next) {
                let exc = qjs::JS_GetException(raw_ctx);
                qjs::JS_FreeValue(raw_ctx, exc);
                break;
            }
            if qjs::JS_IsNull(next) || !qjs::JS_IsObject(next) {
                qjs::JS_FreeValue(raw_ctx, next);
                break;
            }
            cur = next;
        }
        0
    }
}

fn get_realm_ctx(state: &Rc<RefCell<OpState>>, realm_id: u32) -> Option<NonNull<qjs::JSContext>> {
    if realm_id == 0 {
        return None;
    }
    let op_state = state.borrow();
    let table = op_state.try_borrow::<RealmTable>()?;
    table
        .realms
        .get((realm_id - 1) as usize)
        .map(|entry| entry.ctx)
}

/// Evaluates `code` inside the given realm context with bound window/document globals.
pub fn op_mango_eval_in_realm<'js>(
    ctx: &Ctx<'js>,
    state: &Rc<RefCell<OpState>>,
    realm_id: u32,
    code: String,
    win_proxy: Value<'js>,
    self_val: Value<'js>,
    parent_val: Value<'js>,
    top_val: Value<'js>,
    doc_val: Value<'js>,
    loc_val: Value<'js>,
) -> QjsResult<Value<'js>> {
    let Some(realm_ptr) = get_realm_ctx(state, realm_id) else {
        let msg = rquickjs::String::from_str(ctx.clone(), "Invalid realm")?.into_value();
        return ok_tuple(ctx, false, msg);
    };
    let raw_realm = realm_ptr.as_ptr();
    let wrapped = format!(
        "(function(window, self, parent, top, document, location, globalThis) {{\n{code}\n}})"
    );
    let Ok(csrc) = CString::new(wrapped) else {
        let msg = rquickjs::String::from_str(ctx.clone(), "Script contains NUL byte")?.into_value();
        return ok_tuple(ctx, false, msg);
    };
    let src_len = csrc.as_bytes().len();

    // SAFETY: `raw_realm` is valid for this runtime, and all passed `JSValue`s share the
    // same `JSRuntime` heap. `JS_Call` does not consume `argv` or `this_obj` references.
    unsafe {
        let fn_val = qjs::JS_Eval(
            raw_realm,
            csrc.as_ptr(),
            src_len as _,
            c"<realm>".as_ptr(),
            qjs::JS_EVAL_TYPE_GLOBAL as i32,
        );
        if qjs::JS_IsException(fn_val) {
            let exc = format_qjs_error_value(ctx, raw_realm);
            return ok_tuple(ctx, false, exc);
        }
        if !qjs::JS_IsFunction(raw_realm, fn_val) {
            qjs::JS_FreeValue(raw_realm, fn_val);
            let msg = rquickjs::String::from_str(
                ctx.clone(),
                "Compiled realm wrapper is not callable",
            )?
            .into_value();
            return ok_tuple(ctx, false, msg);
        }

        let mut args = [
            win_proxy.as_raw(),
            self_val.as_raw(),
            parent_val.as_raw(),
            top_val.as_raw(),
            doc_val.as_raw(),
            loc_val.as_raw(),
            win_proxy.as_raw(),
        ];
        let res = qjs::JS_Call(
            raw_realm,
            fn_val,
            win_proxy.as_raw(),
            args.len() as i32,
            args.as_mut_ptr(),
        );
        qjs::JS_FreeValue(raw_realm, fn_val);

        if qjs::JS_IsException(res) {
            let exc = format_qjs_error_value(ctx, raw_realm);
            ok_tuple(ctx, false, exc)
        } else {
            let val = Value::from_raw(ctx.clone(), res);
            ok_tuple(ctx, true, val)
        }
    }
}

/// Invokes a function `fn_val` with `this_val` and `args_arr` inside the given realm context.
pub fn op_mango_call_in_realm<'js>(
    ctx: &Ctx<'js>,
    state: &Rc<RefCell<OpState>>,
    realm_id: u32,
    fn_val: Value<'js>,
    this_val: Value<'js>,
    args_arr: Value<'js>,
) -> QjsResult<Value<'js>> {
    let Some(realm_ptr) = get_realm_ctx(state, realm_id) else {
        let msg = rquickjs::String::from_str(ctx.clone(), "Invalid realm")?.into_value();
        return ok_tuple(ctx, false, msg);
    };
    let raw_realm = realm_ptr.as_ptr();

    let mut owned_args: Vec<Value<'js>> = Vec::new();
    if let Some(arr) = args_arr.as_array() {
        for item in arr.iter::<Value<'js>>() {
            owned_args.push(item?);
        }
    }
    let mut raw_args: Vec<qjs::JSValue> = owned_args.iter().map(|v| v.as_raw()).collect();

    // SAFETY: `raw_realm` is valid and shares the runtime heap with `ctx`.
    // Keeping `owned_args`, `fn_val`, and `this_val` alive keeps their refcounts valid
    // across `JS_Call`.
    unsafe {
        let res = qjs::JS_Call(
            raw_realm,
            fn_val.as_raw(),
            this_val.as_raw(),
            raw_args.len() as i32,
            raw_args.as_mut_ptr(),
        );
        if qjs::JS_IsException(res) {
            let exc = format_qjs_error_value(ctx, raw_realm);
            ok_tuple(ctx, false, exc)
        } else {
            let val = Value::from_raw(ctx.clone(), res);
            ok_tuple(ctx, true, val)
        }
    }
}
