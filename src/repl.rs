use std::ffi::CString;
use std::io::{self, Write};
use std::ptr::{self, NonNull};

use mozjs::jsval::UndefinedValue;
use mozjs::rooted;
use mozjs::rust::evaluate_script;
use mozjs::rust::wrappers2::{
    JS_ClearPendingException, JS_GetPendingException, JS_ValueToSource,
};
use mozjs::rust::{CompileOptionsWrapper, HandleObject, HandleValue};
use mozjs::context::JSContext;

/// Run the REPL (Read-Eval-Print Loop)
pub fn run_repl(cx: &mut JSContext, global: HandleObject) {
    println!("JavaScript console ready. Type `exit` or `quit` to stop.");

    let mut line = String::new();
    let mut line_number = 1;

    loop {
        print!("js> ");
        io::stdout().flush().expect("failed to flush stdout");

        line.clear();
        let bytes_read = io::stdin()
            .read_line(&mut line)
            .expect("failed to read from stdin");

        if bytes_read == 0 {
            break;
        }

        let source = line.trim();
        if source.is_empty() {
            continue;
        }
        if matches!(source, "exit" | "quit") {
            break;
        }

        rooted!(&in(cx) let mut result = UndefinedValue());

        let filename = c"repl.js".to_owned();
        let compile_options = CompileOptionsWrapper::new(cx, filename, line_number);

        match evaluate_script(
            cx,
            global.into(),
            source,
            result.handle_mut(),
            compile_options,
        ) {
            Ok(()) => println!("{}", display_value(cx, result.handle())),
            Err(()) => println!(
                "JavaScript execution failed: {}",
                take_pending_exception(cx)
            ),
        }

        line_number += 1;
    }
}

/// Display a JavaScript value as a string
pub fn display_value(cx: &mut JSContext, value: HandleValue) -> String {
    rooted!(&in(cx) let mut js_string: *mut mozjs::jsapi::JSString = ptr::null_mut());

    unsafe {
        js_string.set(JS_ValueToSource(cx, value));
        let Some(js_string) = NonNull::new(js_string.get()) else {
            return "<unprintable value>".to_string();
        };

        mozjs::conversions::jsstr_to_string(cx.raw_cx(), js_string)
    }
}

/// Get and clear the pending exception message
pub fn take_pending_exception(cx: &mut JSContext) -> String {
    rooted!(&in(cx) let mut exception = UndefinedValue());

    if !unsafe { JS_GetPendingException(cx, exception.handle_mut()) } {
        return "unknown JavaScript exception".to_string();
    }

    let message = display_value(cx, exception.handle());
    unsafe { JS_ClearPendingException(cx) };
    message
}

/// Run a JavaScript file
pub fn run_file(cx: &mut JSContext, global: HandleObject, filename: &str) -> Result<(), String> {
    let source = std::fs::read_to_string(filename)
        .map_err(|e| format!("Failed to read file '{}': {}", filename, e))?;

    rooted!(&in(cx) let mut result = UndefinedValue());

    let c_filename = CString::new(filename).unwrap();
    let compile_options = CompileOptionsWrapper::new(cx, c_filename, 1);

    match evaluate_script(
        cx,
        global.into(),
        &source,
        result.handle_mut(),
        compile_options,
    ) {
        Ok(()) => Ok(()),
        Err(()) => Err(take_pending_exception(cx)),
    }
}
