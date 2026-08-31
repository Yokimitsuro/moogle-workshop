fn main() {
    if moogle_workshop_desktop_lib::run_worker_if_requested() {
        return;
    }
    moogle_workshop_desktop_lib::run();
}
