//! Standalone worker used by non-desktop hosts and synthetic process tests.
fn main() {
    if !moogle_lua_runtime::worker::run_if_requested() {
        eprintln!("This helper accepts only the private Lua worker protocol.");
        std::process::exit(2);
    }
}
