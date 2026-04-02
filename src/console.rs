use std::ffi::{c_uint, CString};
use std::io::{self, Write};
use std::ptr::NonNull;

use mozjs::context::{JSContext, RawJSContext};
use mozjs::jsapi::{CallArgs, JS_DefineFunction, JSPROP_ENUMERATE};
use mozjs::jsval::UndefinedValue;
use mozjs::rooted;
use mozjs::rust::HandleObject;
use mozjs::rust::wrappers2::EncodeStringToUTF8;
use mozjs::jsval::JSVal;

/// ANSI color codes for console output
pub mod colors {
    pub const RESET: &str = "\x1b[0m";
    pub const RED: &str = "\x1b[31m";
    pub const YELLOW: &str = "\x1b[33m";
    pub const CYAN: &str = "\x1b[36m";
    pub const GRAY: &str = "\x1b[90m";
}

/// Native print function with color support exposed to JavaScript
unsafe fn print_with_color(cx: *mut RawJSContext, argc: u32, vp: *mut JSVal, color: &str) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(cx).unwrap()) };

    // Print color prefix if it's not empty
    if !color.is_empty() {
        print!("{}", color);
    }

    for i in 0..argc as usize {
        if i > 0 {
            print!(" ");
        }
        let arg = args.get(i as u32);
        let arg_handle = unsafe { mozjs::rust::Handle::from_raw(arg) };
        let js = unsafe { mozjs::rust::ToString(cx.raw_cx(), arg_handle) };
        rooted!(&in(cx) let message_root = js);

        unsafe extern "C" fn print_cb(s: *const std::os::raw::c_char) {
            let cstr = unsafe { std::ffi::CStr::from_ptr(s) };
            let s = cstr.to_string_lossy();
            print!("{}", s);
        }
        unsafe { EncodeStringToUTF8(&mut cx, message_root.handle(), print_cb) };
    }

    // Reset color
    if !color.is_empty() {
        print!("{}", colors::RESET);
    }

    println!();
    io::stdout().flush().ok();

    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn js_print_log(cx: *mut RawJSContext, argc: u32, vp: *mut JSVal) -> bool {
    unsafe { print_with_color(cx, argc, vp, "") }
}

unsafe extern "C" fn js_print_error(cx: *mut RawJSContext, argc: u32, vp: *mut JSVal) -> bool {
    unsafe { print_with_color(cx, argc, vp, colors::RED) }
}

unsafe extern "C" fn js_print_warn(cx: *mut RawJSContext, argc: u32, vp: *mut JSVal) -> bool {
    unsafe { print_with_color(cx, argc, vp, colors::YELLOW) }
}

unsafe extern "C" fn js_print_info(cx: *mut RawJSContext, argc: u32, vp: *mut JSVal) -> bool {
    unsafe { print_with_color(cx, argc, vp, colors::CYAN) }
}

unsafe extern "C" fn js_print_debug(cx: *mut RawJSContext, argc: u32, vp: *mut JSVal) -> bool {
    unsafe { print_with_color(cx, argc, vp, colors::GRAY) }
}

/// Setup the console object on the global object
pub fn setup_console(cx: &mut mozjs::context::JSContext, global_handle: HandleObject) -> bool {
    unsafe {
        // Define native functions on global object first
        let log_name = CString::new("__console_log").unwrap();
        let error_name = CString::new("__console_error").unwrap();
        let warn_name = CString::new("__console_warn").unwrap();
        let info_name = CString::new("__console_info").unwrap();
        let debug_name = CString::new("__console_debug").unwrap();

        if JS_DefineFunction(
            cx.raw_cx(),
            global_handle.into(),
            log_name.as_ptr(),
            Some(js_print_log),
            0,
            JSPROP_ENUMERATE as c_uint,
        ).is_null() {
            return false;
        }

        if JS_DefineFunction(
            cx.raw_cx(),
            global_handle.into(),
            error_name.as_ptr(),
            Some(js_print_error),
            0,
            JSPROP_ENUMERATE as c_uint,
        ).is_null() {
            return false;
        }

        if JS_DefineFunction(
            cx.raw_cx(),
            global_handle.into(),
            warn_name.as_ptr(),
            Some(js_print_warn),
            0,
            JSPROP_ENUMERATE as c_uint,
        ).is_null() {
            return false;
        }

        if JS_DefineFunction(
            cx.raw_cx(),
            global_handle.into(),
            info_name.as_ptr(),
            Some(js_print_info),
            0,
            JSPROP_ENUMERATE as c_uint,
        ).is_null() {
            return false;
        }

        if JS_DefineFunction(
            cx.raw_cx(),
            global_handle.into(),
            debug_name.as_ptr(),
            Some(js_print_debug),
            0,
            JSPROP_ENUMERATE as c_uint,
        ).is_null() {
            return false;
        }

        // Define console object using JavaScript that wraps the native functions
        let console_code = r#"
            var console = {
                log: function() { __console_log.apply(null, arguments); },
                error: function() { __console_error.apply(null, arguments); },
                warn: function() { __console_warn.apply(null, arguments); },
                info: function() { __console_info.apply(null, arguments); },
                debug: function() { __console_debug.apply(null, arguments); }
            };
        "#;

        rooted!(&in(cx) let mut rval = UndefinedValue());
        let filename = CString::new("console.js").unwrap();
        let options = mozjs::rust::CompileOptionsWrapper::new(cx, filename, 1);

        mozjs::rust::evaluate_script(
            cx,
            global_handle.into(),
            console_code,
            rval.handle_mut(),
            options,
        ).is_ok()
    }
}
