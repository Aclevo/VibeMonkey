use mozjs::jsapi::OnNewGlobalHookOption;
use mozjs::rust::{JSEngine, RealmOptions, Runtime};

/// Initialize the JavaScript engine and runtime
pub fn init_engine() -> (JSEngine, Runtime) {
    let engine = JSEngine::init().expect("failed to initialize JS engine");
    let runtime = Runtime::new(engine.handle());
    (engine, runtime)
}
