use std::ffi::{c_uint, CString};

use mozjs::context::{JSContext, RawJSContext};
use mozjs::jsapi::{CallArgs, JS_DefineFunction, JSPROP_ENUMERATE};
use mozjs::jsval::{DoubleValue, JSVal, UndefinedValue};
use mozjs::rooted;
use mozjs::rust::HandleObject;

use crate::console::colors;

/// Get the current timestamp in milliseconds (like Date.now())
unsafe extern "C" fn date_now(_cx: *mut RawJSContext, argc: u32, vp: *mut JSVal) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as f64;

    args.rval().set(DoubleValue(timestamp));
    true
}

/// process.exit implementation
unsafe extern "C" fn process_exit(_cx: *mut RawJSContext, argc: u32, vp: *mut JSVal) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };

    let code = if argc >= 1 {
        args.get(0).to_int32()
    } else {
        0
    };

    eprintln!("{}[process.exit]{} Exiting with code {}",
        colors::YELLOW, colors::RESET, code);

    std::process::exit(code);
}

/// Setup runtime APIs on the global object
pub fn setup_runtime(cx: &mut JSContext, global_handle: HandleObject) -> bool {
    unsafe {
        // Define Date.now using JavaScript wrapper
        let date_now_name = CString::new("__date_now").unwrap();
        if JS_DefineFunction(
            cx.raw_cx(),
            global_handle.into(),
            date_now_name.as_ptr(),
            Some(date_now),
            0,
            JSPROP_ENUMERATE as c_uint,
        ).is_null() {
            return false;
        }

        // Define process.exit
        let process_exit_name = CString::new("__process_exit").unwrap();
        if JS_DefineFunction(
            cx.raw_cx(),
            global_handle.into(),
            process_exit_name.as_ptr(),
            Some(process_exit),
            1,
            JSPROP_ENUMERATE as c_uint,
        ).is_null() {
            return false;
        }

        // Define Date object with now method using JavaScript
        let date_code = r#"
            var Date = {
                now: function() { return __date_now(); }
            };
        "#;

        rooted!(&in(cx) let mut rval = UndefinedValue());
        let filename = CString::new("date.js").unwrap();
        let options = mozjs::rust::CompileOptionsWrapper::new(cx, filename, 1);

        if mozjs::rust::evaluate_script(
            cx,
            global_handle.into(),
            date_code,
            rval.handle_mut(),
            options,
        ).is_err() {
            return false;
        }

        // Define process object using JavaScript
        let platform = std::env::consts::OS;
        let arch = std::env::consts::ARCH;

        // Build env object
        let mut env_entries = String::new();
        for (key, value) in std::env::vars().take(20) {
            // Skip keys with special characters that would break JS syntax
            if !key.chars().all(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            // Escape special characters in value
            let escaped_value = value.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
            env_entries.push_str(&format!("\"{}\": \"{}\", ", key, escaped_value));
        }

        let process_code = format!(
            r#"
            var process = {{
                version: "v1.0.0-sm_runtime",
                platform: "{}",
                arch: "{}",
                env: {{ {} }},
                exit: function(code) {{ __process_exit(code); }},
                cwd: function() {{ return "{}"; }}
            }};
            "#,
            platform,
            arch,
            env_entries,
            std::env::current_dir().unwrap_or_default().display()
        );

        rooted!(&in(cx) let mut rval2 = UndefinedValue());
        let filename2 = CString::new("process.js").unwrap();
        let options2 = mozjs::rust::CompileOptionsWrapper::new(cx, filename2, 1);

        mozjs::rust::evaluate_script(
            cx,
            global_handle.into(),
            &process_code,
            rval2.handle_mut(),
            options2,
        ).is_ok()
    }
}
