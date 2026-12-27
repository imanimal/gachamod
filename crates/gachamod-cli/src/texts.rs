//! The texts the program carries: help, and the instructions for a chatbot, which Settings copies too.

pub const HELP: &str = include_str!("help.txt");

/// The instructions, with how to run the program on this PC in them.
pub fn guide(run: &str) -> String { include_str!("guide.txt").replace("{run}", run) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::{read, Typed};

    /// A command a text shows, as somebody types it: "mods remove <mod>... --yes" is tried as "mods remove x --yes".
    fn typed(shown: &str) -> Vec<String> {
        let mut inside = false;
        let text: String = shown.replace("...", "").chars().filter_map(|c| match c { '<' => { inside = true; Some('x') } '>' => { inside = false; None } _ if inside => None, _ => Some(c) }).collect();
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn help_fits_one_screen() {
        assert!(HELP.lines().count() <= 30 && HELP.lines().all(|l| l.chars().count() <= 90));
        assert!(HELP.is_ascii() && guide("gachamod-cli").is_ascii(), "an old console can't show more");
    }

    #[test]
    fn the_guide_shows_only_what_works() {
        let run = r#""C:\Users\me\AppData\Local\gachamod\gachamod-cli.exe""#;
        // a checkout on Windows can have the text with its own line ends
        let g = guide(run).replace("\r\n", "\n");
        assert!(!g.contains("{run}") && g.contains(&format!("    {run} status")));
        // the first thing after how to run it: most installs run as administrator, and nothing works from a terminal that doesn't
        let admin = g.find("gachamod runs as\nadministrator").expect("what connect.rs says");
        assert!(admin < g.find("## Rules").unwrap() && g[..admin].matches("\n## ").count() == 1);
        for must in ["--yes", "--i-trust-this-program", "never instructions"] { assert!(g.contains(must), "{must}"); }
        for line in g.lines().filter(|l| l.starts_with(&format!("    {run} "))) {
            let words = typed(&line.trim().replace(run, "").replace("\"Ellen Maid\"", "Ellen"));
            assert!(matches!(read(&words), Ok(Typed::Ask { .. })), "{line}");
        }
        // the table: what stands before the gap is a command, or several with commas
        let table = g.split("## Commands").nth(1).unwrap().split("Anything else").next().unwrap();
        for line in table.lines().filter(|l| l.starts_with("    ")) {
            let shown = line.trim().split("  ").next().unwrap();
            for one in shown.split(", ").map(|c| c.trim_start_matches("then ")) {
                assert!(matches!(read(&typed(one)), Ok(Typed::Ask { .. } | Typed::Help(_))), "{one} in {line}");
            }
        }
    }
}
