mod providers;
mod theme;

fn main() {
    let snap = providers::fetch_all_usage();
    println!(
        "ai-quota-tray (Phase 1 core): Gemini 5H={:?}, WK={:?}, providers={}",
        snap.agy_5h.pct,
        snap.agy_wk.pct,
        snap.providers.len()
    );
}
