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

/// ANSI color codes for REPL output
mod colors {
    pub const RESET: &str = "\x1b[0m";
    pub const RED: &str = "\x1b[31m";
    pub const BLUE: &str = "\x1b[34m";
    pub const CYAN: &str = "\x1b[36m";
    pub const GRAY: &str = "\x1b[90m";
    pub const BOLD: &str = "\x1b[1m";
}

/// Format and print an error in Node.js/Bun style
fn print_error(_cx: &mut JSContext, error_message: &str, filename: &str, line: u32) {
    // Parse error like: new ReferenceError("undefined_var is not defined", "repl.js", 3)
    let message = if let Some(start) = error_message.find('"') {
        if let Some(end) = error_message[start+1..].find('"') {
            &error_message[start+1..start+1+end]
        } else {
            error_message
        }
    } else {
        error_message
    };

    let error_type = if let Some(start) = error_message.find("Error") {
        &error_message[start..start+5]
    } else {
        "Error"
    };

    eprintln!("{}{}[{}]{} {}{}:{}:{} {}",
        colors::BOLD, colors::RED, error_type, colors::RESET,
        colors::GRAY, filename, line, colors::RESET, message
    );
}

/// Run the REPL (Read-Eval-Print Loop)
pub fn run_repl(cx: &mut JSContext, global: HandleObject) {
    println!("{}{}Welcome to sm_runtime{} {}",
        colors::BOLD, colors::CYAN, colors::RESET,
        colors::GRAY);
    println!("Type `exit` or `quit` to stop{}", colors::RESET);
    println!();

    let mut line = String::new();
    let mut line_number = 1;

    loop {
        print!("{}>{} ", colors::BLUE, colors::RESET);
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
            println!("{}Goodbye!{}", colors::GRAY, colors::RESET);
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
            Ok(()) => {
                let result_str = display_value(cx, result.handle());
                // Don't print undefined results
                if result_str != "undefined" {
                    println!("{}{}", colors::GRAY, result_str);
                }
            }
            Err(()) => {
                let error = take_pending_exception(cx);
                print_error(cx, &error, "repl", line_number);
            }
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

/// Run a JavaScript file with colored error output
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
        Err(()) => {
            let error = take_pending_exception(cx);
            print_error(cx, &error, filename, 1);
            Err(error)
        }
    }
}
