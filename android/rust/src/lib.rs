//! The door between Android and Fireside's shared code. Kotlin calls one function with a method
//! name and a small JSON object, and gets `{"ok": …}` or `{"err": "…"}` back. Everything here
//! may block (files, network), so Kotlin calls it off the main thread.

mod api;
mod cast;

use std::panic::{AssertUnwindSafe, catch_unwind};

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use serde_json::{Value, json};

/// Runs one method and wraps its answer. Public so tests can use it without Android.
pub fn call(method: &str, args: &str) -> String {
    let args: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    match catch_unwind(AssertUnwindSafe(|| cast::run(method, &args).unwrap_or_else(|| api::run(method, &args)))) {
        Ok(Ok(v)) => json!({ "ok": v }),
        Ok(Err(e)) => json!({ "err": e }),
        Err(_) => json!({ "err": "Something went wrong inside Fireside." }),
    }
    .to_string()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_webhookstudios_fireside_core_Native_call<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    method: JString<'a>,
    args: JString<'a>,
) -> jstring {
    let method: String = env.get_string(&method).map(Into::into).unwrap_or_default();
    let args: String = env.get_string(&args).map(Into::into).unwrap_or_default();
    match env.new_string(call(&method, &args)) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
