// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    // a second copy that only waits to let go of keys if the first one is killed while it presses some
    let args: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    if gacha_core::live::hands::guard(&args) { return ExitCode::SUCCESS; }
    // an AppImage is one file, so the command line (gachamod-cli) is inside it: gachamod.AppImage cli status
    #[cfg(not(windows))]
    if args.get(1).is_some_and(|a| a == "cli") { return gachamod_cli::main_with(args[2..].to_vec()); }
    gachamod_lib::run();
    ExitCode::SUCCESS
}
