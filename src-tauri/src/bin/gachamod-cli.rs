//! gachamod-cli.exe: gachamod's command line (crates/gachamod-cli). It's a second program of the app's own package, so
//! every build, installer and update of gachamod has it, next to gachamod.exe.
fn main() -> std::process::ExitCode { gachamod_cli::main() }
