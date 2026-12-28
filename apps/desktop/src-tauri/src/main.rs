// Without this, Windows opens a console behind the window. Development builds
// keep it to show logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if moogle_workshop_desktop_lib::run_worker_if_requested() {
        return;
    }
    moogle_workshop_desktop_lib::run();
}
