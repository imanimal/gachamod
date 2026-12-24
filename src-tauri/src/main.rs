// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // a second copy that only waits to let go of keys if the first one is killed while it presses some
    let args: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    if gacha_core::live::hands::guard(&args) { return; }
    gachamod_lib::run()
}
