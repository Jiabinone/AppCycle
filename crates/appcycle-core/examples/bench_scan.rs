use std::time::Instant;

fn main() {
    let settings = appcycle_core::AppSettings::load();

    let t0 = Instant::now();
    let snap = appcycle_core::scan_local_full(&settings);
    let local_ms = t0.elapsed().as_millis();
    println!(
        "[local_full] apps={} cleanup={} startup={} elapsed={}ms",
        snap.apps.len(),
        snap.cleanup_items.len(),
        snap.startup_items.len(),
        local_ms
    );

    let t1 = Instant::now();
    let (updates, _) =
        appcycle_core::scan_updates_for_apps(snap.apps, settings.check_homebrew_updates);
    let upd_ms = t1.elapsed().as_millis();
    println!("[updates]    count={} elapsed={}ms", updates.len(), upd_ms);
    println!("[total]      elapsed={}ms", local_ms + upd_ms);
}
