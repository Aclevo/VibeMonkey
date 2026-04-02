mod console;
mod module;
mod repl;
mod runtime;

use std::env;
use std::ptr;

use mozjs::jsapi::OnNewGlobalHookOption;
use mozjs::realm::AutoRealm;
use mozjs::rooted;
use mozjs::rust::wrappers2::{InitRealmStandardClasses, JS_NewGlobalObject};
use mozjs::rust::{JSEngine, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS};

fn main() {
    let args: Vec<String> = env::args().collect();

    let (_engine, mut runtime) = {
        let engine = JSEngine::init().expect("failed to initialize JS engine");
        let runtime = Runtime::new(engine.handle());
        (engine, runtime)
    };

    // Setup global object and realm
    let cx = runtime.cx();
    let options = RealmOptions::default();

    rooted!(&in(cx) let global = unsafe {
        JS_NewGlobalObject(
            cx,
            &SIMPLE_GLOBAL_CLASS,
            ptr::null_mut(),
            OnNewGlobalHookOption::FireOnNewGlobalHook,
            &*options,
        )
    });

    let mut realm = AutoRealm::new_from_handle(cx, global.handle());
    assert!(unsafe { InitRealmStandardClasses(&mut realm) });

    let (global_handle, mut realm) = realm.global_and_reborrow();
    let cx = &mut realm;

    // Setup console object with log/error methods
    assert!(console::setup_console(cx, global_handle));

    // Setup runtime APIs (process, Date, etc.)
    assert!(runtime::setup_runtime(cx, global_handle));

    // Setup module system (require)
    assert!(module::setup_module_system(cx, global_handle));

    if args.len() > 1 {
        // Run JavaScript file
        let filename = &args[1];
        match repl::run_file(cx, global_handle, filename) {
            Ok(()) => {}
            Err(_) => std::process::exit(1),
        }
    } else {
        // Run REPL
        repl::run_repl(cx, global_handle);
    }
}
