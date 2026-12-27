//! The skin menu the game draws by itself (docs/ingame.md, "The menu the game draws"). It needs nothing but
//! 3DMigoto, so it also shows in exclusive fullscreen, where gachamod's own window can't.
//!
//! gachamod writes three kinds of file next to live.ini: `menu.hlsl` (a shader that draws one rectangle),
//! `menu<group>.dds` (one picture per character: a header and a row per skin, text already drawn) and `menu.dds`
//! (the footer and the small marks). The sections added to live.ini keep the menu's state in variables, move it with
//! keys, a controller or the mouse, and draw the rectangles each frame while it is open. Picking a row sets the
//! group's number, the same number the gates in the mod inis read, so the skin changes in that frame.
//!
//! With two or more profiles the list of characters ends with a Profiles row, which opens `menuprofiles.dds`: the
//! game's profiles with the one in use checked. Showing one switches the live skins in that frame and counts the pick
//! in saved values, which the app reads to switch the rest (live.rs `follow_game`).
//!
//! Each game gets pictures drawn after its own menus (`Look`): every shape is drawn here in code and the text uses
//! Windows' own fonts. A page's picture holds every row twice: on the left as it shows, on the right as the picked
//! row, which live.ini draws over the left one where the keys or the mouse are.
//!
//! The key list the game draws (keylist.rs) rides on the same window size and shader: `menuk<group>_<slot>.dds` is one
//! picture per live skin with its keys, drawn in the top right corner while that skin's character is on screen.
//!
//! Every size is in menu pixels: the pictures are made for the screen's height, and the shader scales them when the
//! game's window is another size. Owner: INGAME area.

use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f32::consts::{FRAC_1_SQRT_2, PI};
use std::path::Path;

mod pad;

/// Bump when the pictures or the ini change shape, so files made by an older version are made again.
const VERSION: u32 = 14;

const NL: &str = "\r\n";
/// The number the app sends with no group to hear who is on screen: for the next `TELL_SECS` the game saves it as it
/// changes. The app says it again while its menu is open.
pub(crate) const TELL: u32 = 3;
pub(crate) const TELL_SECS: u32 = 15;
/// How often the game saves who is on screen when nobody asks, in seconds: as often as the loaders save anything as
/// they ship. Each save writes every saved value of every mod, 7 ms in a frame of the game with a big library, so it
/// is worth one when the menu opens and not at every swap of characters.
const TELL_IDLE: u32 = 60;

/// Which game's menus the pictures are drawn after. Community games get the plain one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look { Plain, Zzz, Genshin, StarRail, Wuwa, Hi3, Endfield }

impl Look {
    pub fn of(game: &str) -> Self {
        match game {
            "zzz" => Look::Zzz,
            "gi" => Look::Genshin,
            "hsr" => Look::StarRail,
            "ww" => Look::Wuwa,
            "hi3" => Look::Hi3,
            "ef" => Look::Endfield,
            _ => Look::Plain,
        }
    }
}

/// The words in the pictures. The translations are the window's, so it saves these in the app's language (setting
/// `menu.words`, screens/ingame/menuWords.ts). English until it has.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Words {
    pub none: String,
    pub gone: String,
    pub characters: String,
    pub profiles: String,
    // what the keys in a footer do
    pub choose: String,
    pub show: String,
    pub open: String,
    pub switch: String,
    pub back: String,
    pub close: String,
    pub hide_keys: String,
    pub hide_this: String,
    // the key list. `{n}` is the count
    pub hold: String,
    pub options: String,
    pub more_keys: String,
    pub no_keys: String,
}

impl Default for Words {
    fn default() -> Self {
        Words {
            none: "No skin".into(), gone: "A mod that's gone".into(), characters: "Characters".into(), profiles: "Profiles".into(),
            choose: "choose".into(), show: "show".into(), open: "open".into(), switch: "switch".into(), back: "characters".into(),
            close: "close".into(), hide_keys: "hide keys".into(), hide_this: "hide this".into(), hold: "Hold".into(),
            options: "{n} options".into(), more_keys: "{n} more keys".into(), no_keys: "No mod keys for the characters on screen".into(),
        }
    }
}

impl Words {
    pub fn saved(db: &crate::db::Db) -> Self {
        db.setting("menu.words").ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
}

/// Sizes in menu pixels, for a screen `gen_h` pixels high and a game's look (the numbers at 1080 are in `with_look`),
/// and the words the pictures say.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Layout {
    pub gen_h: u32,
    pub look: Look,
    pub words: Words,
    /// A controller's buttons are PlayStation's (`menu.pad`, src/lib/pad.ts).
    pub ps: bool,
    pub w: u32,
    pub head: u32,
    pub row: u32,
    pub thumb: u32,
    pub pad: u32,
    pub foot: u32,
    /// The arrows on the list's top and bottom edges: width and height of one.
    pub arw: u32,
    pub arh: u32,
    /// The check on the row that is showing: its size, and its left edge from the menu's left.
    pub chk: u32,
    pub chk_x: u32,
    /// Gap between the screen's left edge and the menu.
    pub x0: u32,
    /// Rows shown at once.
    pub vis: u32,
    /// How much of the header's bottom and the footer's top is drawn as the list's own background, so the gap above
    /// the first row and under the last is the gap between two rows. 0 where rows have no gaps.
    pub gut: u32,
    /// How round the corners of the list's background are. The rows scroll under them, so they are two strips of
    /// their own in `menu.dds` that live.ini lays over the first and the last row in view. 0: square, no strips.
    pub round: u32,
    /// The scroll bar along the list's right side: its left edge from the menu's left, its width, how far its ends
    /// sit inside the list, and whether its ends are round.
    pub bar_x: u32,
    pub bar_w: u32,
    pub bar_in: u32,
    pub bar_round: bool,
    /// How much further from the right the rows' art ends on a list long enough to have the bar.
    pub room: u32,
}

impl Layout {
    /// The layout of `game`'s look on a screen `screen_h` pixels high.
    pub fn for_game(screen_h: u32, game: &str) -> Self { Self::with_look(screen_h, Look::of(game)) }
    /// The plain look, for tests that don't care which.
    #[cfg(test)]
    pub fn new(screen_h: u32) -> Self { Self::with_look(screen_h, Look::Plain) }
    fn with_look(screen_h: u32, look: Look) -> Self {
        let gen_h = screen_h.clamp(720, 2160);
        let s = |v: u32| ((v * gen_h) as f32 / 1080.0).round() as u32;
        // at 1080: width, header, row, picture, left padding, footer, check, the check's gap to the right edge, the
        // list's margin inside the header and the footer, how round the list's corners are
        let (w, head, row, thumb, pad, foot, chk, chk_r, gut, round) = match look {
            Look::Plain => (440, 60, 68, 50, 16, 42, 24, 20, 0, 0),
            // a pill sits 3 inside its row, the well 6 inside the pills' sides: 6 between pills and all round them
            Look::Zzz => (460, 75, 62, 46, 20, 49, 26, 30, 3, 22),
            Look::Genshin => (450, 68, 66, 48, 17, 46, 24, 28, 0, 0),
            Look::StarRail => (450, 64, 66, 48, 16, 44, 24, 22, 0, 0),
            Look::Wuwa => (440, 64, 64, 46, 18, 44, 22, 22, 0, 0),
            Look::Hi3 => (450, 66, 66, 48, 18, 44, 24, 22, 0, 0),
            Look::Endfield => (450, 64, 66, 48, 22, 44, 24, 22, 0, 0),
        };
        // the scroll bar at 1080: width, its gap to the menu's right edge, how much the rows' art moves in for it, how
        // far its ends sit inside the list, round ends. Each keeps 4 to 6 between the bar and the rows' art
        let (bar_w, bar_r, room, bar_in, bar_round) = match look {
            Look::Plain => (5, 7, 10, 6, true),
            // as far from the frame as the pills are, and the same 6 from the pills
            Look::Zzz => (8, 15, 14, 3, true),
            Look::Genshin => (4, 12, 9, 6, true),
            Look::StarRail => (4, 6, 6, 4, true),
            Look::Wuwa => (3, 6, 6, 4, false),
            Look::Hi3 => (4, 6, 8, 4, false),
            Look::Endfield => (4, 6, 8, 4, false),
        };
        let w = s(w);
        let bar_w = s(bar_w).max(2);
        Layout {
            gen_h, look, words: Words::default(), ps: false, w, head: s(head), row: s(row), thumb: s(thumb), pad: s(pad), foot: s(foot), arw: s(52), arh: s(18), chk: s(chk),
            chk_x: w - s(chk_r) - s(chk), x0: s(40), vis: 8, gut: s(gut), round: s(round),
            bar_x: w - s(bar_r) - bar_w, bar_w, bar_in: s(bar_in), bar_round, room: s(room),
        }
    }
    fn s(&self, v: u32) -> u32 { ((v * self.gen_h) as f32 / 1080.0).round() as u32 }
    /// A drawing size given at 1080.
    fn f(&self, v: f32) -> f32 { v * self.gen_h as f32 / 1080.0 }
    /// Where a row's name starts.
    fn text_x(&self) -> u32 { self.pad + self.thumb + self.s(12) }
    /// Left edges in the middle strip of `menu.dds`: the up and down arrows, the same under the mouse, the check and
    /// the check on the picked row, then the round ends of the scroll bar's track (top, bottom) and thumb.
    fn arrow_u(&self, down: bool, hover: bool) -> u32 { self.arw * (down as u32 + 2 * hover as u32) }
    fn chk_u(&self, on_pick: bool) -> u32 { 4 * self.arw + on_pick as u32 * self.chk }
    fn cap_u(&self, thumb: bool, bottom: bool) -> u32 { 4 * self.arw + 2 * self.chk + self.bar_w * (bottom as u32 + 2 * thumb as u32) }
    /// How high a round end of the scroll bar is; 0 for square ends.
    fn cap_h(&self) -> u32 { if self.bar_round { self.bar_w.div_ceil(2) } else { 0 } }
    /// The scroll bar's track length. The bar only shows on a full list, so it is always this long.
    fn track(&self) -> u32 { self.vis * self.row - 2 * self.bar_in }
    /// The shortest the thumb gets on a very long list.
    fn thumb_min(&self) -> u32 { self.s(28).max(2 * self.cap_h() + 2) }
    /// How far the arrows reach past the list's top and bottom edges, into the header and the footer.
    fn arrow_out(&self) -> u32 { self.s(6) }
    /// The arrows' top edges from the menu's top: the up arrow's, and the down arrow's less `$vis` rows.
    fn arrow_y(&self) -> (u32, u32) {
        (self.head - self.gut - self.arrow_out(), self.head + self.gut + self.arrow_out() - self.arh)
    }
    /// The arrows' left edge from the menu's left: centred.
    fn arrow_x(&self) -> u32 { (self.w - self.arw) / 2 }
}

/// One character's page: its group number and the slot of each row after "No skin".
pub(crate) struct IniPage { pub n: u32, pub slots: Vec<u32> }

/// One profile on the Profiles page, in the order the app lists them: its id, whether it is the one in use as live.ini
/// is written, and what each live group shows in it (group, slot; 0 for none of its mods). The page is there with two
/// profiles or more.
pub(crate) struct IniProfile { pub id: i64, pub active: bool, pub picks: Vec<(u32, u32)> }

/// The Profiles page in `$pg` (the open page by group, kept across loads): never a group's number, as groups stay
/// under 1024 (`live::MAX_GROUPS`).
const PROFILE_PAGE: u32 = 1024;
/// The group number the app keys in to mark the profile in use on the Profiles page (`$prof`, `live.rs`): one no
/// real group has.
pub(crate) const PROFILE_MARK: u32 = 1023;
/// The section with each profile's skins. live.ini gets it again as profiles change without asking for a reload
/// (`steady`).
const PICKS: &str = "CommandListMenuProfilePicks";

/// The group number with which the app has the game show a whole profile, as live.ini lists it (`PICKS`), in one frame,
/// in a live.ini whose lists have no number (before 2026-12-23).
pub(crate) const PROFILE_ALL: u32 = 1022;

/// The groups that say it since: above every character's (`live::MAX_GROUPS`) and below the two special ones.
const FIRST_LIST: u32 = 601;
const LISTS: u32 = 420;

/// The lists of a live.ini: what each profile shows of every group. Every other content gets another number, which the
/// game saves (`$list`), so the app knows which lists it has however often live.ini was written since. The group that
/// shows a whole profile goes by the number too: a message meant for other lists than the game's does nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Lists {
    pub number: u32,
    /// By profile, then by group.
    pub of: std::collections::HashMap<u32, std::collections::HashMap<u32, u32>>,
}

impl Lists {
    /// The group that has the game show one of these profiles.
    pub fn group(&self) -> u32 { if self.number == 0 { PROFILE_ALL } else { FIRST_LIST + self.number % LISTS } }
}

/// The saved value that says which lists the game has loaded.
pub(crate) const LIST: &str = "gachamod\\live\\list";

/// A live.ini with its lists numbered.
pub(crate) fn numbered(text: &str, number: u32) -> String {
    let group = Lists { number, ..Default::default() }.group();
    let head = "[Constants]\r\n";
    text.replacen(&whole_profile(PROFILE_ALL), &whole_profile(group), 1)
        .replacen(head, &format!("{head}; which profiles are listed below: the app asks for them by this number\r\nglobal persist $list = 0\r\npost $list = {number}\r\n"), 1)
}

/// What the game does for the group that shows a whole profile (in live.rs `live_ini`, where the app's numbers arrive as
/// `$cg` and `$cv`).
pub(crate) fn whole_profile(group: u32) -> String {
    let mut o = Out::default();
    o.l(format!("; group {group} shows a whole profile: every character's skin at once"));
    o.l(format!("if $cg == {group}"));
    o.l("  $pp = $cv");
    o.l(format!("  run = {PICKS}"));
    o.l("  $prof = $cv");
    o.l("endif");
    o.0
}

/// The profiles a live.ini lists. None for one that can't show a whole profile (an older one, or with the drawn menu off).
pub(crate) fn listed_profiles(text: &str) -> Lists {
    let number = text.lines().find_map(|l| l.trim().strip_prefix("post $list = ")?.parse::<u32>().ok()).unwrap_or(0);
    let group = Lists { number, ..Default::default() }.group();
    if !text.lines().any(|l| l.trim() == format!("if $cg == {group}")) { return Lists::default(); }
    Lists { number, of: profiles_in(text) }
}

fn profiles_in(text: &str) -> std::collections::HashMap<u32, std::collections::HashMap<u32, u32>> {
    let mut out: std::collections::HashMap<u32, std::collections::HashMap<u32, u32>> = std::collections::HashMap::new();
    let head = format!("[{PICKS}]");
    let mut at = None;
    for l in text.lines().map(str::trim).skip_while(|l| *l != head).skip(1).take_while(|l| !l.starts_with('[')) {
        if let Some(id) = l.strip_prefix("if $pp == ") { at = id.trim().parse::<u32>().ok(); if let Some(id) = at { out.entry(id).or_default(); } continue; }
        let (Some(id), Some((g, slot))) = (at, l.strip_prefix("$g").and_then(|r| r.split_once('='))) else { continue };
        if let (Ok(g), Ok(slot)) = (g.trim().parse(), slot.trim().parse()) { out.entry(id).or_default().insert(g, slot); }
    }
    out
}

pub(crate) fn has_profiles(profiles: &[IniProfile]) -> bool { profiles.len() > 1 }

/// live.ini without what follows the profiles as they change (`$prof`, the one in use, and each profile's skins): they
/// go in without a reload (the app keys in the profile in use and any skin the game shows wrong), so a change to them
/// alone doesn't ask for one (live.rs `write_live_ini`). `drawn`: the game draws the menu for this player. Where the
/// window over the game is the menu, what only the drawn one uses (a profile more, another name) waits for the next load.
pub(crate) fn steady(text: &str, drawn: bool) -> String {
    const MENU_ONLY: [&str; 4] = ["[CommandListMenu", "[KeyMenu", "[ResourceMenu", "[CustomShaderMenu"];
    let (mut skip, mut whole) = (false, false);
    let mut out: Vec<&str> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') { skip = t.strip_prefix('[').and_then(|r| r.strip_suffix(']')) == Some(PICKS) || !drawn && MENU_ONLY.iter().any(|m| t.starts_with(m)); }
        if skip || t.starts_with("global $prof = ") || t.starts_with("post $list = ") { continue; }
        // (the group that shows a whole profile goes by the number)
        if t.starts_with("; group ") && t.ends_with("shows a whole profile: every character's skin at once") { whole = true; continue; }
        if std::mem::take(&mut whole) && t.starts_with("if $cg == ") { continue; }
        out.push(line);
    }
    out.join("\n")
}

/// Sizes of the key list's pictures in menu pixels, from the menu's layout (the numbers at 1080 are in `of`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KeyLayout {
    pub w: u32,
    pub head: u32,
    pub row: u32,
    pub foot: u32,
    pub pad: u32,
    /// Width of the key column and of the note column.
    pub key_w: u32,
    pub note_w: u32,
    /// Gap between the screen's top and right edges and the list, and between two sheets.
    pub margin: u32,
    pub gap: u32,
}

/// Rows a sheet shows at most. A longer list shows one less and a last row with how many more there are.
const KEY_ROWS: usize = 14;

impl KeyLayout {
    pub fn of(l: &Layout) -> Self {
        KeyLayout { w: l.s(400), head: l.s(44), row: l.s(30), foot: l.s(30), pad: l.s(14), key_w: l.s(118), note_w: l.s(84), margin: l.s(40), gap: l.s(12) }
    }
    /// The height of a sheet with `rows` keys.
    pub fn sheet_h(&self, rows: usize) -> u32 { self.head + self.row * rows.min(KEY_ROWS) as u32 + self.foot }
    /// The height of the picture that says no character on screen has keys.
    pub fn none_h(&self) -> u32 { self.head + self.foot }
}

/// One key sheet as live.ini draws it: a live skin (group and slot) and the height of its picture.
pub(crate) struct IniSheet { pub n: u32, pub slot: u32, pub h: u32 }

/// The key list the game draws. `sheets` is never empty (no sheet, no key list). `key` is the key list key as a
/// 3DMigoto binding when the game binds it itself; `menu`: the keys that show it from the skin menu (Y on a
/// controller until the player picks others).
pub(crate) struct KeyListIni { pub sheets: Vec<IniSheet>, pub key: Option<String>, pub menu: Vec<String> }

/// What a control in the drawn menu's footer does when it's clicked: its number in `$zone` and the list it runs, the
/// one its keys run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does { Up = 8, Down = 9, Show = 10, Back = 11, Close = 12 }

impl Does {
    const ALL: [Does; 5] = [Does::Up, Does::Down, Does::Show, Does::Back, Does::Close];
    fn run(self) -> &'static str {
        match self { Does::Up => "CommandListMenuUp", Does::Down => "CommandListMenuDown", Does::Show => "CommandListMenuShow", Does::Back => "CommandListMenuList", Does::Close => "CommandListMenuToggle" }
    }
}

/// The menu's keys as 3DMigoto bindings ("no_modifiers VK_F7", "VK_UP", "XB_A"), any number for each thing a key
/// does. `open` is empty when the app holds the key and opens the menu itself. The player picks them
/// (`live::MENU_BINDS` has the ones a menu starts with).
/// `hints`: the names its footer shows them by, each of which is a button too.
pub(crate) struct Keys { pub open: Vec<String>, pub up: Vec<String>, pub down: Vec<String>, pub show: Vec<String>, pub back: Vec<String>, pub close: Vec<String>, pub hints: HintKeys }

#[derive(Default)]
struct Out(String);
impl Out {
    fn l(&mut self, s: impl AsRef<str>) { self.0.push_str(s.as_ref()); self.0.push_str(NL); }
    fn section(&mut self, name: &str) { self.l(""); self.l(format!("[{name}]")); }
    /// A piece of the bound picture at (x, y), `w` by `h`, taken from (u, v).
    fn quad(&mut self, x: impl AsRef<str>, y: impl AsRef<str>, w: impl AsRef<str>, h: impl AsRef<str>, u: impl AsRef<str>, v: impl AsRef<str>) {
        self.l(format!("$qx = {}", x.as_ref()));
        self.l(format!("$qy = {}", y.as_ref()));
        self.l(format!("$qw = {}", w.as_ref()));
        self.l(format!("$qh = {}", h.as_ref()));
        self.l(format!("$qu = {}", u.as_ref()));
        self.l(format!("$qv = {}", v.as_ref()));
        self.l("$qflat = 0");
        self.l("$qa = 1");
        self.l("run = CustomShaderMenuQuad");
    }
    /// A rectangle of one colour at (x, y), `w` by `h`, with `a` cover.
    fn flat(&mut self, x: impl AsRef<str>, y: impl AsRef<str>, w: impl AsRef<str>, h: impl AsRef<str>, rgb: Rgb, a: f32) {
        self.l(format!("$qx = {}", x.as_ref()));
        self.l(format!("$qy = {}", y.as_ref()));
        self.l(format!("$qw = {}", w.as_ref()));
        self.l(format!("$qh = {}", h.as_ref()));
        self.l("$qflat = 1");
        self.l(format!("$qa = {a:.3}"));
        for (v, c) in ["qr", "qg", "qb"].iter().zip(rgb) { self.l(format!("${v} = {:.3}", c as f32 / 255.0)); }
        self.l("run = CustomShaderMenuQuad");
    }
}

const VARS: &[&str] = &["pad", "char", "here", "fv", "sel", "top", "rows", "vis", "act", "zone", "hover", "lx", "ly", "mx", "my", "ww", "wh",
    "k", "y0", "cx", "th", "ty", "qx", "qy", "qw", "qh", "qu", "qv", "qflat", "qa", "qr", "qg", "qb", "seen", "at", "who", "hx", "hw"];
/// The IniParams the shader reads. Other mods may use them too, so the menu puts back what was there.
const SLOTS: [u32; 4] = [86, 87, 88, 89];
const XYZW: [char; 4] = ['x', 'y', 'z', 'w'];
/// Frames a character has to stay out of view before `$o<group>` says it left: about half a second at 60 fps.
pub(crate) const HOLD: u32 = 30;
/// Frames a character has to be drawn before `$o<group>` says it is on screen: a fifth of a second at 60 fps, so the
/// menu knows who was just switched in.
pub(crate) const HOLD_ON: u32 = 12;

/// The lines for live.ini's [Constants]. `$open`, the on-screen flags, `$o<group>` and `$last` are always there: the
/// gated mod inis read them, and the app reads `$o<group>` and `$last` from the saved values, whether the menu is on
/// or not. `key_list`: the key list's own variables too.
///
/// With the menu on, `$open` and `$pg` (the open page, by its group; 0 for the list of characters) are kept across
/// loads, so a reload (a profile switch, F10) opens the menu again on the page it was on (`$warm`, in [Present]).
/// With it off `$open` is not kept: the gated mods' keys wait while it is 1.
///
/// With the Profiles page, `$prof` is the profile in use: live.ini's value at each load, the app's keys while the game
/// runs (`PROFILE_MARK`) and the page's own pick. A pick there also sets `$pp` to the profile and counts up `$pn`, both
/// kept, so the app reads the switch from the game's saved values.
pub(crate) fn constants(pages: &[IniPage], on: bool, key_list: bool, profiles: &[IniProfile]) -> String {
    let mut o = Out::default();
    o.l(if on { "global persist $open = 0" } else { "global $open = 0" });
    // the group that came on screen last, kept across loads: the character played last. $ls is now, $last is saved
    o.l("global persist $last = 0");
    o.l("global $ls = 0");
    // how often the app asked who is on screen: it sees by this number that the saved answer is newer than its question
    o.l("global persist $told = 0");
    // the group a message named and its Clear held down (live.rs `live_ini`)
    o.l("global $cg = 0");
    o.l("global $chold = 0");
    o.l("global $till = 0");
    o.l("global $next = 0");
    o.l("global $near = 0");
    for p in pages {
        o.l(format!("global $s{} = 0", p.n));
        o.l(format!("global $q{} = 0", p.n));
        o.l(format!("global $v{} = 0", p.n));
        o.l(format!("global persist $o{} = 0", p.n));
        o.l(format!("global $h{} = 0", p.n));
    }
    // what the last run saved says nothing about who is on screen now: after the saved values load, everyone starts
    // out of view, and the next save writes that over them
    for p in pages { o.l(format!("post $o{} = 0", p.n)); }
    o.l("post $ls = $last");
    if on {
        o.l("global persist $pg = 0");
        o.l("global $warm = 0");
        for v in VARS { o.l(format!("global ${v} = 0")); }
        if pages.len() > 1 || has_profiles(profiles) {
            // who was on screen as the menu opened, and each character's place on the list of characters
            for p in pages {
                o.l(format!("global $m{} = 0", p.n));
                o.l(format!("global $p{} = 0", p.n));
            }
        }
        for i in 0..16 { o.l(format!("global $b{i} = 0")); }
        if key_list {
            for v in ["keys", "kx", "ky", "kh", "kmx", "kmy", "kz"] { o.l(format!("global ${v} = 0")); }
        }
        if has_profiles(profiles) {
            o.l(format!("global $prof = {}", profiles.iter().find(|p| p.active).map_or(0, |p| p.id)));
            o.l("global persist $pn = 0");
            o.l("global persist $pp = 0");
        }
        // how often the player picked something for each character here: the app takes a pick over only when this moved
        for p in pages { o.l(format!("global persist $pick{} = 0", p.n)); }
    }
    o.0
}

/// A character whose model gachamod watches for itself (live/who.rs): with a page in the menu, their group; the others by
/// their number.
pub(crate) struct Watch<'a> { pub page: Option<u32>, pub n: u32, pub name: &'a str, pub hashes: &'a [String], pub counts: &'a HashMap<String, u32> }

/// How many characters without a page the game can name at once. A team is three or four, a story scene can have more.
pub(crate) const OTHERS: usize = 8;

/// The variables of `watch_sections`. `$t<n>`: when character n was last drawn. `$w1` to `$w8`: the numbers of the ones
/// on screen, which the app reads.
pub(crate) fn watch_constants(watch: &[Watch]) -> String {
    let mut o = Out::default();
    for i in 1..=OTHERS { o.l(format!("global persist $w{i} = 0")); o.l(format!("global $y{i} = 0")); }
    o.l("global $yn = 0");
    o.l("global $yk = 0");
    o.l("global $ynext = 0");
    for w in watch.iter().filter(|w| w.page.is_none()) { o.l(format!("global $t{} = -10", w.n)); }
    for i in 1..=OTHERS { o.l(format!("post $w{i} = 0")); }
    o.0
}

/// Watches for every character's own model, with a mod or without. Each section only notes that something was drawn, and
/// runs only then: a character who isn't there costs the game nothing. Characters without a page get no work per frame
/// at all; who of them was drawn in the last half second is looked up four times a second while the app asks.
pub(crate) fn watch_sections(watch: &[Watch]) -> String {
    let mut o = Out::default();
    o.l("");
    o.l("; every character's own model, so the game can say who is on screen. These draw and change nothing");
    for w in watch {
        o.l(format!("; {}", w.name));
        for (i, h) in w.hashes.iter().enumerate() {
            o.section(&format!("TextureOverrideWho{}x{i}", w.n));
            o.l(format!("hash = {h}"));
            if let Some(n) = w.counts.get(h) { o.l(format!("match_index_count = {n}")); }
            o.l("match_priority = 0");
            o.l(match w.page { Some(p) => format!("run = CommandListSeen{p}"), None => format!("$t{} = time", w.n) });
        }
    }
    o.section("CommandListWho");
    o.l("if time >= $ynext");
    o.l("  $ynext = time + 0.25");
    o.l("  $yk = 0");
    for i in 1..=OTHERS { o.l(format!("  $y{i} = 0")); }
    for w in watch.iter().filter(|w| w.page.is_none()) {
        o.l(format!("  if time - $t{} < 0.5", w.n));
        o.l(format!("    $yn = {}", w.n));
        o.l("    run = CommandListWhoAdd");
        o.l("  endif");
    }
    for i in 1..=OTHERS { o.l(format!("  $w{i} = $y{i}")); }
    o.l("endif");
    o.section("CommandListWhoAdd");
    o.l("$yk = $yk + 1");
    for i in 1..=OTHERS {
        o.l(format!("if $yk == {i}"));
        o.l(format!("  $y{i} = $yn"));
        o.l("endif");
    }
    o.0
}

/// `constants` for a menu that is closed at every load. With the menu over the game the drawn one must never be there
/// by itself, so nothing about it is kept, and one left open by an older version (its saved value still loads) closes:
/// `post` runs after the saved values.
pub(crate) fn closed_at_load(constants: &str) -> String {
    format!("{}post $open = 0{NL}", constants.replace("global persist $open = 0", "global $open = 0"))
}

/// The menu's sections for live.ini. With `keys` None the menu is off: only the lists the gated mods call remain.
///
/// Pages 0 to n-1 are the characters, in the order given, each with its skins. With two or more characters, page n
/// lists the characters themselves: left goes there from a character, and showing a row there opens that character.
///
/// `profiles`: with two or more, the list of characters (there also with one character) ends with a Profiles row that
/// opens page n+1, the profiles in the app's order with a check on the one in use, as on the Profiles tab of the
/// menu over the game. Showing one switches to it: its live skins show in that frame, and the app switches the rest
/// once the game saves (live.rs `follow_game`).
///
/// `key_list`: the key list the game draws in its top right corner, which rides on the menu's window size and shader.
pub(crate) fn sections(pages: &[IniPage], l: &Layout, keys: Option<&Keys>, key_list: Option<&KeyListIni>, profiles: &[IniProfile]) -> String {
    let mut o = Out::default();
    o.l("");
    o.l("; a gated skin runs one of these when it is drawn, so the menu knows which character is on screen");
    for p in pages {
        o.section(&format!("CommandListSeen{}", p.n));
        o.l(format!("$s{} = 1", p.n));
    }
    o.l("");
    o.l("; and one of these when nobody knows the hash it matched: only two different ones in a frame say who it is");
    for p in pages {
        let n = p.n;
        o.section(&format!("CommandListNear{n}"));
        o.l(format!("if $q{n} == 0"));
        o.l(format!("  $q{n} = $near"));
        o.l(format!("else if $q{n} != $near"));
        o.l(format!("  $s{n} = 1"));
        o.l("endif");
    }
    // the key list rides on the menu
    let key_list = key_list.filter(|k| keys.is_some() && !k.sheets.is_empty());
    o.section("Present");
    if key_list.is_some() {
        // the on-screen flags are still set here: `post` clears them after the frame
        o.l("if $keys == 1");
        o.l("  run = CommandListKeysFrame");
        o.l("endif");
    }
    if keys.is_some() {
        for (k, p) in pages.iter().enumerate() {
            o.l(format!("if $s{} == 1", p.n));
            o.l(format!("  $here = {k}"));
            o.l("endif");
        }
    }
    o.l("run = CommandListOnScreen");
    for p in pages { o.l(format!("post $s{} = 0", p.n)); }
    for p in pages { o.l(format!("post $q{} = 0", p.n)); }
    if keys.is_some() {
        o.l("; the first frame after a load: a menu that was open before it opens again where it was");
        o.l("if $warm == 0");
        o.l("  $warm = 1");
        o.l("  if $open == 1");
        o.l("    run = CommandListMenuRestore");
        o.l("  endif");
        o.l("endif");
        o.l("if $open == 1");
        o.l("  run = CommandListMenuFrame");
        o.l("endif");
    }

    o.section("CommandListOnScreen");
    o.l(format!("; v<group> says the character is on screen. It turns on after {HOLD_ON} frames with the frame's flag on, counting"));
    o.l("; two up for a frame with it and one down for a frame without, so a character drawn only every other frame still");
    o.l(format!("; counts and a stray match fades; it turns off once the flag has been off for {HOLD} frames in a row, so a character"));
    o.l("; who flickers out of view doesn't change it. ls is the group that came on screen last");
    for p in pages {
        let n = p.n;
        o.l(format!("if $v{n} == 0"));
        o.l(format!("  if $s{n} == 1"));
        o.l(format!("    $h{n} = $h{n} + 2"));
        o.l(format!("  else if $h{n} > 0"));
        o.l(format!("    $h{n} = $h{n} - 1"));
        o.l("  endif");
        o.l(format!("  if $h{n} >= {}", 2 * HOLD_ON));
        o.l(format!("    $v{n} = 1"));
        o.l(format!("    $h{n} = 0"));
        o.l(format!("    $ls = {n}"));
        o.l("  endif");
        o.l("else");
        o.l(format!("  if $s{n} == 1"));
        o.l(format!("    $h{n} = 0"));
        o.l("  else");
        o.l(format!("    $h{n} = $h{n} + 1"));
        o.l("  endif");
        o.l(format!("  if $h{n} >= {HOLD}"));
        o.l(format!("    $v{n} = 0"));
        o.l(format!("    $h{n} = 0"));
        o.l("  endif");
        o.l("endif");
    }
    o.l("; o<group> and last are what the app reads. The game writes its saved values again when one of them changes, so");
    o.l(format!("; they follow only while the app asks (till), and every {TELL_IDLE} seconds"));
    o.l("if time < $till || time >= $next");
    for p in pages { o.l(format!("  $o{} = $v{}", p.n, p.n)); }
    o.l("  $last = $ls");
    o.l(format!("  $next = time + {TELL_IDLE}"));
    o.l("  run = CommandListWho");
    o.l("endif");
    o.l("; the app let go of Clear: a message that was cut short leaves no group behind for the next one");
    o.l("if $chold == 0");
    o.l("  $cg = 0");
    o.l("endif");
    let Some(keys) = keys else { return o.0 };
    let prof = has_profiles(profiles);
    let many = pages.len() > 1 || prof;
    let list = pages.len();
    // the Profiles page comes after the list of characters, whose last row opens it
    let (prof_page, list_rows) = (list + 1, list + prof as usize);
    // any page but the list of characters
    let not_list = if prof { format!("$char != {list}") } else { format!("$char < {list}") };
    let (w, head, row, foot, arw, x0, vis) = (l.w, l.head, l.row, l.foot, l.arw, l.x0, l.vis);
    let right = x0 + w;
    // the footers by where each starts in menu.dds ($fv), with their controls
    let parts = footer_parts(&keys.hints, many, &l.words);
    let feet = |at: [u32; 3], parts: &[Vec<Part>; 3]| -> Vec<(u32, Vec<Zone>)> {
        at.into_iter().zip([true, many, prof]).zip(parts).filter(|((_, there), _)| *there).map(|((fv, _), p)| (fv, zones(l, p))).collect()
    };
    let mut footers = feet([0, 2 * foot, prof_foot_v(l)], &parts);
    // and the same with a controller's buttons
    if let Some(k) = &keys.hints.pad { footers.extend(feet(pad_feet_v(l), &footer_parts(k, many, &l.words))); }

    o.l("");
    o.l("; ── the menu the game draws ──");
    o.section("CommandListMenuFrame");
    o.l("run = CommandListMenuWindow");
    o.l("if $ww > 0 && $wh > 0");
    o.l("  run = CommandListMenuLoad");
    o.l("  run = CommandListMenuPointer");
    o.l("  run = CommandListMenuDraw");
    o.l("endif");

    o.section("CommandListMenuWindow");
    o.l("if window_width >= 640");
    o.l("  $ww = window_width");
    o.l("  $wh = window_height");
    o.l("else if rt_width >= 640");
    o.l("  $ww = rt_width");
    o.l("  $wh = rt_height");
    o.l("else if res_width >= 640");
    o.l("  $ww = res_width");
    o.l("  $wh = res_height");
    o.l("else");
    o.l("  $ww = 0");
    o.l("  $wh = 0");
    o.l("endif");

    o.section("CommandListMenuLoad");
    o.l("; how many rows the page has, which one has the check, and which footer goes under it");
    o.l("$fv = 0");
    for (k, p) in pages.iter().enumerate() {
        o.l(format!("if $char == {k}"));
        o.l(format!("  $rows = {}", p.slots.len() + 1));
        o.l("  $act = 0");
        for (i, slot) in p.slots.iter().enumerate() {
            o.l(format!("  if $g{} == {slot}", p.n));
            o.l(format!("    $act = {}", i + 1));
            o.l("  endif");
        }
        o.l("endif");
    }
    if many {
        o.l("; the list of characters: the check is on the one seen last, or with characters on screen as it opened, on");
        o.l("; each of them (the first $seen rows), and the menu starts on the first");
        o.l(format!("if $char == {list}"));
        o.l(format!("  $rows = {list_rows}"));
        o.l("  $act = $here");
        o.l("  if $seen > 0");
        o.l("    $act = 0");
        o.l("  endif");
        o.l(format!("  $fv = {}", 2 * foot));
        o.l("endif");
    }
    if prof {
        o.l("; the profiles: the check is on the one in use");
        o.l(format!("if $char == {prof_page}"));
        o.l(format!("  $rows = {}", profiles.len()));
        o.l("  $act = -1");
        for (i, p) in profiles.iter().enumerate() {
            o.l(format!("  if $prof == {}", p.id));
            o.l(format!("    $act = {i}"));
            o.l("  endif");
        }
        o.l(format!("  $fv = {}", prof_foot_v(l)));
        o.l("endif");
    }
    if keys.hints.pad.is_some() {
        let [skins, chars, profs] = pad_feet_v(l);
        o.l("; a controller works the menu: the footer with its buttons");
        o.l("if $pad == 1");
        o.l("  if $fv == 0");
        o.l(format!("    $fv = {skins}"));
        o.l(format!("  else if $fv == {}", 2 * foot));
        o.l(format!("    $fv = {chars}"));
        o.l("  else");
        o.l(format!("    $fv = {profs}"));
        o.l("  endif");
        o.l("endif");
    }
    o.l("$vis = $rows");
    o.l(format!("if $vis > {vis}"));
    o.l(format!("  $vis = {vis}"));
    o.l("endif");
    o.l("; where the check goes: the rows make room for the scroll bar on a list longer than the menu");
    o.l(format!("$cx = {}", x0 + l.chk_x));
    o.l("if $rows > $vis");
    o.l(format!("  $cx = {}", x0 + l.chk_x - l.room));
    o.l("endif");

    o.section("CommandListMenuScroll");
    o.l("; keep the picked row in view");
    o.l("if $sel < $top");
    o.l("  $top = $sel");
    o.l("endif");
    o.l("if $sel > $top + $vis - 1");
    o.l("  $top = $sel - $vis + 1");
    o.l("endif");
    o.l("if $top > $rows - $vis");
    o.l("  $top = $rows - $vis");
    o.l("endif");
    o.l("if $top < 0");
    o.l("  $top = 0");
    o.l("endif");

    o.section("CommandListMenuPointer");
    o.l("; where the menu sits, and what the mouse is over: 1 a row, 2 a character's header (back to the list), 4 and 5 the");
    o.l("; arrows on the list's top and bottom edges, 6 and 7 the scroll bar's track above and below its thumb, 8 to 12 the");
    o.l("; controls in the footer (up, down, show, back, close)");
    o.l(format!("$k = $wh / {}", l.gen_h));
    o.l(format!("$y0 = ({} - $vis * {row}) / 2", l.gen_h - head - foot));
    let (track, bar_top) = (l.track(), head + l.bar_in);
    o.l("; the scroll bar's thumb: as long as the share of rows in view, as far down as the list is scrolled");
    o.l("if $rows > $vis");
    o.l(format!("  $th = {} / $rows", track * vis));
    o.l(format!("  if $th < {}", l.thumb_min()));
    o.l(format!("    $th = {}", l.thumb_min()));
    o.l("  endif");
    o.l(format!("  $ty = $y0 + {bar_top} + ({track} - $th) * $top / ($rows - $vis)"));
    o.l("endif");
    o.l("$mx = cursor_x * $ww / $k");
    o.l(format!("$my = cursor_y * {}", l.gen_h));
    o.l("$zone = 0");
    o.l("$hover = 0");
    o.l(format!("if $mx >= {x0} && $mx < {right}"));
    if many {
        o.l(format!("  if $my >= $y0 && $my < $y0 + {head}"));
        o.l(format!("    if {not_list}"));
        o.l("      $zone = 2");
        o.l("    endif");
        o.l("  endif");
    }
    o.l(format!("  if $my >= $y0 + {head} && $my < $y0 + {head} + $vis * {row}"));
    o.l("    $zone = 1");
    o.l("    $hover = $top");
    for r in 1..vis {
        o.l(format!("    if $my >= $y0 + {}", head + r * row));
        o.l(format!("      $hover = $top + {r}"));
        o.l("    endif");
    }
    o.l("  endif");
    o.l("  if $rows > $vis");
    o.l(format!("    if $mx >= {} && $my >= $y0 + {head} && $my < $y0 + {head} + $vis * {row}", x0 + l.bar_x - l.s(4)));
    o.l("      $zone = 0");
    o.l("      if $my < $ty");
    o.l("        $zone = 6");
    o.l("      endif");
    o.l("      if $my >= $ty + $th");
    o.l("        $zone = 7");
    o.l("      endif");
    o.l("    endif");
    let ((up_y, down_y), ax) = (l.arrow_y(), x0 + l.arrow_x());
    o.l(format!("    if $mx >= {ax} && $mx < {}", ax + arw));
    o.l("      if $top > 0");
    o.l(format!("        if $my >= $y0 + {up_y} && $my < $y0 + {}", up_y + l.arh));
    o.l("          $zone = 4");
    o.l("        endif");
    o.l("      endif");
    o.l("      if $top + $vis < $rows");
    o.l(format!("        if $my >= $y0 + {down_y} + $vis * {row} && $my < $y0 + {} + $vis * {row}", down_y + l.arh));
    o.l("          $zone = 5");
    o.l("        endif");
    o.l("      endif");
    o.l("    endif");
    o.l("  endif");
    o.l(format!("  if $my >= $y0 + {} + $vis * {row} && $my < $y0 + {} + $vis * {row}", head + l.gut, head + foot));
    for (fv, zones) in &footers {
        o.l(format!("    if $fv == {fv}"));
        for z in zones {
            o.l(format!("      if $mx >= {} && $mx < {}", x0 + z.x, x0 + z.x + z.w));
            o.l(format!("        $zone = {}", z.does as u32));
            o.l(format!("        $hx = {}", z.x));
            o.l(format!("        $hw = {}", z.w));
            o.l("      endif");
        }
        o.l("    endif");
    }
    o.l("  endif");
    o.l("endif");
    o.l("; the mouse picks a row only when it moved, so it doesn't fight the keys");
    o.l("if cursor_x != $lx || cursor_y != $ly");
    o.l("  $lx = cursor_x");
    o.l("  $ly = cursor_y");
    if keys.hints.pad.is_some() { o.l("  $pad = 0"); }
    o.l("  if $zone == 1");
    o.l("    $sel = $hover");
    o.l("  endif");
    o.l("endif");

    o.section("CommandListMenuDraw");
    for (i, s) in SLOTS.iter().enumerate() {
        for (j, c) in XYZW.iter().enumerate() { o.l(format!("$b{} = {c}{s}", i * 4 + j)); }
    }
    for (k, p) in pages.iter().enumerate() {
        o.l(format!("if $char == {k}"));
        o.l(format!("  ps-t100 = ResourceMenuPage{}", p.n));
        o.l("endif");
    }
    if many {
        o.l(format!("if $char == {list}"));
        o.l("  ps-t100 = ResourceMenuList");
        o.l("endif");
    }
    if prof {
        o.l(format!("if $char == {prof_page}"));
        o.l("  ps-t100 = ResourceMenuProfiles");
        o.l("endif");
    }
    o.l("; the rows in view, then the header over them");
    if many {
        o.l("; the list with characters on screen first: a row at a time, each from its character's row in the picture");
        o.l(format!("if $char == {list} && $seen > 0"));
        for r in 0..vis {
            o.l(format!("if $vis > {r}"));
            o.l(format!("$at = $top + {r}"));
            o.l("run = CommandListMenuWho");
            o.quad(x0.to_string(), format!("$y0 + {}", head + r * row), w.to_string(), row.to_string(), "0", format!("{head} + $who * {row}"));
            o.l("endif");
        }
        o.l("else");
    }
    o.quad(x0.to_string(), format!("$y0 + {head}"), w.to_string(), format!("$vis * {row}"), "0", format!("{head} + $top * {row}"));
    if many { o.l("endif"); }
    o.quad(x0.to_string(), "$y0", w.to_string(), head.to_string(), "0", "0");
    if many {
        o.l("; the back button under the mouse, from the picture's right half");
        o.l("if $zone == 2");
        o.quad(x0.to_string(), "$y0", w.to_string(), head.to_string(), w.to_string(), "0");
        o.l("endif");
    }
    o.l("; the row the keys are on: the picture's right half has each row as the picked one");
    o.l("if $sel >= $top && $sel < $top + $vis");
    if many {
        o.l("$at = $sel");
        o.l("run = CommandListMenuWho");
    }
    let pick = if many { "$who" } else { "$sel" };
    o.quad(x0.to_string(), format!("$y0 + {head} + ($sel - $top) * {row}"), w.to_string(), row.to_string(), w.to_string(), format!("{head} + {pick} * {row}"));
    o.l("endif");
    o.l("ps-t100 = ResourceMenuChrome");
    o.quad(x0.to_string(), format!("$y0 + {head} + $vis * {row}"), w.to_string(), foot.to_string(), "0", "$fv");
    o.l("; the control in it under the mouse, from the picture's right half, where every one is lit");
    o.l("if $zone >= 8");
    o.quad(format!("{x0} + $hx"), format!("$y0 + {head} + $vis * {row}"), "$hw", foot.to_string(), format!("{w} + $hx"), "$fv");
    o.l("endif");
    if l.round > 0 {
        o.l("; the list's round corners, over the first and the last row in view");
        o.quad(x0.to_string(), format!("$y0 + {}", head - l.gut), w.to_string(), l.round.to_string(), "0", (3 * foot).to_string());
        o.quad(x0.to_string(), format!("$y0 + {} + $vis * {row}", head + l.gut - l.round), w.to_string(), l.round.to_string(), "0", (3 * foot + l.round).to_string());
    }
    o.l("; a check on the skin that is showing, in the picked row's colours when the keys are on it");
    let cy = format!("$y0 + {} + ($act - $top) * {row}", head + (row - l.chk) / 2);
    if many { o.l(format!("if {not_list} || $seen == 0")); }
    o.l("if $act >= $top && $act < $top + $vis");
    o.l("if $act == $sel");
    o.quad("$cx", &cy, l.chk.to_string(), l.chk.to_string(), l.chk_u(true).to_string(), foot.to_string());
    o.l("else");
    o.quad("$cx", &cy, l.chk.to_string(), l.chk.to_string(), l.chk_u(false).to_string(), foot.to_string());
    o.l("endif");
    o.l("endif");
    if many {
        o.l("endif");
        o.l("; on the list, a check on each character on screen as the menu opened: the first $seen rows");
        o.l(format!("if $char == {list} && $seen > 0"));
        for r in 0..vis {
            let cy = format!("$y0 + {}", head + (row - l.chk) / 2 + r * row);
            o.l(format!("if $vis > {r} && $top + {r} < $seen"));
            o.l(format!("if $top + {r} == $sel"));
            o.quad("$cx", &cy, l.chk.to_string(), l.chk.to_string(), l.chk_u(true).to_string(), foot.to_string());
            o.l("else");
            o.quad("$cx", &cy, l.chk.to_string(), l.chk.to_string(), l.chk_u(false).to_string(), foot.to_string());
            o.l("endif");
            o.l("endif");
        }
        o.l("endif");
    }
    o.l("; the scroll bar along the list's right side, when the list is longer than the menu");
    o.l("if $rows > $vis");
    let ((track_rgb, track_a), (thumb_rgb, thumb_a)) = l.look.bar();
    let (bx, bw, ch) = ((x0 + l.bar_x).to_string(), l.bar_w.to_string(), l.cap_h());
    if ch > 0 {
        // round ends from menu.dds, flat between them
        let (chs, fv) = (ch.to_string(), foot.to_string());
        o.quad(&bx, format!("$y0 + {bar_top}"), &bw, &chs, l.cap_u(false, false).to_string(), &fv);
        o.flat(&bx, format!("$y0 + {}", bar_top + ch), &bw, (track - 2 * ch).to_string(), track_rgb, track_a);
        o.quad(&bx, format!("$y0 + {}", bar_top + track - ch), &bw, &chs, l.cap_u(false, true).to_string(), &fv);
        o.quad(&bx, "$ty", &bw, &chs, l.cap_u(true, false).to_string(), &fv);
        o.flat(&bx, format!("$ty + {ch}"), &bw, format!("$th - {}", 2 * ch), thumb_rgb, thumb_a);
        o.quad(&bx, format!("$ty + $th - {ch}"), &bw, &chs, l.cap_u(true, true).to_string(), &fv);
    } else {
        o.flat(&bx, format!("$y0 + {bar_top}"), &bw, track.to_string(), track_rgb, track_a);
        o.flat(&bx, "$ty", &bw, "$th", thumb_rgb, thumb_a);
    }
    o.l("endif");
    o.l("; an arrow on the list's top edge when rows are above it, one on its bottom edge when rows are below, lit under the mouse");
    let ((up_y, down_y), ax) = (l.arrow_y(), (x0 + l.arrow_x()).to_string());
    for (down, zone, cond, ay) in [(false, 4, "$top > 0", format!("$y0 + {up_y}")), (true, 5, "$top + $vis < $rows", format!("$y0 + {down_y} + $vis * {row}"))] {
        o.l(format!("if {cond}"));
        o.quad(&ax, &ay, arw.to_string(), l.arh.to_string(), l.arrow_u(down, false).to_string(), foot.to_string());
        o.l(format!("if $zone == {zone}"));
        o.quad(&ax, &ay, arw.to_string(), l.arh.to_string(), l.arrow_u(down, true).to_string(), foot.to_string());
        o.l("endif");
        o.l("endif");
    }
    o.l("ps-t100 = null");
    for (i, s) in SLOTS.iter().enumerate() {
        for (j, c) in XYZW.iter().enumerate() { o.l(format!("{c}{s} = $b{}", i * 4 + j)); }
    }

    o.section("CustomShaderMenuQuad");
    o.l("vs = menu.hlsl");
    o.l("ps = menu.hlsl");
    o.l("hs = null");
    o.l("ds = null");
    o.l("gs = null");
    o.l("blend = add src_alpha inv_src_alpha");
    o.l("cull = none");
    o.l("topology = triangle_strip");
    o.l("run = BuiltInCommandListUnbindAllRenderTargets");
    o.l("o0 = set_viewport no_view_cache bb");
    o.l("x86 = $qx");
    o.l("y86 = $qy");
    o.l("z86 = $qw");
    o.l("w86 = $qh");
    o.l("x87 = $qu");
    o.l("y87 = $qv");
    o.l("z87 = $qflat");
    o.l("w87 = $qa");
    o.l("x88 = $ww");
    o.l("y88 = $wh");
    o.l("z88 = $k");
    o.l("x89 = $qr");
    o.l("y89 = $qg");
    o.l("z89 = $qb");
    o.l("w89 = 1");
    o.l("draw = 4, 0");

    for p in pages {
        o.section(&format!("ResourceMenuPage{}", p.n));
        o.l(format!("filename = menu{}.dds", p.n));
    }
    if many {
        o.section("ResourceMenuList");
        o.l("filename = menu0.dds");
    }
    if prof {
        o.section("ResourceMenuProfiles");
        o.l("filename = menuprofiles.dds");
    }
    o.section("ResourceMenuChrome");
    o.l("filename = menu.dds");

    o.section("CommandListMenuToggle");
    if many {
        o.l("; opening goes to the character on screen. With two or more on screen it goes to the list of characters, where");
        o.l("; they come first; with none, to the character seen last");
    } else {
        o.l("; opening goes to the character on screen");
    }
    o.l("$open = 1 - $open");
    o.l("$warm = 1");
    o.l("if $open == 1");
    if many { o.l("  run = CommandListMenuFreeze"); }
    o.l("  $char = $here");
    if many {
        o.l("  if $seen == 1");
        for (k, p) in pages.iter().enumerate() {
            o.l(format!("    if $m{} == 1", p.n));
            o.l(format!("      $char = {k}"));
            o.l("    endif");
        }
        o.l("  endif");
        o.l("  if $seen > 1");
        o.l(format!("    $char = {list}"));
        o.l("  endif");
    }
    o.l("  run = CommandListMenuTurn");
    o.l("endif");

    o.section("CommandListMenuRestore");
    o.l("; the game loaded its mods again with the menu open: back to the page it was on, or the character on screen");
    o.l("; when that page is gone");
    if many { o.l("run = CommandListMenuFreeze"); }
    o.l("$char = $here");
    for (k, p) in pages.iter().enumerate() {
        o.l(format!("if $pg == {}", p.n));
        o.l(format!("  $char = {k}"));
        o.l("endif");
    }
    if many {
        o.l("if $pg == 0");
        o.l(format!("  $char = {list}"));
        o.l("endif");
    }
    if prof {
        o.l(format!("if $pg == {PROFILE_PAGE}"));
        o.l(format!("  $char = {prof_page}"));
        o.l("endif");
    }
    o.l("run = CommandListMenuTurn");

    if many {
        o.section("CommandListMenuFreeze");
        o.l("; who is on screen as the menu opens, kept until it opens again so the list's rows stay put: those characters");
        o.l("; take the list's first places in its usual order, then everyone else");
        o.l("$seen = 0");
        for p in pages {
            o.l(format!("$m{} = 0", p.n));
            o.l(format!("if $v{} == 1", p.n));
            o.l(format!("  $m{} = 1", p.n));
            o.l(format!("  $p{} = $seen", p.n));
            o.l("  $seen = $seen + 1");
            o.l("endif");
        }
        o.l("$at = $seen");
        for p in pages {
            o.l(format!("if $m{} == 0", p.n));
            o.l(format!("  $p{} = $at", p.n));
            o.l("  $at = $at + 1");
            o.l("endif");
        }

        o.section("CommandListMenuWho");
        o.l("; the page's row at place $at: on the list with characters on screen first, the character whose place it is");
        o.l("$who = $at");
        o.l(format!("if $char == {list} && $seen > 0"));
        for (k, p) in pages.iter().enumerate() {
            o.l(format!("  if $p{} == $at", p.n));
            o.l(format!("    $who = {k}"));
            o.l("  endif");
        }
        o.l("endif");
    }

    o.section("CommandListMenuTurn");
    o.l("; a page was opened: start on the row with the check");
    o.l("$pg = 0");
    for (k, p) in pages.iter().enumerate() {
        o.l(format!("if $char == {k}"));
        o.l(format!("  $pg = {}", p.n));
        o.l("endif");
    }
    if prof {
        o.l(format!("if $char == {prof_page}"));
        o.l(format!("  $pg = {PROFILE_PAGE}"));
        o.l("endif");
    }
    o.l("run = CommandListMenuLoad");
    o.l("$sel = $act");
    if prof {
        o.l("; no profile marked: the first one");
        o.l("if $sel < 0");
        o.l("  $sel = 0");
        o.l("endif");
    }
    o.l("$top = 0");
    o.l("run = CommandListMenuScroll");

    o.section("CommandListMenuUp");
    o.l("$sel = $sel - 1");
    o.l("if $sel < 0");
    o.l("  $sel = $rows - 1");
    o.l("endif");
    o.l("run = CommandListMenuScroll");

    o.section("CommandListMenuDown");
    o.l("$sel = $sel + 1");
    o.l("if $sel > $rows - 1");
    o.l("  $sel = 0");
    o.l("endif");
    o.l("run = CommandListMenuScroll");

    if many {
        o.section("CommandListMenuList");
        o.l("; from a character back to the list of characters, on the one that was open");
        o.l(format!("if {not_list}"));
        for (k, p) in pages.iter().enumerate() {
            o.l(format!("  if $char == {k}"));
            o.l(format!("    $sel = $p{}", p.n));
            o.l("  endif");
        }
        if prof {
            o.l("  ; from the profiles, on their row");
            o.l(format!("  if $char == {prof_page}"));
            o.l(format!("    $sel = {list}"));
            o.l("  endif");
        }
        o.l(format!("  $char = {list}"));
        o.l("  $pg = 0");
        o.l("  run = CommandListMenuLoad");
        o.l("  $top = 0");
        o.l("  run = CommandListMenuScroll");
        o.l("endif");
    }

    o.section("CommandListMenuPageUp");
    o.l("$top = $top - $vis + 1");
    o.l("if $top < 0");
    o.l("  $top = 0");
    o.l("endif");
    o.l("if $sel > $top + $vis - 1");
    o.l("  $sel = $top + $vis - 1");
    o.l("endif");

    o.section("CommandListMenuPageDown");
    o.l("$top = $top + $vis - 1");
    o.l("if $top > $rows - $vis");
    o.l("  $top = $rows - $vis");
    o.l("endif");
    o.l("if $sel < $top");
    o.l("  $sel = $top");
    o.l("endif");

    o.section("CommandListMenuShow");
    let pad = if many { "  " } else { "" };
    if many {
        o.l("; on the list of characters a row opens that character");
        o.l(format!("if $char == {list}"));
        o.l("  $at = $sel");
        o.l("  run = CommandListMenuWho");
        o.l("  $char = $who");
        if prof {
            o.l("  ; the last row opens the profiles");
            o.l(format!("  if $char == {list}"));
            o.l(format!("    $char = {prof_page}"));
            o.l("  endif");
        }
        o.l("  run = CommandListMenuTurn");
        o.l("else");
    }
    o.l(format!("{pad}; show the row the keys are on: row 0 is none of them"));
    for (k, p) in pages.iter().enumerate() {
        o.l(format!("{pad}if $char == {k}"));
        o.l(format!("{pad}  if $sel == 0"));
        o.l(format!("{pad}    $g{} = 0", p.n));
        o.l(format!("{pad}  endif"));
        for (i, slot) in p.slots.iter().enumerate() {
            o.l(format!("{pad}  if $sel == {}", i + 1));
            o.l(format!("{pad}    $g{} = {slot}", p.n));
            o.l(format!("{pad}  endif"));
        }
        o.l(format!("{pad}  $pick{} = $pick{} + 1", p.n, p.n));
        o.l(format!("{pad}endif"));
    }
    if prof {
        o.l(format!("{pad}; a profile that isn't the one in use: switch to it. Its skins show at once, the count tells the app"));
        o.l(format!("{pad}; (which turns the rest on and off), and the menu stays on the profiles"));
        o.l(format!("{pad}if $char == {prof_page}"));
        for (i, p) in profiles.iter().enumerate() {
            o.l(format!("{pad}  if $sel == {i} && $prof != {}", p.id));
            o.l(format!("{pad}    $prof = {}", p.id));
            o.l(format!("{pad}    $pp = {}", p.id));
            o.l(format!("{pad}    $pn = $pn + 1"));
            o.l(format!("{pad}    run = {PICKS}"));
            o.l(format!("{pad}  endif"));
        }
        o.l(format!("{pad}endif"));
    }
    if many { o.l("endif"); }

    if prof {
        o.section(PICKS);
        o.l("; what each profile shows of every character that switches in game");
        for p in profiles {
            o.l(format!("if $pp == {}", p.id));
            for (g, slot) in &p.picks { o.l(format!("  $g{g} = {slot}")); }
            o.l("endif");
        }
    }

    o.section("CommandListMenuClick");
    o.l("if $zone == 1");
    o.l("  $sel = $hover");
    o.l("  run = CommandListMenuShow");
    o.l("endif");
    if many {
        o.l("if $zone == 2");
        o.l("  run = CommandListMenuList");
        o.l("endif");
    }
    o.l("; the arrows and the scroll bar's track page up and down");
    for (zone, run) in [(4, "PageUp"), (5, "PageDown"), (6, "PageUp"), (7, "PageDown")] {
        o.l(format!("if $zone == {zone}"));
        o.l(format!("  run = CommandListMenu{run}"));
        o.l("endif");
    }
    o.l("; a control in the footer does what its key does");
    for d in Does::ALL.into_iter().filter(|d| many || *d != Does::Back) {
        o.l(format!("if $zone == {}", d as u32));
        o.l(format!("  run = {}", d.run()));
        o.l("endif");
    }

    // two keys to a section, the way a keyboard key and a controller button share one: more get a section of
    // their own (KeyMenuShow2)
    let mut key = |name: &str, binds: &[String], cond: &str, run: &str| {
        for (i, pair) in binds.chunks(2).enumerate() {
            o.section(&if i == 0 { name.to_string() } else { format!("{name}{}", i + 1) });
            if !cond.is_empty() { o.l(format!("condition = {cond}")); }
            for b in pair { o.l(format!("key = {b}")); }
            o.l(format!("run = {run}"));
        }
    };
    key("KeyMenuOpen", &keys.open, "", "CommandListMenuToggle");
    key("KeyMenuUp", &keys.up, "$open == 1", "CommandListMenuUp");
    key("KeyMenuDown", &keys.down, "$open == 1", "CommandListMenuDown");
    if many { key("KeyMenuList", &keys.back, "$open == 1", "CommandListMenuList"); }
    key("KeyMenuShow", &keys.show, "$open == 1", "CommandListMenuShow");
    key("KeyMenuClick", &["VK_LBUTTON".to_string()], "$open == 1 && $zone > 0", "CommandListMenuClick");
    key("KeyMenuClose", &keys.close, "$open == 1", "CommandListMenuToggle");
    if keys.hints.pad.is_some() {
        // what the menu was worked with last says whose buttons its footer shows. In sections of their own beside the ones above
        let all = |pads: bool| -> Vec<String> { [&keys.up, &keys.down, &keys.show, &keys.close].into_iter().chain(many.then_some(&keys.back)).flatten().filter(|b| is_pad(b) == pads).cloned().collect() };
        let open = |pads: bool| -> Vec<String> { keys.open.iter().filter(|b| is_pad(b) == pads).cloned().collect() };
        for (pads, name, run) in [(true, "KeyMenuPad", "CommandListMenuPad"), (false, "KeyMenuBoard", "CommandListMenuBoard")] {
            key(name, &all(pads), "$open == 1", run);
            key(&format!("{name}Open"), &open(pads), "", run);
        }
        o.section("CommandListMenuPad");
        o.l("$pad = 1");
        o.l("; the mouse counts again once it moves from here");
        o.l("$lx = cursor_x");
        o.l("$ly = cursor_y");
        o.section("CommandListMenuBoard");
        o.l("$pad = 0");
    }
    if let Some(kl) = key_list { key_list_sections(&mut o, kl, l); }
    o.0
}

/// The key list's sections: a sheet per live skin with keys, drawn down the top right corner for each character on
/// screen whose skin it is. When no sheet was drawn, a small picture says so, and under it come the skins that are on,
/// the character seen last first, as many as fit: a mod that is on isn't missing because nobody was seen.
fn key_list_sections(o: &mut Out, kl: &KeyListIni, l: &Layout) {
    let k = KeyLayout::of(l);
    o.l("");
    o.l("; ── the key list the game draws ──");
    o.section("CommandListKeysFrame");
    o.l("run = CommandListMenuWindow");
    o.l("if $ww > 0 && $wh > 0");
    o.l(format!("  $k = $wh / {}", l.gen_h));
    for (i, s) in SLOTS.iter().enumerate() {
        for (j, c) in XYZW.iter().enumerate() { o.l(format!("  $b{} = {c}{s}", i * 4 + j)); }
    }
    o.l(format!("  $kx = $ww / $k - {}", k.margin + k.w));
    o.l(format!("  $ky = {}", k.margin));
    o.l("  ; the mouse over a sheet's footer: a click there hides the list, as its key does");
    o.l("  $kmx = cursor_x * $ww / $k");
    o.l("  $kmy = cursor_y * $wh / $k");
    o.l("  $kz = 0");
    // a sheet `h` high at ($kx, $ky), its footer lit under the mouse, and $ky moved on under it
    let sheet = |o: &mut Out, pad: &str, h: u32| {
        o.quad("$kx", "$ky", k.w.to_string(), h.to_string(), "0", "0");
        o.l(format!("{pad}if $kmx >= $kx && $kmx < $kx + {} && $kmy >= $ky + {} && $kmy < $ky + {h}", k.w, h - k.foot));
        o.l(format!("{pad}  $kz = 1"));
        o.flat("$kx", format!("$ky + {}", h - k.foot), k.w.to_string(), k.foot.to_string(), l.look.words(), LIT);
        o.l(format!("{pad}endif"));
        o.l(format!("{pad}$ky = $ky + {}", h + k.gap));
    };
    for s in &kl.sheets {
        // $v, not the frame's own flag: a character drawn every other frame would make the sheets blink
        o.l(format!("  if $v{} == 1 && $g{} == {}", s.n, s.n, s.slot));
        o.l(format!("    ps-t100 = ResourceKeys{}_{}", s.n, s.slot));
        sheet(o, "    ", s.h);
        o.l("  endif");
    }
    o.l("  ; none of the characters on screen has a sheet");
    o.l(format!("  if $ky == {}", k.margin));
    o.l("    ps-t100 = ResourceKeysNone");
    sheet(o, "    ", k.none_h());
    o.l("    ; the skins that are on, the character seen last first, as many as fit");
    o.l(format!("    $kh = $wh / $k - {}", k.margin));
    for seen_last in ["==", "!="] {
        for s in &kl.sheets {
            o.l(format!("    if $ls {seen_last} {} && $g{} == {} && $ky + {} <= $kh", s.n, s.n, s.slot, s.h));
            o.l(format!("      ps-t100 = ResourceKeys{}_{}", s.n, s.slot));
            sheet(o, "      ", s.h);
            o.l("    endif");
        }
    }
    o.l("  endif");
    o.l("  ps-t100 = null");
    for (i, s) in SLOTS.iter().enumerate() {
        for (j, c) in XYZW.iter().enumerate() { o.l(format!("  {c}{s} = $b{}", i * 4 + j)); }
    }
    o.l("endif");

    o.section("CommandListKeysToggle");
    o.l("$keys = 1 - $keys");

    for s in &kl.sheets {
        o.section(&format!("ResourceKeys{}_{}", s.n, s.slot));
        o.l(format!("filename = menuk{}_{}.dds", s.n, s.slot));
    }
    o.section("ResourceKeysNone");
    o.l("filename = menukeys.dds");

    o.section("KeyGachamodKeysClick");
    o.l("condition = $keys == 1 && $kz == 1");
    o.l("key = VK_LBUTTON");
    o.l("run = CommandListKeysToggle");
    if let Some(key) = &kl.key {
        o.section("KeyGachamodKeys");
        o.l(format!("key = {key}"));
        o.l("run = CommandListKeysToggle");
    }
    for (i, pair) in kl.menu.chunks(2).enumerate() {
        o.section(&if i == 0 { "KeyMenuKeys".to_string() } else { format!("KeyMenuKeys{}", i + 1) });
        o.l("condition = $open == 1");
        for b in pair { o.l(format!("key = {b}")); }
        o.l("run = CommandListKeysToggle");
    }
}

fn is_pad(binding: &str) -> bool { binding.split_whitespace().any(|t| t.starts_with("XB_")) }

/// Key hints as a footer draws them: the keys of each hint on key caps, then the word for what they do.
pub(crate) type Hint = Vec<(Vec<String>, String)>;

/// The keys the hints name, each as the player reads it ("F7", "W", "Pad A", an arrow key as its arrow). An empty
/// one has no key, and its hint is left out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HintKeys {
    pub up: String, pub down: String, pub show: String, pub back: String, pub close: String,
    /// The same for a controller, each its binding ("XB_A"). None when none works the menu.
    pub pad: Option<Box<HintKeys>>,
}

impl HintKeys {
    /// The keys a menu starts with, closed by `close` ("F7").
    #[cfg(test)]
    pub fn standard(close: &str) -> Self {
        HintKeys { up: "\u{2191}".into(), down: "\u{2193}".into(), show: "\u{2192}".into(), back: "\u{2190}".into(), close: close.into(), pad: None }
    }
}

/// A binding as a key cap names it: "VK_UP" is an arrow, "ctrl VK_J" is "Ctrl+J", "XB_A" is "Pad A".
pub(crate) fn cap_name(binding: &str) -> String {
    match crate::ini::binding_label(binding).as_str() {
        "Up" => "\u{2191}".into(), "Down" => "\u{2193}".into(), "Left" => "\u{2190}".into(), "Right" => "\u{2192}".into(),
        other => other.to_string(),
    }
}

/// One hint of a footer: its keys with what each does, and its word.
struct Part { keys: Vec<(String, Does)>, word: String }

/// The hints under a character's skins, under the list of characters and under the profiles. A key without a name is
/// left out, and so is a hint with none.
fn footer_parts(k: &HintKeys, many: bool, w: &Words) -> [Vec<Part>; 3] {
    let part = |keys: &[(&String, Does)], word: &String| {
        let keys: Vec<(String, Does)> = keys.iter().filter(|(s, _)| !s.is_empty()).map(|(s, d)| (s.to_string(), *d)).collect();
        (!keys.is_empty()).then(|| Part { keys, word: word.clone() })
    };
    let choose = || part(&[(&k.up, Does::Up), (&k.down, Does::Down)], &w.choose);
    let (back, close) = (|| part(&[(&k.back, Does::Back)], &w.back), || part(&[(&k.close, Does::Close)], &w.close));
    let show = |word: &String| part(&[(&k.show, Does::Show)], word);
    [
        [choose(), show(&w.show), if many { back() } else { None }, close()].into_iter().flatten().collect(),
        [choose(), show(&w.open), close()].into_iter().flatten().collect(),
        [choose(), show(&w.switch), back(), close()].into_iter().flatten().collect(),
    ]
}

fn plain(parts: &[Part]) -> Hint { parts.iter().map(|p| (p.keys.iter().map(|(k, _)| k.clone()).collect(), p.word.clone())).collect() }

/// The hints under a character's skins and under the list of characters.
pub(crate) fn hints(k: &HintKeys, many: bool, w: &Words) -> (Hint, Hint) {
    let [skins, list, _] = footer_parts(k, many, w);
    (plain(&skins), plain(&list))
}

/// The hints under the profiles.
pub(crate) fn profile_hint(k: &HintKeys, w: &Words) -> Hint { plain(&footer_parts(k, true, w)[2]) }

/// A control of the footer: its left edge and width from the menu's left, and what a click on it does.
struct Zone { x: u32, w: u32, does: Does }

/// Where a footer's controls are, as `hint_row` draws them. A hint's word belongs to its last key, and each control
/// reaches halfway to the next, so there is no dead gap between two.
fn zones(l: &Layout, parts: &[Part]) -> Vec<Zone> {
    let (_, spots) = hint_spots(l, (l.w - 2 * l.pad) as f32, (l.foot - l.gut) as f32, &plain(parts));
    let mut starts: Vec<(f32, Does)> = Vec::new();
    let mut end = 0.0f32;
    for (p, s) in parts.iter().zip(&spots) {
        for ((_, does), (x, _)) in p.keys.iter().zip(&s.keys) { starts.push((l.pad as f32 + x, *does)); }
        end = l.pad as f32 + s.word_x + s.word_w;
    }
    let gap = l.f(5.0);
    let at = |i: usize| (starts[i].0 - gap).max(0.0).round() as u32;
    (0..starts.len()).map(|i| {
        let to = if i + 1 < starts.len() { at(i + 1) } else { ((end + 2.0 * gap).round() as u32).min(l.w) };
        Zone { x: at(i), w: to.saturating_sub(at(i)).max(1), does: starts[i].1 }
    }).collect()
}

/// Draws one rectangle: a piece of the picture in t100, or a flat colour. No vertex buffer: the four corners come
/// from the vertex number.
pub(crate) const HLSL: &str = r#"// gachamod writes this file. It draws one rectangle of the skin menu: a piece of a picture, or a flat colour.
// IniParams 86: left, top, width and height in menu pixels
// IniParams 87: left and top of the piece in the picture, 1 for a flat colour, opacity
// IniParams 88: window width, window height, window pixels per menu pixel
// IniParams 89: the flat colour

Texture1D<float4> IniParams : register(t120);
Texture2D<float4> Picture : register(t100);

struct Corner {
	float4 pos : SV_Position0;
	float2 at : TEXCOORD0;
};

#ifdef VERTEX_SHADER
void main(uint id : SV_VertexID, out Corner o)
{
	float4 rect = IniParams.Load(int2(86, 0));
	float4 view = IniParams.Load(int2(88, 0));
	float2 corner = float2(id % 2, id / 2);
	// whole window pixels, so a picture drawn at its own size stays sharp
	float2 a = floor(rect.xy * view.z + 0.5);
	float2 b = floor((rect.xy + rect.zw) * view.z + 0.5);
	float2 p = lerp(a, b, corner);
	o.pos = float4(p.x / view.x * 2 - 1, 1 - p.y / view.y * 2, 0, 1);
	o.at = corner * rect.zw;
}
#endif

#ifdef PIXEL_SHADER
void main(Corner i, out float4 o0 : SV_Target0)
{
	float4 rect = IniParams.Load(int2(86, 0));
	float4 src = IniParams.Load(int2(87, 0));
	float4 c = IniParams.Load(int2(89, 0));
	if (src.z < 0.5) {
		// blend the four nearest pixels of the piece, so it stays smooth at any window size
		float2 t = i.at - 0.5;
		float2 f = frac(t);
		int2 lo = int2(src.xy);
		int2 hi = lo + int2(rect.zw) - 1;
		int2 p = lo + int2(floor(t));
		float4 c00 = Picture.Load(int3(clamp(p, lo, hi), 0));
		float4 c10 = Picture.Load(int3(clamp(p + int2(1, 0), lo, hi), 0));
		float4 c01 = Picture.Load(int3(clamp(p + int2(0, 1), lo, hi), 0));
		float4 c11 = Picture.Load(int3(clamp(p + int2(1, 1), lo, hi), 0));
		c = lerp(lerp(c00, c10, f.x), lerp(c01, c11, f.x), f.y);
	}
	c.a *= src.w;
	o0 = c;
}
#endif
"#;

// ── the pictures ──

/// One character's page with what its picture shows.
pub(crate) struct Page { pub n: u32, pub character: String, pub rows: Vec<Row> }
pub(crate) struct Row { pub name: String, pub preview: Option<String> }

type Rgb = [u8; 3];

const fn hex(v: u32) -> Rgb { [(v >> 16) as u8, (v >> 8) as u8, v as u8] }
const WHITE: Rgb = hex(0xffffff);

/// The colours of each look. The game themes in src/styles/themes use the same ones.
mod plain {
    use super::{hex, Rgb};
    pub const BG: Rgb = hex(0x13161d);
    pub const BAND: Rgb = hex(0x1a1e27);
    pub const LINE: Rgb = hex(0x262b38);
    pub const PICK: Rgb = hex(0x282d3b);
    pub const KEY: Rgb = hex(0x2d3344);
    pub const TEXT: Rgb = hex(0xeef0f5);
    pub const DIM: Rgb = hex(0xb3bbc9);
    pub const ACCENT: Rgb = hex(0x8b7cff);
}
mod zzz {
    use super::{hex, Rgb};
    pub const INK: Rgb = hex(0x090909);
    pub const FRAME: Rgb = hex(0x262626);
    pub const FRAME_HI: Rgb = hex(0x313131);
    pub const WELL: Rgb = hex(0x0b0b0b);
    pub const RIM: Rgb = hex(0x4c4c4c);
    pub const CARD_HI: Rgb = hex(0x2a2a2a);
    pub const CARD_LO: Rgb = hex(0x1c1c1c);
    pub const RING: Rgb = hex(0x3a3a3a);
    pub const HOLE: Rgb = hex(0x161616);
    pub const ORANGE: Rgb = hex(0xff7a1c);
    pub const TEXT: Rgb = hex(0xf1f1f1);
    pub const TEXT2: Rgb = hex(0xc6c6c6);
    pub const TEXT3: Rgb = hex(0x8f8f8f);
}
mod gi {
    use super::{hex, Rgb};
    pub const NAVY: Rgb = hex(0x222b39);
    pub const NAVY_HI: Rgb = hex(0x2c3749);
    pub const NAVY_LO: Rgb = hex(0x1c2430);
    pub const CREAM: Rgb = hex(0xece5d8);
    pub const GOLD: Rgb = hex(0xd3bc8e);
    pub const INK: Rgb = hex(0x3b4255);
    pub const CAP: Rgb = hex(0x2c2f38);
    pub const HOLE: Rgb = hex(0x1a212c);
    pub const DIM: Rgb = hex(0x9a9488);
    pub const WORDS: Rgb = hex(0xc9c2b4);
}
mod hsr {
    use super::{hex, Rgb};
    pub const GLASS: Rgb = hex(0x12162a);
    pub const GLASS_HI: Rgb = hex(0x1c2139);
    pub const BAR_HI: Rgb = hex(0x1e2236);
    pub const BAR_LO: Rgb = hex(0x171a2b);
    pub const PLATE_HI: Rgb = hex(0xeceef0);
    pub const PLATE_LO: Rgb = hex(0xd5d7db);
    pub const PILL: Rgb = hex(0xe2e2e2);
    pub const LINE_IN: Rgb = hex(0xb9b8ba);
    pub const INK: Rgb = hex(0x111113);
    pub const GOLD: Rgb = hex(0xe0be78);
    pub const ORANGE: Rgb = hex(0xf29a2e);
    pub const HOLE: Rgb = hex(0x232842);
    pub const TEXT2: Rgb = hex(0xc9ccd6);
    pub const TEXT3: Rgb = hex(0x8e93a3);
}
mod ww {
    use super::{hex, Rgb};
    pub const INK: Rgb = hex(0x07080d);
    pub const SHEET: Rgb = hex(0xf1efeb);
    pub const TEXT: Rgb = hex(0xebe6e2);
    pub const DIM: Rgb = hex(0x8d8d8d);
    pub const WORDS: Rgb = hex(0xb8b8b8);
    pub const GOLD: Rgb = hex(0xfdd02c);
    pub const GOLD_LINE: Rgb = hex(0xceb99c);
    pub const GOLD_DK: Rgb = hex(0x8a6a12);
    pub const DARK: Rgb = hex(0x101113);
    pub const HOLE: Rgb = hex(0x15171d);
}
mod hi3 {
    // the blue pop-ups of the game, their white rim and its two key colours
    use super::{hex, Rgb};
    pub const HEAD: Rgb = hex(0x18304f);
    pub const BODY: Rgb = hex(0x1a4067);
    pub const FOOT: Rgb = hex(0x17608e);
    pub const RIM: Rgb = hex(0xd3e8fb);
    pub const CYAN: Rgb = hex(0x01c3ff);
    pub const TITLE: Rgb = hex(0x3ad0ff);
    pub const YELLOW: Rgb = hex(0xffe14b);
    pub const PLATE: Rgb = hex(0xf6f7fa);
    pub const INK: Rgb = hex(0x2b2c36);
    pub const NAVY: Rgb = hex(0x0b2c42);
    pub const HOLE: Rgb = hex(0x12304f);
    pub const TEXT: Rgb = hex(0xffffff);
    pub const DIM: Rgb = hex(0xb4cfe3);
    pub const WORDS: Rgb = hex(0xd8e9f7);
}
mod ef {
    use super::{hex, Rgb};
    pub const STAGE: Rgb = hex(0x1b1b1b);
    pub const PLATE: Rgb = hex(0x333333);
    pub const EDGE: Rgb = hex(0x2e2e2e);
    pub const SHEET: Rgb = hex(0xe3e2e2);
    pub const PAPER: Rgb = hex(0xffffff);
    pub const INK: Rgb = hex(0x1c1c1c);
    pub const YELLOW: Rgb = hex(0xffee00);
    pub const GREY: Rgb = hex(0x6f6f6f);
    pub const LIGHT: Rgb = hex(0xc4c4c4);
    pub const TICK: Rgb = hex(0x5a5a5a);
    pub const CROSS: Rgb = hex(0x7a7a7a);
}

/// A Windows font: a face name, a size in pixels, a weight, italic, and extra space between letters.
#[derive(Clone, Copy)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Font { face: &'static str, size: u32, weight: u32, italic: bool, track: i32 }

impl Look {
    /// The header's font, `size` pixels high.
    fn title_font(self, size: u32) -> Font {
        let (face, weight, italic, track) = match self {
            Look::Zzz => ("Bahnschrift Condensed", 700, true, 0),
            Look::Genshin => ("Segoe UI", 600, false, 1),
            Look::StarRail => ("Bahnschrift SemiBold", 400, false, 0),
            Look::Wuwa => ("Segoe UI", 600, false, 2),
            Look::Hi3 => ("Bahnschrift SemiCondensed", 700, true, 0),
            Look::Endfield => ("Segoe UI", 700, false, 0),
            Look::Plain => ("Segoe UI", 600, false, 0),
        };
        Font { face, size, weight, italic, track }
    }
    /// A row's font; `pick`: on the picked row.
    fn row_font(self, size: u32, pick: bool) -> Font {
        let (face, weight, italic) = match (self, pick) {
            (Look::Zzz, _) => ("Bahnschrift SemiCondensed", 700, true),
            (Look::StarRail, false) => ("Bahnschrift", 400, false),
            (Look::StarRail, true) => ("Bahnschrift SemiBold", 400, false),
            (Look::Hi3, false) => ("Bahnschrift SemiCondensed", 400, false),
            (Look::Hi3, true) => ("Bahnschrift SemiCondensed", 700, false),
            (_, false) => ("Segoe UI", 400, false),
            (_, true) => ("Segoe UI", 600, false),
        };
        Font { face, size, weight, italic, track: 0 }
    }
    /// The words of the key hints.
    fn hint_font(self, size: u32) -> Font {
        let (face, weight, italic) = match self {
            Look::Zzz => ("Bahnschrift SemiCondensed", 700, true),
            Look::StarRail => ("Bahnschrift", 400, false),
            Look::Hi3 => ("Bahnschrift SemiCondensed", 400, false),
            _ => ("Segoe UI", 400, false),
        };
        Font { face, size, weight, italic, track: 0 }
    }
    /// The letters on a key cap.
    fn cap_font(self, size: u32) -> Font {
        let (face, weight) = match self {
            Look::Zzz | Look::Hi3 => ("Bahnschrift SemiCondensed", 700),
            Look::StarRail => ("Bahnschrift SemiBold", 400),
            _ => ("Segoe UI", 700),
        };
        Font { face, size, weight, italic: false, track: 0 }
    }
    /// Sizes at 1080 of the header, a row and the hints.
    fn title_size(self) -> u32 {
        match self { Look::Zzz => 32, Look::Genshin => 23, Look::StarRail => 25, Look::Hi3 => 26, _ => 21 }
    }
    fn row_size(self) -> u32 {
        match self { Look::Zzz | Look::Hi3 => 19, Look::StarRail => 18, _ => 17 }
    }
    fn hint_size(self) -> u32 {
        match self { Look::Zzz => 15, Look::StarRail | Look::Hi3 => 14, _ => 13 }
    }
    /// Headers in capitals.
    fn caps(self) -> bool { matches!(self, Look::Zzz) }
    /// Text on a row, dim text ("No skin", notes), text on the picked row, the header's text and the hints' words.
    fn text(self) -> Rgb {
        match self {
            Look::Plain => plain::TEXT, Look::Zzz => zzz::TEXT, Look::Genshin => gi::CREAM, Look::StarRail => WHITE,
            Look::Wuwa => ww::TEXT, Look::Hi3 => hi3::TEXT, Look::Endfield => ef::INK,
        }
    }
    fn dim(self) -> Rgb {
        match self {
            Look::Plain => plain::DIM, Look::Zzz => zzz::TEXT3, Look::Genshin => gi::DIM, Look::StarRail => hsr::TEXT3,
            Look::Wuwa => ww::DIM, Look::Hi3 => hi3::DIM, Look::Endfield => ef::GREY,
        }
    }
    fn pick_text(self) -> Rgb {
        match self {
            Look::Plain => plain::TEXT, Look::Zzz => zzz::INK, Look::Genshin => gi::INK, Look::StarRail => hsr::INK,
            Look::Wuwa => ww::DARK, Look::Hi3 => hi3::INK, Look::Endfield => ef::INK,
        }
    }
    fn head_text(self) -> Rgb {
        match self { Look::Plain => plain::TEXT, Look::Zzz => zzz::TEXT, Look::Genshin => gi::CREAM, Look::Hi3 => hi3::TITLE, _ => WHITE }
    }
    fn words(self) -> Rgb {
        match self {
            Look::Plain => plain::DIM, Look::Zzz => zzz::TEXT2, Look::Genshin => gi::WORDS, Look::StarRail => hsr::TEXT2,
            Look::Wuwa => ww::WORDS, Look::Hi3 => hi3::WORDS, Look::Endfield => ef::LIGHT,
        }
    }
    /// The line between rows, and how much it covers.
    fn line(self) -> (Rgb, f32) {
        match self {
            Look::Plain => (plain::LINE, 1.0), Look::Zzz => (zzz::RING, 1.0), Look::Genshin => (gi::GOLD, 0.14),
            Look::StarRail => (WHITE, 0.1), Look::Wuwa => (WHITE, 0.08), Look::Hi3 => (hi3::CYAN, 0.1), Look::Endfield => (ef::INK, 0.12),
        }
    }
    /// The scroll bar's track and thumb, each a colour and how much it covers.
    fn bar(self) -> ((Rgb, f32), (Rgb, f32)) {
        match self {
            Look::Plain => ((plain::LINE, 1.0), (plain::DIM, 1.0)),
            Look::Zzz => ((zzz::FRAME, 1.0), (zzz::ORANGE, 1.0)),
            Look::Genshin => ((gi::GOLD, 0.2), (gi::GOLD, 1.0)),
            Look::StarRail => ((WHITE, 0.14), (hsr::PILL, 1.0)),
            Look::Wuwa => ((WHITE, 0.12), (ww::GOLD_LINE, 1.0)),
            Look::Hi3 => ((hi3::CYAN, 0.18), (hi3::CYAN, 1.0)),
            Look::Endfield => ((ef::INK, 0.12), (ef::INK, 1.0)),
        }
    }
}

/// A shape inside a box, for fills, outlines and cutting pictures.
#[derive(Clone, Copy)]
enum Shape {
    Rect,
    Round(f32),
    /// Rounded corners: top left, top right, bottom right, bottom left.
    Corners([f32; 4]),
    /// Fully round ends (a circle in a square box).
    Pill,
    /// Leaning like /, its top edge moved right by this much.
    Slant(f32),
    Diamond,
}

impl Shape {
    /// Distance from (x, y) in a `w` by `h` box to the shape's edge: below 0 inside.
    fn sd(self, x: f32, y: f32, w: f32, h: f32) -> f32 {
        match self {
            Shape::Rect => rounded(x, y, w, h, [0.0; 4]),
            Shape::Round(r) => rounded(x, y, w, h, [r; 4]),
            Shape::Corners(r) => rounded(x, y, w, h, r),
            Shape::Pill => rounded(x, y, w, h, [w.min(h) / 2.0; 4]),
            Shape::Slant(f) => {
                let n = h / (h * h + f * f).sqrt();
                let left = (f - x - f * y / h) * n;
                let right = (x - w + f * y / h) * n;
                (-y).max(y - h).max(left).max(right)
            }
            Shape::Diamond => {
                let (cx, cy, a, b) = ((x - w / 2.0).abs(), (y - h / 2.0).abs(), w / 2.0, h / 2.0);
                (cx * b + cy * a - a * b) / (a * a + b * b).sqrt()
            }
        }
    }
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: [f32; 4]) -> f32 {
    let (cx, cy) = (x - w / 2.0, y - h / 2.0);
    let r = if cx < 0.0 { if cy < 0.0 { r[0] } else { r[3] } } else if cy < 0.0 { r[1] } else { r[2] };
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let (qx, qy) = (cx.abs() - w / 2.0 + r, cy.abs() - h / 2.0 + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// How a shape is filled: one colour, or two blended top to bottom.
#[derive(Clone, Copy)]
enum Paint { Solid(Rgb), Down(Rgb, Rgb) }

impl Paint {
    fn at(self, ty: f32) -> Rgb {
        let mix = |a: Rgb, b: Rgb, t: f32| {
            let t = t.clamp(0.0, 1.0);
            [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
        };
        match self { Paint::Solid(c) => c, Paint::Down(a, b) => mix(a, b, ty) }
    }
}

#[derive(Clone, Copy)]
enum Dir { Left, Right, Up, Down }

#[derive(Clone, Copy, PartialEq)]
enum Align { Left, Center }

pub(crate) struct Canvas { pub w: u32, pub h: u32, pub px: Vec<u8>, clip: [i32; 4] }

impl Canvas {
    fn new(w: u32, h: u32, fill: [u8; 4]) -> Self {
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..w * h { px.extend_from_slice(&fill); }
        Canvas { w, h, px, clip: [0, 0, w as i32, h as i32] }
    }
    /// Draw only inside this box until `unclip`.
    fn clip(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.clip = [(x0.floor() as i32).max(0), (y0.floor() as i32).max(0), (x1.ceil() as i32).min(self.w as i32), (y1.ceil() as i32).min(self.h as i32)];
    }
    fn unclip(&mut self) { self.clip = [0, 0, self.w as i32, self.h as i32]; }
    fn fill(&mut self, x: u32, y: u32, w: u32, h: u32, c: [u8; 4]) {
        for yy in y..(y + h).min(self.h) {
            for xx in x..(x + w).min(self.w) {
                let i = ((yy * self.w + xx) * 4) as usize;
                self.px[i..i + 4].copy_from_slice(&c);
            }
        }
    }
    /// Set a box to a colour with `a` cover, replacing what was there.
    fn put(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: Rgb, a: f32) {
        let (x0, y0) = (x.round().max(0.0) as u32, y.round().max(0.0) as u32);
        let (x1, y1) = ((x + w).round().max(0.0) as u32, (y + h).round().max(0.0) as u32);
        self.fill(x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0), [rgb[0], rgb[1], rgb[2], (a * 255.0).round() as u8]);
    }
    /// Lay a colour over a pixel with `cov` (0 to 1) of it covered.
    fn over(&mut self, x: i32, y: i32, rgb: Rgb, cov: f32) {
        if x < self.clip[0] || y < self.clip[1] || x >= self.clip[2] || y >= self.clip[3] || cov <= 0.0 { return; }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        let (sa, da) = (cov.min(1.0), self.px[i + 3] as f32 / 255.0);
        let oa = sa + da * (1.0 - sa);
        if oa <= 0.0 { return; }
        for c in 0..3 {
            let v = (rgb[c] as f32 * sa + self.px[i + c] as f32 * da * (1.0 - sa)) / oa;
            self.px[i + c] = v.round().clamp(0.0, 255.0) as u8;
        }
        self.px[i + 3] = (oa * 255.0).round() as u8;
    }
    /// Run `f` for each pixel of a box (inside the clip), with the pixel's centre relative to the box.
    fn each(&mut self, x: f32, y: f32, w: f32, h: f32, mut f: impl FnMut(&mut Self, i32, i32, f32, f32)) {
        let (x0, y0) = ((x.floor() as i32).max(self.clip[0]), (y.floor() as i32).max(self.clip[1]));
        let (x1, y1) = (((x + w).ceil() as i32).min(self.clip[2]), ((y + h).ceil() as i32).min(self.clip[3]));
        for py in y0..y1 {
            for px in x0..x1 { f(self, px, py, px as f32 + 0.5 - x, py as f32 + 0.5 - y); }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn shape(&mut self, x: f32, y: f32, w: f32, h: f32, s: Shape, p: Paint, a: f32) {
        if w <= 0.0 || h <= 0.0 { return; }
        self.each(x, y, w, h, |c, px, py, lx, ly| {
            let cov = (0.5 - s.sd(lx, ly, w, h)).clamp(0.0, 1.0);
            if cov > 0.0 { c.over(px, py, p.at(ly / h), cov * a); }
        });
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: Rgb, a: f32) { self.shape(x, y, w, h, Shape::Rect, Paint::Solid(rgb), a); }
    /// A line `t` thick just inside the edge of a shape.
    #[allow(clippy::too_many_arguments)]
    fn ring(&mut self, x: f32, y: f32, w: f32, h: f32, s: Shape, t: f32, rgb: Rgb, a: f32) {
        if w <= 0.0 || h <= 0.0 { return; }
        self.each(x, y, w, h, |c, px, py, lx, ly| {
            let d = s.sd(lx, ly, w, h);
            let cov = (0.5 - d).clamp(0.0, 1.0) - (0.5 - d - t).clamp(0.0, 1.0);
            if cov > 0.0 { c.over(px, py, rgb, cov * a); }
        });
    }
    /// A picture at (x, y), cut to a shape the size of the picture.
    fn picture(&mut self, x: f32, y: f32, img: &image::RgbaImage, s: Shape) {
        let (w, h) = (img.width() as f32, img.height() as f32);
        let (x, y) = (x.round() as i32, y.round() as i32);
        for (ix, iy, p) in img.enumerate_pixels() {
            let cov = (0.5 - s.sd(ix as f32 + 0.5, iy as f32 + 0.5, w, h)).clamp(0.0, 1.0);
            self.over(x + ix as i32, y + iy as i32, [p[0], p[1], p[2]], cov * p[3] as f32 / 255.0);
        }
    }
    /// A line through `pts`, `width` pixels thick, with smooth edges.
    fn stroke(&mut self, pts: &[(f32, f32)], width: f32, rgb: Rgb, a: f32) {
        let r = width / 2.0;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in pts { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); }
        let (bx, by) = (x0 - r - 1.0, y0 - r - 1.0);
        self.each(bx, by, x1 + r + 1.0 - bx, y1 + r + 1.0 - by, |c, px, py, _, _| {
            let (px_, py_) = (px as f32 + 0.5, py as f32 + 0.5);
            let mut d = f32::MAX;
            for s in pts.windows(2) {
                let ((ax, ay), (bx, by)) = (s[0], s[1]);
                let (vx, vy) = (bx - ax, by - ay);
                let len = vx * vx + vy * vy;
                let t = if len > 0.0 { (((px_ - ax) * vx + (py_ - ay) * vy) / len).clamp(0.0, 1.0) } else { 0.0 };
                let (cx, cy) = (ax + vx * t - px_, ay + vy * t - py_);
                d = d.min((cx * cx + cy * cy).sqrt());
            }
            c.over(px, py, rgb, (r + 0.5 - d).clamp(0.0, 1.0) * a);
        });
    }
    /// An open arrowhead pointing `dir`, `a` from its middle to its tips.
    fn chevron(&mut self, cx: f32, cy: f32, a: f32, dir: Dir, t: f32, rgb: Rgb) {
        let h = a / 2.0;
        let pts = match dir {
            Dir::Left => [(cx + h, cy - a), (cx - h, cy), (cx + h, cy + a)],
            Dir::Right => [(cx - h, cy - a), (cx + h, cy), (cx - h, cy + a)],
            Dir::Up => [(cx - a, cy + h), (cx, cy - h), (cx + a, cy + h)],
            Dir::Down => [(cx - a, cy - h), (cx, cy + h), (cx + a, cy - h)],
        };
        self.stroke(&pts, t, rgb, 1.0);
    }
    /// An arrow with a shaft, `a` from its middle to its tip, for the arrow keys.
    fn arrow(&mut self, cx: f32, cy: f32, a: f32, dir: Dir, t: f32, rgb: Rgb) {
        let (dx, dy) = match dir { Dir::Left => (-1.0, 0.0), Dir::Right => (1.0, 0.0), Dir::Up => (0.0, -1.0), Dir::Down => (0.0, 1.0) };
        let tip = (cx + dx * a, cy + dy * a);
        self.stroke(&[(cx - dx * a, cy - dy * a), tip], t, rgb, 1.0);
        let (bx, by, px, py) = (cx + dx * a * 0.3, cy + dy * a * 0.3, -dy * a * 0.6, dx * a * 0.6);
        self.stroke(&[(bx + px, by + py), tip, (bx - px, by - py)], t, rgb, 1.0);
    }
    /// A grid of dots `step` apart over a box, their radius going from `r0` at the left to `r1` at the right.
    #[allow(clippy::too_many_arguments)]
    fn dots(&mut self, x: f32, y: f32, w: f32, h: f32, step: f32, r0: f32, r1: f32, rgb: Rgb, a: f32) {
        let (nx, ny) = ((w / step).floor() as i32, (h / step).floor() as i32);
        for j in 0..ny {
            for i in 0..nx {
                let (cx, cy) = (x + (i as f32 + 0.5) * step, y + (j as f32 + 0.5) * step);
                let r = r0 + (r1 - r0) * (cx - x) / w;
                if r >= 0.3 { self.shape(cx - r, cy - r, 2.0 * r, 2.0 * r, Shape::Pill, Paint::Solid(rgb), a); }
            }
        }
    }
    /// Stripes leaning like / inside a shape, `period` apart and `width` thick.
    #[allow(clippy::too_many_arguments)]
    fn stripes(&mut self, x: f32, y: f32, w: f32, h: f32, s: Shape, period: f32, width: f32, rgb: Rgb, a: f32) {
        self.each(x, y, w, h, |c, px, py, lx, ly| {
            let cov = (0.5 - s.sd(lx, ly, w, h)).clamp(0.0, 1.0);
            let d = (((lx + ly) * FRAC_1_SQRT_2).rem_euclid(period) - period / 2.0).abs();
            let k = (width / 2.0 - d + 0.5).clamp(0.0, 1.0);
            if cov * k > 0.0 { c.over(px, py, rgb, cov * k * a); }
        });
    }
    /// Small dots of light scattered over a box, the same each time for the same `seed`. `size` scales them.
    #[allow(clippy::too_many_arguments)]
    fn stars(&mut self, x: f32, y: f32, w: f32, h: f32, seed: u32, size: f32, a: f32) {
        let mut s = seed.wrapping_mul(0x9E37_79B9) | 1;
        let mut next = move || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s as f32 / u32::MAX as f32
        };
        for _ in 0..(w * h / (900.0 * size * size)) as u32 {
            let (sx, sy, r, b) = (x + next() * w, y + next() * h, (0.45 + next() * 0.7) * size, next());
            self.shape(sx - r, sy - r, 2.0 * r, 2.0 * r, Shape::Pill, Paint::Solid(WHITE), a * (0.2 + 0.8 * b * b));
        }
    }
    /// One line of text in a box, cut with "..." when it is too long. `shadow`: the same text in another colour,
    /// moved by (x, y), under it.
    #[allow(clippy::too_many_arguments)]
    fn label(&mut self, x: f32, y: f32, w: f32, h: f32, s: &str, f: Font, rgb: Rgb, align: Align, shadow: Option<(Rgb, i32, i32)>) {
        let (w, h) = (w.round().max(0.0) as u32, h.round().max(0.0) as u32);
        if w == 0 || h == 0 || s.is_empty() { return; }
        let Some(mask) = gdi::text_mask(s, w, h, &f, align == Align::Center) else { return };
        let (x, y) = (x.round() as i32, y.round() as i32);
        let lay = |c: &mut Canvas, dx: i32, dy: i32, rgb: Rgb| {
            for yy in 0..h {
                for xx in 0..w {
                    let cov = mask[(yy * w + xx) as usize];
                    if cov > 0 { c.over(x + xx as i32 + dx, y + yy as i32 + dy, rgb, cov as f32 / 255.0); }
                }
            }
        };
        if let Some((srgb, dx, dy)) = shadow { lay(self, dx, dy, srgb); }
        lay(self, 0, 0, rgb);
    }
}

/// The width of a line of text in pixels. Without Windows' text, a guess.
fn text_w(s: &str, f: Font) -> u32 {
    if s.is_empty() { return 0; }
    gdi::text_width(s, &f).unwrap_or_else(|| (s.chars().count() as f32 * f.size as f32 * 0.55).round() as u32)
}

/// A thin line from `x0` to `x1` with a small diamond at each end, `d` across half.
#[allow(clippy::too_many_arguments)]
fn rule(c: &mut Canvas, x0: f32, x1: f32, y: f32, rgb: Rgb, a: f32, d: f32) {
    c.rect(x0 + 2.0 * d, y, x1 - x0 - 4.0 * d, 1.0, rgb, a);
    for x in [x0 + d, x1 - d] {
        c.ring(x - d, y + 0.5 - d, 2.0 * d, 2.0 * d, Shape::Diamond, 1.0, rgb, a);
        c.shape(x - d * 0.4, y + 0.5 - d * 0.4, d * 0.8, d * 0.8, Shape::Diamond, Paint::Solid(rgb), a);
    }
}

/// A diamond inside a diamond outline, for corners.
fn gem(c: &mut Canvas, cx: f32, cy: f32, r: f32, rgb: Rgb) {
    c.ring(cx - 1.8 * r, cy - 1.8 * r, 3.6 * r, 3.6 * r, Shape::Diamond, 1.0, rgb, 0.6);
    c.shape(cx - r, cy - r, 2.0 * r, 2.0 * r, Shape::Diamond, Paint::Solid(rgb), 1.0);
}

/// A four-pointed star.
fn sparkle(c: &mut Canvas, cx: f32, cy: f32, r: f32, rgb: Rgb) {
    c.shape(cx - r * 0.28, cy - r, r * 0.56, 2.0 * r, Shape::Diamond, Paint::Solid(rgb), 1.0);
    c.shape(cx - r, cy - r * 0.28, 2.0 * r, r * 0.56, Shape::Diamond, Paint::Solid(rgb), 1.0);
}

/// Corner brackets: an L `len` long and `t` thick at each corner of a box.
#[allow(clippy::too_many_arguments)]
fn brackets(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, len: f32, t: f32, rgb: Rgb, a: f32) {
    for (left, top) in [(true, true), (false, true), (true, false), (false, false)] {
        let hx = if left { x } else { x + w - len };
        let vx = if left { x } else { x + w - t };
        let hy = if top { y } else { y + h - t };
        let vy = if top { y + t } else { y + h - len };
        c.rect(hx, hy, len, t, rgb, a);
        c.rect(vx, vy, t, len - t, rgb, a);
    }
}

/// Zenless Zone Zero's title bar in a header `w` by `h`: one black capsule that holds the back button and the name.
/// `cut`: where its orange end starts at the bottom edge, which is as far as the name goes.
struct ZzzBar { x: f32, y: f32, w: f32, h: f32, cut: f32 }

fn zzz_bar(l: &Layout, w: f32, h: f32) -> ZzzBar {
    let bh = (h * 0.58).round();
    let y = ((h - bh) / 2.0).round();
    // in line with the rows' pills, or as far from the side as from the top in a small header
    let x = y.min(l.f(15.0).round());
    let cut = w - x - (bh * 1.75).round();
    ZzzBar { x, y, w: w - 2.0 * x, h: bh, cut }
}

/// The panel behind a header, `w` by `h` at the top of the picture.
fn head_bg(c: &mut Canvas, l: &Layout, w: f32, h: f32) {
    let f = |v: f32| l.f(v);
    let pad = l.pad as f32;
    c.clip(0.0, 0.0, w, h);
    match l.look {
        Look::Plain => {
            let r = f(10.0);
            c.shape(0.0, 0.0, w, h + r, Shape::Corners([r, r, 0.0, 0.0]), Paint::Solid(plain::BAND), 1.0);
            c.ring(0.0, 0.0, w, h + 2.0 * r, Shape::Corners([r, r, 0.0, 0.0]), 1.0, plain::LINE, 1.0);
            c.rect(0.0, h - 1.0, w, 1.0, plain::LINE, 1.0);
        }
        Look::Zzz => {
            // a grey frame with a black outline. In it one black capsule, as wide as the rows' pills, with the well's
            // dot matrix. Its right end is orange with black stripes behind a leaning edge
            let (r, b) = (f(18.0), f(2.0));
            c.shape(0.0, 0.0, w, h + r, Shape::Corners([r, r, 0.0, 0.0]), Paint::Solid(zzz::INK), 1.0);
            c.shape(b, b, w - 2.0 * b, h + r, Shape::Corners([r - b, r - b, 0.0, 0.0]), Paint::Down(zzz::FRAME_HI, zzz::FRAME), 1.0);
            let bar = zzz_bar(l, w, h);
            c.shape(bar.x, bar.y, bar.w, bar.h, Shape::Pill, Paint::Solid(zzz::INK), 1.0);
            let lean = (bar.h * 0.4).round();
            // the same dots as the well behind the rows (`body_bg`), kept inside the capsule
            let (step, dot) = (f(5.0), f(0.9));
            let (nx, ny) = ((bar.w / step).floor() as i32, (bar.h / step).floor() as i32);
            let oy = (bar.h - ny as f32 * step) / 2.0;
            for j in 0..ny {
                for i in 0..nx {
                    let (lx, ly) = ((i as f32 + 0.5) * step, oy + (j as f32 + 0.5) * step);
                    if Shape::Pill.sd(lx, ly, bar.w, bar.h) > -(dot + b) { continue; }
                    c.shape(bar.x + lx - dot, bar.y + ly - dot, 2.0 * dot, 2.0 * dot, Shape::Pill, Paint::Solid(WHITE), 0.08);
                }
            }
            let n = bar.h / bar.h.hypot(lean);
            let (period, thick) = (bar.h * 0.24, bar.h * 0.12);
            c.each(bar.x, bar.y, bar.w, bar.h, |c, px, py, lx, ly| {
                let inside = (0.5 - Shape::Pill.sd(lx, ly, bar.w, bar.h)).clamp(0.0, 1.0);
                let past = ((lx - (bar.cut - bar.x) - lean * (1.0 - ly / bar.h)) * n + 0.5).clamp(0.0, 1.0);
                if inside * past <= 0.0 { return; }
                c.over(px, py, zzz::ORANGE, inside * past);
                let d = (((lx + ly) * FRAC_1_SQRT_2).rem_euclid(period) - period / 2.0).abs();
                c.over(px, py, zzz::INK, inside * past * (thick / 2.0 - d + 0.5).clamp(0.0, 1.0));
            });
            c.ring(bar.x, bar.y, bar.w, bar.h, Shape::Pill, b, zzz::INK, 1.0);
        }
        Look::Genshin => {
            // navy with a thin gold border inside the edge, gems on its corners, a star and a rule under the name
            let (r, i) = (f(10.0), f(6.0).round());
            c.shape(0.0, 0.0, w, h + r, Shape::Corners([r, r, 0.0, 0.0]), Paint::Down(gi::NAVY_HI, gi::NAVY), 0.94);
            c.rect(i, i, w - 2.0 * i, 1.0, gi::GOLD, 0.55);
            c.rect(i, i, 1.0, h - i, gi::GOLD, 0.55);
            c.rect(w - i - 1.0, i, 1.0, h - i, gi::GOLD, 0.55);
            gem(c, i + 0.5, i + 0.5, f(3.5), gi::GOLD);
            gem(c, w - i - 0.5, i + 0.5, f(3.5), gi::GOLD);
            sparkle(c, w - f(30.0), h / 2.0 - f(2.0), f(7.0), gi::GOLD);
            rule(c, f(22.0), w - f(22.0), h - f(8.0), gi::GOLD, 0.55, f(3.5));
        }
        Look::StarRail => {
            // smoked glass with stars, its top right corner cut round, a gold mark on the line under the name
            let big = f(26.0).min(h * 0.45);
            c.shape(0.0, 0.0, w, h + big, Shape::Corners([f(2.0), big, 0.0, 0.0]), Paint::Down(hsr::GLASS_HI, hsr::GLASS), 0.9);
            c.stars(0.0, 0.0, w - big, h, 7, f(1.0), 0.8);
            c.rect(pad, h - 1.0, w - 2.0 * pad, 1.0, WHITE, 0.16);
            c.rect(pad, h - f(3.0), f(34.0), f(2.0), hsr::GOLD, 1.0);
            let d = f(22.0).min(h * 0.5);
            let (ox, oy) = (w - big - f(26.0) - d, (h - d) / 2.0);
            c.ring(ox, oy, d, d, Shape::Pill, 1.0, WHITE, 0.3);
            let (dx, dy) = (ox + d / 2.0 + d / 2.0 * FRAC_1_SQRT_2, oy + d / 2.0 - d / 2.0 * FRAC_1_SQRT_2);
            c.shape(dx - f(3.0), dy - f(3.0), f(6.0), f(6.0), Shape::Pill, Paint::Solid(hsr::GOLD), 1.0);
        }
        Look::Wuwa => {
            // see-through black, faint nested curves at the right, a gold hairline with diamond ends
            let r = f(3.0);
            c.shape(0.0, 0.0, w, h + r, Shape::Corners([r, r, 0.0, 0.0]), Paint::Solid(ww::INK), 0.82);
            c.stars(0.0, 0.0, w, h, 3, f(1.0), 0.5);
            let cy = h * 0.46;
            let cx = w - f(24.0) - h * 0.35;
            for k in 0..3 {
                let rr = h * (0.13 + 0.11 * k as f32);
                let mut pts = vec![(w * 0.5, cy - rr), (cx, cy - rr)];
                for i in 1..16 {
                    let t = -PI / 2.0 + PI * i as f32 / 16.0;
                    pts.push((cx + rr * t.cos(), cy + rr * t.sin()));
                }
                pts.extend([(cx, cy + rr), (w * 0.5, cy + rr)]);
                c.stroke(&pts, 1.0, WHITE, 0.12);
            }
            rule(c, pad, w - pad, h - f(5.0), ww::GOLD_LINE, 0.75, f(3.5));
        }
        Look::Hi3 => {
            // the title band of a pop-up: round corners, a white rim that is thick at the end of each side, and the
            // faint exclamation mark in its ring
            let (r, rim, end) = (f(10.0), f(2.0), f(5.0));
            c.shape(0.0, 0.0, w, h + r, Shape::Corners([r, r, 0.0, 0.0]), Paint::Solid(hi3::HEAD), 0.96);
            let d = h * 0.74;
            let (ox, oy) = (w - d - f(20.0), (h - d) / 2.0);
            c.ring(ox, oy, d, d, Shape::Pill, f(4.0), hi3::CYAN, 0.22);
            c.shape(ox + d * 0.43, oy + d * 0.22, d * 0.14, d * 0.34, Shape::Rect, Paint::Solid(hi3::CYAN), 0.3);
            c.shape(ox + d * 0.43, oy + d * 0.64, d * 0.14, d * 0.13, Shape::Rect, Paint::Solid(hi3::CYAN), 0.3);
            c.rect(rim, h - 1.0, w - 2.0 * rim, 1.0, hi3::CYAN, 0.45);
            c.ring(0.0, 0.0, w, h + 2.0 * r, Shape::Corners([r, r, 0.0, 0.0]), rim, hi3::RIM, 1.0);
            c.rect(0.0, r, end, h - r, hi3::RIM, 1.0);
            c.rect(w - end, r, end, h - r, hi3::RIM, 1.0);
        }
        Look::Endfield => {
            // charcoal with a yellow edge, a ruler along the bottom and a crosshair in the corner
            c.put(0.0, 0.0, w, h, ef::STAGE, 1.0);
            c.put(0.0, 0.0, f(5.0), h, ef::YELLOW, 1.0);
            let step = f(6.0).round().max(4.0);
            let mut x = (w * 0.6).round();
            let mut i = 0;
            while x < w - f(14.0) {
                let t = if i % 5 == 0 { f(9.0) } else { f(4.0) };
                c.rect(x, h - f(3.0) - t, 1.0, t, ef::TICK, 1.0);
                x += step;
                i += 1;
            }
            let (cx, cy) = (w - f(16.0), f(13.0));
            c.rect(cx - f(5.0), cy, f(11.0), 1.0, ef::CROSS, 1.0);
            c.rect(cx, cy - f(5.0), 1.0, f(11.0), ef::CROSS, 1.0);
        }
    }
    c.unclip();
}

/// The panel behind the rows, `w` wide and `h` high from `y`.
fn body_bg(c: &mut Canvas, l: &Layout, y: f32, w: f32, h: f32) {
    let f = |v: f32| l.f(v);
    match l.look {
        Look::Plain => {
            c.put(0.0, y, w, h, plain::BG, 1.0);
            c.rect(0.0, y, 1.0, h, plain::LINE, 1.0);
            c.rect(w - 1.0, y, 1.0, h, plain::LINE, 1.0);
        }
        Look::Zzz => {
            // the grey frame goes on down both sides of a black well with a dot matrix
            let (b, fr) = (f(2.0).round(), f(9.0).round());
            c.put(0.0, y, w, h, zzz::INK, 1.0);
            c.put(b, y, w - 2.0 * b, h, zzz::FRAME, 1.0);
            c.put(fr, y, w - 2.0 * fr, h, zzz::WELL, 1.0);
            c.dots(fr, y, w - 2.0 * fr, h, f(5.0), f(0.9), f(0.9), WHITE, 0.08);
        }
        Look::Genshin => {
            let i = f(6.0).round();
            c.put(0.0, y, w, h, gi::NAVY, 0.94);
            c.rect(i, y, 1.0, h, gi::GOLD, 0.55);
            c.rect(w - i - 1.0, y, 1.0, h, gi::GOLD, 0.55);
        }
        Look::StarRail => {
            c.put(0.0, y, w, h, hsr::GLASS, 0.9);
            c.stars(0.0, y, w, h, 12, f(1.0), 0.6);
        }
        Look::Wuwa => {
            c.put(0.0, y, w, h, ww::INK, 0.82);
        }
        Look::Hi3 => {
            let rim = f(2.0);
            c.put(0.0, y, w, h, hi3::BODY, 0.94);
            c.dots(rim, y, w - 2.0 * rim, h, f(14.0), f(1.2), f(1.2), hi3::CYAN, 0.16);
            c.rect(0.0, y, rim, h, hi3::RIM, 1.0);
            c.rect(w - rim, y, rim, h, hi3::RIM, 1.0);
        }
        Look::Endfield => {
            c.put(0.0, y, w, h, ef::SHEET, 1.0);
        }
    }
}

/// Zenless Zone Zero's wells have round corners: the frame's grey over the corners of the well that is `w` wide (the
/// whole panel's width) from `y` to `y + h`, `r` round. `top` and `bottom` pick which pair.
#[allow(clippy::too_many_arguments)]
fn well_corners(c: &mut Canvas, l: &Layout, y: f32, w: f32, h: f32, r: f32, top: bool, bottom: bool) {
    let fr = l.f(9.0).round();
    let (bw, shape) = (w - 2.0 * fr, Shape::Corners([if top { r } else { 0.0 }, if top { r } else { 0.0 }, if bottom { r } else { 0.0 }, if bottom { r } else { 0.0 }]));
    c.each(fr, y, bw, h, |c, px, py, lx, ly| {
        let outside = (0.5 + shape.sd(lx, ly, bw, h)).clamp(0.0, 1.0);
        if outside > 0.0 { c.over(px, py, zzz::FRAME, outside); }
    });
}

/// The panel behind a footer, `w` by `h` at `y`.
fn foot_bg(c: &mut Canvas, l: &Layout, y: f32, w: f32, h: f32) {
    let f = |v: f32| l.f(v);
    let pad = l.pad as f32;
    c.clip(0.0, y, w, y + h);
    match l.look {
        Look::Plain => {
            let r = f(10.0);
            c.shape(0.0, y - r, w, h + r, Shape::Corners([0.0, 0.0, r, r]), Paint::Solid(plain::BAND), 1.0);
            c.ring(0.0, y - 2.0 * r, w, h + 2.0 * r, Shape::Corners([0.0, 0.0, r, r]), 1.0, plain::LINE, 1.0);
            c.rect(0.0, y, w, 1.0, plain::LINE, 1.0);
        }
        Look::Zzz => {
            let (r, b) = (f(18.0), f(2.0));
            c.shape(0.0, y - r, w, h + r, Shape::Corners([0.0, 0.0, r, r]), Paint::Solid(zzz::INK), 1.0);
            c.shape(b, y - r, w - 2.0 * b, h + r - b, Shape::Corners([0.0, 0.0, r - b, r - b]), Paint::Down(zzz::FRAME, zzz::FRAME_HI), 1.0);
        }
        Look::Genshin => {
            let (r, i) = (f(10.0), f(6.0).round());
            c.shape(0.0, y - r, w, h + r, Shape::Corners([0.0, 0.0, r, r]), Paint::Down(gi::NAVY, gi::NAVY_LO), 0.94);
            c.rect(i, y, 1.0, h - i, gi::GOLD, 0.55);
            c.rect(w - i - 1.0, y, 1.0, h - i, gi::GOLD, 0.55);
            c.rect(i, y + h - i - 1.0, w - 2.0 * i, 1.0, gi::GOLD, 0.55);
            gem(c, i + 0.5, y + h - i - 0.5, f(3.5), gi::GOLD);
            gem(c, w - i - 0.5, y + h - i - 0.5, f(3.5), gi::GOLD);
            rule(c, f(22.0), w - f(22.0), y + f(2.0), gi::GOLD, 0.45, f(3.0));
        }
        Look::StarRail => {
            c.shape(0.0, y, w, h, Shape::Corners([0.0, 0.0, f(2.0), f(2.0)]), Paint::Down(hsr::BAR_HI, hsr::BAR_LO), 0.94);
            c.rect(pad, y, w - 2.0 * pad, 1.0, WHITE, 0.12);
        }
        Look::Wuwa => {
            let r = f(3.0);
            c.shape(0.0, y - r, w, h + r, Shape::Corners([0.0, 0.0, r, r]), Paint::Solid(ww::INK), 0.82);
            rule(c, pad, w - pad, y + f(2.0), ww::GOLD_LINE, 0.6, f(3.0));
        }
        Look::Hi3 => {
            let (r, rim, end) = (f(10.0), f(2.0), f(5.0));
            c.shape(0.0, y - r, w, h + r, Shape::Corners([0.0, 0.0, r, r]), Paint::Down(hi3::BODY, hi3::FOOT), 0.96);
            c.rect(rim, y, w - 2.0 * rim, 1.0, hi3::CYAN, 0.45);
            c.ring(0.0, y - 2.0 * r, w, h + 2.0 * r, Shape::Corners([0.0, 0.0, r, r]), rim, hi3::RIM, 1.0);
            c.rect(0.0, y, end, h - r, hi3::RIM, 1.0);
            c.rect(w - end, y, end, h - r, hi3::RIM, 1.0);
        }
        Look::Endfield => {
            c.put(0.0, y, w, h, ef::STAGE, 1.0);
            c.rect(0.0, y, w, 1.0, ef::EDGE, 1.0);
        }
    }
    c.unclip();
}

fn back_size(l: &Layout) -> f32 { l.f(30.0) }

/// The header's words, `size` pixels high: a character's name, "Characters", or a mod's name on a key sheet.
/// `back`: the back button sits before them.
fn title(c: &mut Canvas, l: &Layout, w: f32, h: f32, text: &str, size: u32, back: bool) {
    let f = |v: f32| l.f(v);
    let pad = l.pad as f32;
    let text = if l.look.caps() { text.to_uppercase() } else { text.to_string() };
    let mut x = pad + if back { back_size(l) + f(12.0) } else { 0.0 };
    let tag = size as f32 * 0.8;
    let mut keep = match l.look {
        Look::Plain | Look::Wuwa => pad,
        Look::Zzz => 0.0,
        Look::Genshin => f(48.0),
        Look::StarRail => f(86.0),
        Look::Hi3 => f(100.0),
        Look::Endfield => f(30.0),
    };
    match l.look {
        Look::Zzz => {
            // inside the capsule: after the back button, or after an orange tag
            let bar = zzz_bar(l, w, h);
            if back {
                x = bar.x + (bar.h + back_size(l)) / 2.0 + f(10.0);
            } else {
                let tw = (tag * 0.5).round();
                x = bar.x + (bar.h * 0.42).round();
                c.shape(x, (h - tag) / 2.0, tw, tag, Shape::Slant(tag * 0.25), Paint::Solid(zzz::ORANGE), 1.0);
                x += tw + f(8.0);
            }
            keep = w - bar.cut + f(8.0);
        }
        Look::Hi3 if !back => {
            c.shape(x, (h - tag) / 2.0, f(10.0), tag, Shape::Slant(tag * 0.25), Paint::Solid(hi3::CYAN), 1.0);
            x += f(18.0);
        }
        _ => {}
    }
    c.label(x, 0.0, w - x - keep, h, &text, l.look.title_font(size), l.look.head_text(), Align::Left, None);
}

/// A round button's face, `d` across at (x, y), as each look draws it, and the colour of the mark on it. `hover`: as
/// under the mouse, drawn over the plain one.
fn button(c: &mut Canvas, l: &Layout, x: f32, y: f32, d: f32, hover: bool) -> Rgb {
    let f = |v: f32| l.f(v);
    let mut face = |s: Shape, rgb: Rgb| c.shape(x, y, d, d, s, Paint::Solid(rgb), 1.0);
    match (l.look, hover) {
        (Look::Plain, false) => plain::DIM,
        (Look::Plain, true) => { face(Shape::Round(f(6.0)), plain::KEY); plain::TEXT }
        (Look::Zzz, false) => {
            face(Shape::Pill, zzz::INK);
            c.ring(x, y, d, d, Shape::Pill, f(2.0), zzz::RIM, 1.0);
            zzz::TEXT
        }
        (Look::Zzz, true) => {
            face(Shape::Pill, zzz::ORANGE);
            c.ring(x, y, d, d, Shape::Pill, f(2.0), zzz::INK, 1.0);
            zzz::INK
        }
        (Look::Genshin, false) => { c.ring(x, y, d, d, Shape::Pill, f(1.5), gi::CREAM, 0.6); gi::CREAM }
        (Look::Genshin, true) => { face(Shape::Pill, gi::CREAM); gi::INK }
        (Look::StarRail, false) => { c.ring(x, y, d, d, Shape::Pill, f(1.2), WHITE, 0.5); WHITE }
        (Look::StarRail, true) => { face(Shape::Pill, hsr::PILL); hsr::INK }
        (Look::Wuwa, false) => { c.ring(x, y, d, d, Shape::Round(f(3.0)), 1.0, WHITE, 0.5); WHITE }
        (Look::Wuwa, true) => { face(Shape::Round(f(3.0)), ww::SHEET); ww::DARK }
        (Look::Hi3, false) => { face(Shape::Round(f(4.0)), hi3::CYAN); hi3::NAVY }
        (Look::Hi3, true) => { face(Shape::Round(f(4.0)), hi3::YELLOW); hi3::NAVY }
        (Look::Endfield, false) => { face(Shape::Pill, ef::PLATE); WHITE }
        (Look::Endfield, true) => { face(Shape::Pill, ef::PAPER); ef::INK }
    }
}

/// The back button before a character's name. `hover`: as under the mouse, drawn alone in the picture's right half.
fn back_button(c: &mut Canvas, l: &Layout, x0: f32, hover: bool) {
    let d = back_size(l);
    let head = (l.head - l.gut) as f32;
    let left = match l.look {
        // at the capsule's left end, as far from its side as from its top
        Look::Zzz => { let bar = zzz_bar(l, l.w as f32, head); bar.x + ((bar.h - d) / 2.0).round() }
        _ => l.pad as f32,
    };
    let (x, y) = (x0 + left, ((head - d) / 2.0).round());
    let fg = button(c, l, x, y, d, hover);
    c.chevron(x + d / 2.0 - l.f(1.0), y + d / 2.0, d * 0.17, Dir::Left, l.f(2.2), fg);
}

/// An arrow on the list's top or bottom edge, `arw` by `arh` at (x, y): a small tab in the look's own shape with a
/// chevron. It covers the rows under it, so its face is solid. `hover`: as under the mouse.
fn arrow_tab(c: &mut Canvas, l: &Layout, x: f32, y: f32, dir: Dir, hover: bool) {
    let f = |v: f32| l.f(v);
    let (w, h) = (l.arw as f32, l.arh as f32);
    // shape, face, a line round it (colour, thickness, cover), the chevron's colour
    let (s, face, ring, fg) = match (l.look, hover) {
        (Look::Plain, false) => (Shape::Round(f(6.0)), plain::KEY, Some((plain::LINE, 1.0, 1.0)), plain::TEXT),
        (Look::Plain, true) => (Shape::Round(f(6.0)), plain::ACCENT, None, WHITE),
        (Look::Zzz, false) => (Shape::Pill, zzz::INK, Some((zzz::RIM, f(2.0), 1.0)), zzz::TEXT),
        (Look::Zzz, true) => (Shape::Pill, zzz::ORANGE, Some((zzz::INK, f(2.0), 1.0)), zzz::INK),
        (Look::Genshin, false) => (Shape::Pill, gi::NAVY_HI, Some((gi::GOLD, f(1.5), 0.8)), gi::CREAM),
        (Look::Genshin, true) => (Shape::Pill, gi::CREAM, Some((gi::GOLD, f(1.5), 0.8)), gi::INK),
        (Look::StarRail, false) => (Shape::Pill, hsr::GLASS_HI, Some((WHITE, 1.0, 0.4)), WHITE),
        (Look::StarRail, true) => (Shape::Pill, hsr::PILL, None, hsr::INK),
        (Look::Wuwa, false) => (Shape::Round(f(3.0)), ww::INK, Some((WHITE, 1.0, 0.5)), WHITE),
        (Look::Wuwa, true) => (Shape::Round(f(3.0)), ww::SHEET, None, ww::DARK),
        (Look::Hi3, false) => (Shape::Round(f(4.0)), hi3::CYAN, None, hi3::NAVY),
        (Look::Hi3, true) => (Shape::Round(f(4.0)), hi3::YELLOW, None, hi3::NAVY),
        (Look::Endfield, false) => (Shape::Pill, ef::INK, None, ef::YELLOW),
        (Look::Endfield, true) => (Shape::Pill, ef::YELLOW, Some((ef::INK, f(1.5), 1.0)), ef::INK),
    };
    c.shape(x, y, w, h, s, Paint::Solid(face), 1.0);
    if let Some((rgb, t, a)) = ring { c.ring(x, y, w, h, s, t, rgb, a); }
    c.chevron(x + w / 2.0, y + h / 2.0, f(6.0), dir, f(2.0), fg);
}

/// The mark on the row that is showing, `chk` square at (x, y). `on_pick`: for the picked row's colours.
fn check(c: &mut Canvas, l: &Layout, x: f32, y: f32, on_pick: bool) {
    let f = |v: f32| l.f(v);
    let s = l.chk as f32;
    let tick = |c: &mut Canvas, rgb: Rgb| c.stroke(&[(x + s * 0.28, y + s * 0.53), (x + s * 0.44, y + s * 0.68), (x + s * 0.73, y + s * 0.34)], f(2.6), rgb, 1.0);
    let disc = |c: &mut Canvas, sh: Shape, rgb: Rgb| c.shape(x, y, s, s, sh, Paint::Solid(rgb), 1.0);
    match l.look {
        Look::Plain => tick(c, plain::ACCENT),
        Look::Zzz if on_pick => { disc(c, Shape::Pill, zzz::INK); tick(c, zzz::ORANGE) }
        Look::Zzz => { disc(c, Shape::Pill, zzz::ORANGE); tick(c, zzz::INK) }
        Look::Genshin if on_pick => { disc(c, Shape::Pill, gi::INK); tick(c, gi::CREAM) }
        Look::Genshin => { c.ring(x, y, s, s, Shape::Pill, f(1.5), gi::GOLD, 1.0); tick(c, gi::GOLD) }
        Look::StarRail => { disc(c, Shape::Corners([f(2.0), f(7.0), f(2.0), f(2.0)]), hsr::GOLD); tick(c, hsr::INK) }
        Look::Wuwa => {
            let rgb = if on_pick { ww::GOLD_DK } else { ww::GOLD };
            c.ring(x, y, s, s, Shape::Diamond, f(1.3), rgb, 1.0);
            c.shape(x + s * 0.3, y + s * 0.3, s * 0.4, s * 0.4, Shape::Diamond, Paint::Solid(rgb), 1.0);
        }
        Look::Hi3 => {
            disc(c, Shape::Round(f(4.0)), hi3::YELLOW);
            if on_pick { c.ring(x, y, s, s, Shape::Round(f(4.0)), f(1.5), hi3::NAVY, 0.7); }
            tick(c, hi3::NAVY)
        }
        Look::Endfield => { disc(c, Shape::Pill, ef::INK); tick(c, ef::YELLOW) }
    }
}

/// What a row of a list shows. `badge`: what its picture's place shows when it has no picture.
struct Item { label: String, img: Option<image::RgbaImage>, none: bool, badge: Option<Badge> }

/// A row's mark in place of a picture: a profile's initials (on its colour, when it has one), or the stack of layers
/// the app shows for profiles.
enum Badge { Initials(String, Option<Rgb>), Layers }

/// A row's picture in a shape: the mod's preview, or for "No skin" an empty box with a line through it. `ring`: a line
/// round its edge (colour, thickness, cover). `slash` also draws a badge.
#[allow(clippy::too_many_arguments)]
fn thumb(c: &mut Canvas, it: &Item, x: f32, y: f32, d: f32, s: Shape, hole: Rgb, ring: Option<(Rgb, f32, f32)>, slash: Rgb) {
    c.shape(x, y, d, d, s, Paint::Solid(hole), 1.0);
    if let Some(img) = &it.img { c.picture(x, y, img, s); }
    if it.none {
        let (a, b) = (d * 0.32, d * 0.68);
        c.stroke(&[(x + a, y + b), (x + b, y + a)], (d / 24.0).max(1.5), slash, 1.0);
    }
    match (&it.badge, &it.img) {
        (Some(Badge::Initials(text, tint)), None) => {
            if let Some(rgb) = tint { c.shape(x, y, d, d, s, Paint::Solid(*rgb), 1.0); }
            // dark letters on a light colour, as the app's onColor does
            let ink = match tint {
                Some(t) if 0.299 * t[0] as f32 + 0.587 * t[1] as f32 + 0.114 * t[2] as f32 > 150.0 => hex(0x141414),
                Some(_) => WHITE,
                None => slash,
            };
            let font = Font { face: "Segoe UI", size: (d * 0.4).round() as u32, weight: 700, italic: false, track: 0 };
            c.label(x, y, d, d, text, font, ink, Align::Center, None);
        }
        (Some(Badge::Layers), None) => {
            // three flat diamonds stacked, the lower ones showing as edges under the top one
            let (w, h, t) = (d * 0.56, d * 0.3, (d / 20.0).max(1.5));
            for k in (0..3).rev() {
                let ly = y + d * 0.24 + k as f32 * d * 0.13;
                c.shape(x + (d - w) / 2.0, ly, w, h, Shape::Diamond, Paint::Solid(hole), 1.0);
                c.ring(x + (d - w) / 2.0, ly, w, h, Shape::Diamond, t, slash, 1.0);
            }
        }
        _ => {}
    }
    if let Some((rgb, t, a)) = ring { c.ring(x, y, d, d, s, t, rgb, a); }
}

/// One row of a list at `y`, with its left edge at `x0`. `pick`: as the picked row, drawn alone in the picture's
/// right half and laid over the plain row by live.ini, so it covers what it changes. `room`: how much further from
/// the right its art ends, to leave the scroll bar clear.
#[allow(clippy::too_many_arguments)]
fn row(c: &mut Canvas, l: &Layout, x0: f32, y: f32, it: &Item, pick: bool, room: f32) {
    let f = |v: f32| l.f(v);
    let (w, rh, pad) = (l.w as f32 - room, l.row as f32, l.pad as f32);
    let (tx, ty, td) = (x0 + pad, y + ((l.row - l.thumb) / 2) as f32, l.thumb as f32);
    let (line, la) = l.look.line();
    let fg = if pick { l.look.pick_text() } else if it.none { l.look.dim() } else { l.look.text() };
    let mut shadow = None;
    c.clip(x0, y, x0 + w, y + rh);
    match (l.look, pick) {
        (Look::Plain, false) => {
            c.rect(x0 + pad, y + rh - 1.0, w - 2.0 * pad, 1.0, line, la);
            thumb(c, it, tx, ty, td, Shape::Round(f(6.0)), plain::LINE, None, plain::DIM);
        }
        (Look::Plain, true) => {
            // a soft box with the accent down its left edge
            let (px, py, pw, ph, r) = (x0 + f(6.0), y + f(4.0), w - f(12.0), rh - f(8.0), f(8.0));
            c.shape(px, py, pw, ph, Shape::Round(r), Paint::Solid(plain::ACCENT), 1.0);
            c.clip(px + f(4.0), y, x0 + w, y + rh);
            c.shape(px, py, pw, ph, Shape::Round(r), Paint::Solid(plain::PICK), 1.0);
            c.clip(x0, y, x0 + w, y + rh);
            thumb(c, it, tx, ty, td, Shape::Round(f(6.0)), plain::LINE, None, plain::DIM);
        }
        (Look::Zzz, _) => {
            // chunky pills on the well; the picked one turns orange with a hard shadow and stripes over its right end
            let (px, py, pw, ph) = (x0 + f(15.0), y + f(3.0), w - f(30.0), rh - f(6.0));
            if pick {
                c.shape(px, py + f(3.0), pw, ph, Shape::Pill, Paint::Solid(zzz::INK), 1.0);
                c.shape(px, py, pw, ph, Shape::Pill, Paint::Solid(zzz::ORANGE), 1.0);
                // they start along a stripe and run to the end of the pill, round end included
                let (sw, period, thick) = (f(72.0) + ph / 2.0, f(8.0), f(3.0));
                let sx = px + pw - sw;
                c.each(sx, py, sw, ph, |c, qx, qy, lx, ly| {
                    let inside = (0.5 - Shape::Pill.sd(lx + sx - px, ly, pw, ph)).clamp(0.0, 1.0);
                    if inside <= 0.0 || lx + ly < ph { return; }
                    let d = (((lx + ly) * FRAC_1_SQRT_2).rem_euclid(period) - period / 2.0).abs();
                    let k = (thick / 2.0 - d + 0.5).clamp(0.0, 1.0);
                    if k > 0.0 { c.over(qx, qy, zzz::INK, inside * k * 0.13); }
                });
                c.ring(px, py, pw, ph, Shape::Pill, f(2.0), zzz::INK, 1.0);
            } else {
                c.shape(px, py, pw, ph, Shape::Pill, Paint::Down(zzz::CARD_HI, zzz::CARD_LO), 1.0);
                c.ring(px, py, pw, ph, Shape::Pill, f(2.0), zzz::RING, 1.0);
                shadow = Some((zzz::INK, 0, l.s(1).max(1) as i32));
            }
            thumb(c, it, tx, ty, td, Shape::Pill, zzz::HOLE, Some((zzz::INK, f(2.0), 1.0)), zzz::TEXT3);
        }
        (Look::Genshin, false) => {
            c.rect(x0 + f(22.0), y + rh - 1.0, w - f(44.0), 1.0, line, la);
            thumb(c, it, tx, ty, td, Shape::Pill, gi::HOLE, Some((gi::CREAM, f(1.5), 0.45)), gi::DIM);
        }
        (Look::Genshin, true) => {
            // a cream pill with a thin line around it, the picture in a dark round cap at its left end
            c.ring(x0 + f(11.0), y + f(3.0), w - f(22.0), rh - f(6.0), Shape::Pill, 1.0, gi::CREAM, 0.5);
            c.shape(x0 + f(14.0), y + f(6.0), w - f(28.0), rh - f(12.0), Shape::Pill, Paint::Solid(gi::CREAM), 1.0);
            c.shape(tx - f(3.0), ty - f(3.0), td + f(6.0), td + f(6.0), Shape::Pill, Paint::Solid(gi::CAP), 1.0);
            thumb(c, it, tx, ty, td, Shape::Pill, gi::CAP, None, gi::CREAM);
        }
        (Look::StarRail, _) => {
            // cells with the top right corner cut round; the picked one is a pale plate with a line set inside it
            let (px, py, pw, ph) = (x0 + f(10.0), y + f(4.0), w - f(20.0), rh - f(8.0));
            let cut = Shape::Corners([f(2.0), f(12.0), f(2.0), f(2.0)]);
            if pick {
                c.rect(x0 + f(3.0), y + f(16.0), f(3.0), rh - f(32.0), hsr::ORANGE, 1.0);
                c.shape(px, py, pw, ph, cut, Paint::Down(hsr::PLATE_HI, hsr::PLATE_LO), 1.0);
                c.ring(px + f(3.0), py + f(3.0), pw - f(6.0), ph - f(6.0), Shape::Corners([f(1.0), f(9.0), f(1.0), f(1.0)]), 1.0, hsr::LINE_IN, 1.0);
            } else {
                c.shape(px, py, pw, ph, cut, Paint::Solid(WHITE), 0.05);
                c.ring(px, py, pw, ph, cut, 1.0, WHITE, 0.1);
            }
            let ring = if pick { (hsr::INK, 1.0, 0.3) } else { (WHITE, 1.0, 0.25) };
            thumb(c, it, tx, ty, td, Shape::Corners([f(2.0), f(9.0), f(2.0), f(2.0)]), hsr::HOLE, Some(ring), hsr::TEXT3);
        }
        (Look::Wuwa, false) => {
            c.rect(x0 + pad, y + rh - 1.0, w - 2.0 * pad, 1.0, line, la);
            thumb(c, it, tx, ty, td, Shape::Round(f(3.0)), ww::HOLE, Some((WHITE, 1.0, 0.22)), ww::DIM);
        }
        (Look::Wuwa, true) => {
            // what is picked turns white, with a small gold diamond on its left edge
            c.shape(x0 + f(8.0), y + f(4.0), w - f(16.0), rh - f(8.0), Shape::Round(f(3.0)), Paint::Solid(ww::SHEET), 1.0);
            let d = f(10.0);
            c.shape(x0 + f(8.0) - d / 2.0, y + (rh - d) / 2.0, d, d, Shape::Diamond, Paint::Solid(ww::GOLD), 1.0);
            thumb(c, it, tx, ty, td, Shape::Round(f(3.0)), ww::HOLE, Some((ww::DARK, 1.0, 0.2)), ww::DIM);
        }
        (Look::Hi3, _) => {
            // boxes on the blue, the picked one a white plate with a cyan edge; the picture leans in a white frame, as
            // the cards of the Valkyries do
            let (px, py, pw, ph, r) = (x0 + f(10.0), y + f(3.0), w - f(20.0), rh - f(6.0), Shape::Round(f(3.0)));
            if pick {
                c.shape(px, py, pw, ph, r, Paint::Solid(hi3::PLATE), 1.0);
                c.rect(px, py + f(3.0), f(3.0), ph - f(6.0), hi3::CYAN, 1.0);
            } else {
                c.shape(px, py, pw, ph, r, Paint::Solid(hi3::HOLE), 0.62);
                c.ring(px, py, pw, ph, r, 1.0, hi3::CYAN, 0.3);
            }
            let ring = if pick { (hi3::YELLOW, f(3.0), 1.0) } else { (WHITE, f(2.0), 1.0) };
            thumb(c, it, tx, ty, td, Shape::Slant(td * 0.2), hi3::HOLE, Some(ring), hi3::DIM);
        }
        (Look::Endfield, false) => {
            c.rect(x0 + pad, y + rh - 1.0, w - 2.0 * pad, 1.0, line, la);
            thumb(c, it, tx, ty, td, Shape::Rect, ef::PAPER, None, ef::GREY);
            brackets(c, tx - f(3.0), ty - f(3.0), td + f(6.0), td + f(6.0), f(7.0), f(1.5), ef::INK, 0.75);
        }
        (Look::Endfield, true) => {
            // signal yellow with hazard stripes down its left and brackets on its corners
            let (px, py, pw, ph) = (x0 + f(6.0), y + f(4.0), w - f(12.0), rh - f(8.0));
            c.rect(px, py, pw, ph, ef::YELLOW, 1.0);
            c.stripes(px, py, f(8.0), ph, Shape::Rect, f(6.0), f(3.0), ef::INK, 1.0);
            brackets(c, px, py, pw, ph, f(9.0), f(2.0), ef::INK, 1.0);
            thumb(c, it, tx, ty, td, Shape::Rect, ef::PAPER, None, ef::GREY);
            brackets(c, tx - f(3.0), ty - f(3.0), td + f(6.0), td + f(6.0), f(7.0), f(1.5), ef::INK, 0.9);
        }
    }
    let text_w = (l.chk_x as f32 - room - (l.text_x() + l.s(10)) as f32).max(0.0);
    let font = l.look.row_font(l.s(l.look.row_size()), pick);
    c.label(x0 + l.text_x() as f32, y, text_w, rh, &it.label, font, fg, Align::Left, shadow);
    c.unclip();
}

/// The arrow a key cap shows instead of letters.
fn arrow_of(label: &str) -> Option<Dir> {
    match label { "\u{2190}" => Some(Dir::Left), "\u{2192}" => Some(Dir::Right), "\u{2191}" => Some(Dir::Up), "\u{2193}" => Some(Dir::Down), _ => None }
}

/// The width of a key cap `h` high, at most `max_w`.
fn cap_w(l: &Layout, h: f32, label: &str, max_w: f32) -> f32 {
    if let Some(w) = pad::width(h, label) { return w; }
    if arrow_of(label).is_some() { return h; }
    (text_w(label, l.look.cap_font((h * 0.62).round() as u32)) as f32 + h * 0.7).max(h).min(max_w).round()
}

/// A key cap `h` high at (x, y): the key's name, or an arrow for an arrow key. Returns its width.
#[allow(clippy::too_many_arguments)]
fn cap(c: &mut Canvas, l: &Layout, x: f32, y: f32, h: f32, label: &str, max_w: f32) -> f32 {
    if let Some(w) = pad::draw(c, l, x, y, h, label) { return w; }
    let f = |v: f32| l.f(v);
    let w = cap_w(l, h, label, max_w);
    let s = match l.look {
        Look::Plain => Shape::Round(f(4.0)),
        Look::Wuwa => Shape::Round(f(3.0)),
        Look::Hi3 => Shape::Round(f(3.0)),
        _ => Shape::Pill,
    };
    let mut face = |rgb: Rgb, a: f32| c.shape(x, y, w, h, s, Paint::Solid(rgb), a);
    let fg = match l.look {
        Look::Plain => { face(plain::KEY, 1.0); plain::TEXT }
        Look::Zzz => { face(zzz::TEXT, 1.0); zzz::INK }
        Look::Genshin => { face(gi::CREAM, 1.0); gi::INK }
        Look::StarRail => {
            face(hsr::PILL, 1.0);
            c.ring(x + f(2.0), y + f(2.0), w - f(4.0), h - f(4.0), Shape::Pill, 1.0, hsr::LINE_IN, 1.0);
            hsr::INK
        }
        Look::Wuwa => { c.ring(x, y, w, h, s, 1.0, WHITE, 0.85); WHITE }
        Look::Hi3 => {
            face(hi3::HEAD, 1.0);
            c.ring(x, y, w, h, s, 1.0, hi3::CYAN, 0.8);
            WHITE
        }
        Look::Endfield => { face(ef::PAPER, 1.0); ef::INK }
    };
    match arrow_of(label) {
        Some(d) => c.arrow(x + w / 2.0, y + h / 2.0, h * 0.25, d, f(1.7), fg),
        None => c.label(x, y, w, h, label, l.look.cap_font((h * 0.62).round() as u32), fg, Align::Center, None),
    }
    w
}

/// Where one hint sits in a row of them, from the row's left: each key's cap (its left edge and width), then the word.
struct Spot { keys: Vec<(f32, f32)>, word_x: f32, word_w: f32 }

/// Where a row of hints at most `w` wide and `h` high puts everything, and how much it shrinks to fit (1: not).
fn hint_spots(l: &Layout, w: f32, h: f32, hint: &Hint) -> (f32, Vec<Spot>) {
    let f = |v: f32| l.f(v);
    let (cap_h, size) = (f(22.0).min(h - f(10.0)), l.s(l.look.hint_size()) as f32);
    let font = |k: f32| l.look.hint_font((size * k).round() as u32);
    let width = |k: f32| {
        let items: f32 = hint.iter().map(|(keys, word)| {
            keys.iter().map(|key| cap_w(l, (cap_h * k).round(), key, w) + f(4.0) * k).sum::<f32>() + f(3.0) * k + text_w(word, font(k)) as f32
        }).sum();
        items + f(14.0) * k * hint.len().saturating_sub(1) as f32
    };
    let mut k = 1.0;
    while k > 0.72 && width(k) > w { k -= 0.04; }
    let ch = (cap_h * k).round();
    let mut cx = 0.0;
    let spots = hint.iter().map(|(keys, word)| {
        let keys = keys.iter().map(|key| { let at = (cx, cap_w(l, ch, key, w)); cx += at.1 + f(4.0) * k; at }).collect();
        cx += f(3.0) * k;
        let spot = Spot { keys, word_x: cx, word_w: text_w(word, font(k)) as f32 };
        cx += spot.word_w + f(14.0) * k;
        spot
    }).collect();
    (k, spots)
}

/// Key hints in a footer, from `x` and at most `w` wide: each hint's keys on caps, then its word. Everything
/// shrinks a little when they don't fit.
#[allow(clippy::too_many_arguments)]
fn hint_row(c: &mut Canvas, l: &Layout, x: f32, y: f32, w: f32, h: f32, hint: &Hint) {
    let (k, spots) = hint_spots(l, w, h, hint);
    let font = l.look.hint_font((l.s(l.look.hint_size()) as f32 * k).round() as u32);
    let ch = (l.f(22.0).min(h - l.f(10.0)) * k).round();
    let cy = y + ((h - ch) / 2.0).round();
    for ((keys, word), s) in hint.iter().zip(&spots) {
        for (key, (kx, _)) in keys.iter().zip(&s.keys) { cap(c, l, (x + kx).round(), cy, ch, key, w); }
        let room = w - s.word_x;
        if room <= 0.0 { break; }
        c.label(x + s.word_x, y, (s.word_w + l.f(6.0)).min(room), h, word, font, l.look.words(), Align::Left, None);
    }
}

/// A mod's preview, cut square. None for a remote picture or one that can't be read.
fn thumb_img(preview: &str, size: u32) -> Option<image::RgbaImage> {
    if preview.contains("://") { return None; }
    let img = image::ImageReader::open(preview).ok()?.with_guessed_format().ok()?.decode().ok()?;
    Some(img.resize_to_fill(size, size, image::imageops::FilterType::Triangle).to_rgba8())
}

/// A list's picture: the header and a row per item, each row twice side by side. The left half is the menu as it
/// shows; the right half holds each row as the picked one (and the back button under the mouse), which live.ini
/// lays over the left half.
/// `apart`: live.ini draws the rows in another order (the list of characters, characters on screen first), so Zenless
/// Zone Zero's dot matrix starts again on each row and lines up wherever a row lands.
fn render_rows(l: &Layout, name: &str, back: bool, items: &[Item], apart: bool) -> Canvas {
    let n = items.len() as u32;
    // the header's own part: under it the list's background starts, `gut` above the first row
    let (w, head) = (l.w as f32, (l.head - l.gut) as f32);
    let mut c = Canvas::new(2 * l.w, l.head + l.row * n, [0, 0, 0, 0]);
    if apart && l.look == Look::Zzz {
        body_bg(&mut c, l, head, w, l.gut as f32);
        for i in 0..n { body_bg(&mut c, l, (l.head + i * l.row) as f32, w, l.row as f32); }
    } else {
        body_bg(&mut c, l, head, w, (l.gut + l.row * n) as f32);
    }
    head_bg(&mut c, l, w, head);
    title(&mut c, l, w, head, name, l.s(l.look.title_size()), back);
    if back {
        back_button(&mut c, l, 0.0, false);
        back_button(&mut c, l, w, true);
    }
    // a list longer than the menu gets the scroll bar, and its rows make room for it
    let room = if n > l.vis { l.room as f32 } else { 0.0 };
    for (i, it) in items.iter().enumerate() {
        let y = (l.head + i as u32 * l.row) as f32;
        row(&mut c, l, 0.0, y, it, false, room);
        row(&mut c, l, w, y, it, true, room);
    }
    c
}

pub(crate) fn render_page(p: &Page, l: &Layout, many: bool) -> Canvas {
    let mut items = vec![Item { label: l.words.none.clone(), img: None, none: true, badge: None }];
    items.extend(p.rows.iter().map(|r| Item { label: r.name.clone(), img: r.preview.as_deref().and_then(|p| thumb_img(p, l.thumb)), none: false, badge: None }));
    // with more characters, a back button before the name: left (or a click on the header) goes to the list of them
    render_rows(l, &p.character, many, &items, false)
}

/// The list of characters: a row each, with a picture of one of the character's skins. `profiles`: a last row that
/// opens the profiles.
pub(crate) fn render_list(pages: &[Page], l: &Layout, profiles: bool) -> Canvas {
    let mut items: Vec<Item> = pages.iter().map(|p| Item {
        label: p.character.clone(),
        img: p.rows.iter().find_map(|r| r.preview.as_deref()).and_then(|p| thumb_img(p, l.thumb)),
        none: false,
        badge: None,
    }).collect();
    if profiles { items.push(Item { label: l.words.profiles.clone(), img: None, none: false, badge: Some(Badge::Layers) }); }
    render_rows(l, &l.words.characters, false, &items, true)
}

/// One profile on the Profiles page's picture: its name, a picture to show for it (a file: its own, or one of its
/// character's skins), and its colour ("#rrggbb") behind its initials when it has no picture.
pub(crate) struct ProfileRow { pub name: String, pub picture: Option<String>, pub color: Option<String> }

/// A profile's initials, as the app's avatars show them: the first letter of its first two words.
fn initials(name: &str) -> String { name.split_whitespace().filter_map(|w| w.chars().next()).take(2).flat_map(char::to_uppercase).collect() }

/// The Profiles page: a row per profile with its picture, or its initials on its colour ("Default" gets the layers
/// the app shows for it), with the back button to the list of characters.
pub(crate) fn render_profiles(rows: &[ProfileRow], l: &Layout) -> Canvas {
    let items: Vec<Item> = rows.iter().map(|p| {
        let tint = p.color.as_deref().and_then(|c| c.strip_prefix('#')).filter(|c| c.len() == 6).and_then(|c| u32::from_str_radix(c, 16).ok()).map(hex);
        let plain = p.name.trim().is_empty() || p.name.trim().eq_ignore_ascii_case("default");
        Item {
            label: p.name.clone(),
            img: p.picture.as_deref().and_then(|f| thumb_img(f, l.thumb)),
            none: false,
            badge: Some(if plain { Badge::Layers } else { Badge::Initials(initials(&p.name), tint) }),
        }
    }).collect();
    render_rows(l, &l.words.profiles, true, &items, false)
}

/// How strong the light under a footer's control is while the mouse is over it.
const LIT: f32 = 0.22;

/// Where the footer under the profiles starts in `menu.dds`: after the list's footer and its round corners.
fn prof_foot_v(l: &Layout) -> u32 { 3 * l.foot + 2 * l.round }
/// Where the footers with a controller's buttons start, below all the others: under the skins, the characters and the profiles.
fn pad_feet_v(l: &Layout) -> [u32; 3] { [4, 5, 6].map(|n| n * l.foot + 2 * l.round) }

/// Four strips, twice as wide as the menu: on the right each footer again with every control lit, for the one under the
/// mouse. The footer under a character's skins; then the up and down arrows, the same under the mouse, the
/// check, the check on the picked row and the scroll bar's round ends (`Layout::arrow_u`, `chk_u`, `cap_u`); then the
/// footer under the list of characters; then (after the list's round corners) the footer under the profiles. `pad`: three more, the footers
/// with a controller's buttons.
pub(crate) fn render_chrome(l: &Layout, hint: &Hint, list_hint: &Hint, prof_hint: &Hint, pad: Option<&[Hint; 3]>) -> Canvas {
    let (w, ft) = (l.w as f32, l.foot as f32);
    let mut c = Canvas::new(2 * l.w, l.foot * if pad.is_some() { 7 } else { 4 } + l.round * 2, [0, 0, 0, 0]);
    let room = w - 2.0 * l.pad as f32;
    let gut = l.gut as f32;
    let pads = pad.into_iter().flat_map(|p| pad_feet_v(l).map(|v| v as f32).into_iter().zip(p));
    for (y, h) in [(0.0, hint), (2.0 * ft, list_hint), (prof_foot_v(l) as f32, prof_hint)].into_iter().chain(pads) {
        // the list's background goes on `gut` under the last row, then the footer itself
        if l.gut > 0 { body_bg(&mut c, l, y, w, gut); }
        foot_bg(&mut c, l, y + gut, w, ft - gut);
        for row in 0..ft as u32 {
            let from = (((y as u32 + row) * c.w) * 4) as usize;
            c.px.copy_within(from..from + (l.w * 4) as usize, from + (l.w * 4) as usize);
        }
        // the light lies under the letters, so they stay as sharp as they were
        c.rect(w, y + gut, w, ft - gut, l.look.words(), LIT);
        for x in [0.0, w] { hint_row(&mut c, l, x + l.pad as f32, y + gut, room, ft - gut, h); }
    }
    for hover in [false, true] {
        for (down, dir) in [(false, Dir::Up), (true, Dir::Down)] {
            arrow_tab(&mut c, l, l.arrow_u(down, hover) as f32, ft, dir, hover);
        }
        check(&mut c, l, l.chk_u(hover) as f32, ft, hover);
    }
    if l.cap_h() > 0 {
        // each round end is half of a pill as wide as the bar
        let ((track, ta), (thumb, ha)) = l.look.bar();
        let (bw, ch) = (l.bar_w as f32, l.cap_h() as f32);
        for (is_thumb, rgb, a) in [(false, track, ta), (true, thumb, ha)] {
            for bottom in [false, true] {
                let x = l.cap_u(is_thumb, bottom) as f32;
                c.clip(x, ft, x + bw, ft + ch);
                c.shape(x, if bottom { ft - ch } else { ft }, bw, 2.0 * ch, Shape::Pill, Paint::Solid(rgb), a);
            }
        }
        c.unclip();
    }
    if l.round > 0 {
        // the list's top corners, then its bottom ones: each strip is the end of a well twice as high
        let (r, y) = (l.round as f32, 3.0 * ft);
        c.clip(0.0, y, w, y + r);
        well_corners(&mut c, l, y, w, 2.0 * r, r, true, false);
        c.clip(0.0, y + r, w, y + 2.0 * r);
        well_corners(&mut c, l, y, w, 2.0 * r, r, false, true);
        c.unclip();
    }
    c
}

/// One live skin's keys for the key list the game draws.
pub(crate) struct Sheet { pub n: u32, pub slot: u32, pub name: String, pub rows: Vec<crate::keylist::KeyRow> }

/// The dim note after a key: how it works when that isn't a plain press.
fn key_note(r: &crate::keylist::KeyRow, w: &Words) -> String {
    match r.kind.as_str() {
        "hold" => w.hold.clone(),
        "cycle" if r.options > 2 => w.options.replace("{n}", &r.options.to_string()),
        _ => String::new(),
    }
}

/// The hints in a sheet's footer, and in the picture that says no character on screen has keys. `key` is the key
/// list key as the player reads it ("F8").
pub(crate) fn key_hints(key: &str, w: &Words) -> (Hint, Hint) { (vec![(vec![key.to_string()], w.hide_keys.clone())], vec![(vec![key.to_string()], w.hide_this.clone())]) }

/// A sheet: the mod's name, one row per key (the key, what it changes, a note), and the key that hides it.
pub(crate) fn render_sheet(s: &Sheet, l: &Layout, hint: &Hint) -> Canvas {
    let k = KeyLayout::of(l);
    let h = k.sheet_h(s.rows.len());
    let (w, kh, kr, pad) = (k.w as f32, k.head as f32, k.row as f32, k.pad as f32);
    let fy = (h - k.foot) as f32;
    let mut c = Canvas::new(k.w, h, [0, 0, 0, 0]);
    body_bg(&mut c, l, kh, w, fy - kh);
    head_bg(&mut c, l, w, kh);
    title(&mut c, l, w, kh, &s.name, l.s(17), false);
    let cut = s.rows.len() > KEY_ROWS;
    let shown = if cut { KEY_ROWS - 1 } else { s.rows.len() };
    let (what_x, note_w) = (pad + k.key_w as f32, k.note_w as f32);
    let what_w = w - what_x - note_w - pad;
    let ch = l.f(22.0).min(kr - l.f(8.0)).round();
    let (line, la) = l.look.line();
    for (i, r) in s.rows.iter().take(shown).enumerate() {
        let y = kh + i as f32 * kr;
        cap(&mut c, l, pad, y + ((kr - ch) / 2.0).round(), ch, &r.keys.join(", "), (k.key_w - l.s(8)) as f32);
        c.label(what_x, y, what_w, kr, &r.what, l.look.row_font(l.s(15), false), l.look.text(), Align::Left, None);
        // a longer word in another language gets smaller letters rather than an end cut off
        let (note, room) = (key_note(r, &l.words), note_w - l.f(8.0));
        let mut size = l.s(13);
        while size > l.s(9) && text_w(&note, l.look.hint_font(size)) as f32 > room { size -= 1; }
        c.label(w - pad - note_w + l.f(8.0), y, room, kr, &note, l.look.hint_font(size), l.look.dim(), Align::Left, None);
        c.rect(pad, y + kr - 1.0, w - 2.0 * pad, 1.0, line, la);
    }
    if cut {
        let y = kh + shown as f32 * kr;
        c.label(pad, y, w - 2.0 * pad, kr, &l.words.more_keys.replace("{n}", &(s.rows.len() - shown).to_string()), l.look.row_font(l.s(14), false), l.look.dim(), Align::Left, None);
    }
    if l.look == Look::Zzz { well_corners(&mut c, l, kh, w, fy - kh, l.f(12.0), true, true); }
    foot_bg(&mut c, l, fy, w, k.foot as f32);
    hint_row(&mut c, l, pad, fy, w - 2.0 * pad, k.foot as f32, hint);
    c
}

/// The picture drawn when none of the characters on screen has a sheet.
pub(crate) fn render_no_keys(l: &Layout, hint: &Hint) -> Canvas {
    let k = KeyLayout::of(l);
    let (w, kh, pad) = (k.w as f32, k.head as f32, k.pad as f32);
    let mut c = Canvas::new(k.w, k.none_h(), [0, 0, 0, 0]);
    head_bg(&mut c, l, w, kh);
    let (x, keep) = match l.look {
        Look::Zzz => { let bar = zzz_bar(l, w, kh); (bar.x + (bar.h * 0.5).round(), w - bar.cut + l.f(8.0)) }
        _ => (pad, pad),
    };
    c.label(x, 0.0, w - x - keep, kh, &l.words.no_keys, l.look.row_font(l.s(15), false), l.look.head_text(), Align::Left, None);
    foot_bg(&mut c, l, kh, w, k.foot as f32);
    hint_row(&mut c, l, pad, kh, w - 2.0 * pad, k.foot as f32, hint);
    c
}

/// Write the key list's pictures that changed since last time (hashes in `menukeys.json`), and remove the ones of
/// sheets that are gone. With no sheets every key list file goes. True when a file was written or removed.
pub(crate) fn write_key_assets(dir: &Path, sheets: &[Sheet], l: &Layout, key: &str) -> Result<bool> {
    let mut changed = false;
    let marks = dir.join("menukeys.json");
    let old: HashMap<String, String> = std::fs::read(&marks).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut new: HashMap<String, String> = HashMap::new();
    let mut files: Vec<String> = Vec::new();
    if !sheets.is_empty() {
        let base = base_mark(l);
        let (hint, none_hint) = key_hints(key, &l.words);
        let mark = stamp(&[base.clone(), format!("{none_hint:?}")]);
        let file = dir.join("menukeys.dds");
        if old.get("none") != Some(&mark) || !file.is_file() {
            crate::xxmi::write_atomic(&file, &dds(&render_no_keys(l, &none_hint)))?;
            changed = true;
        }
        new.insert("none".into(), mark);
        files.push("menukeys.dds".into());
        for s in crate::progress::each(sheets) {
            let mut parts = vec![base.clone(), format!("{hint:?}"), s.name.clone()];
            for r in &s.rows { parts.extend([r.keys.join("\u{1}"), r.what.clone(), key_note(r, &l.words)]); }
            let mark = stamp(&parts);
            let id = format!("{}_{}", s.n, s.slot);
            let file = dir.join(format!("menuk{id}.dds"));
            if old.get(&id) != Some(&mark) || !file.is_file() {
                crate::xxmi::write_atomic(&file, &dds(&render_sheet(s, l, &hint)))?;
                changed = true;
            }
            new.insert(id.clone(), mark);
            files.push(format!("menuk{id}.dds"));
        }
    }
    // sheets of skins that aren't live or listed any more
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if name.starts_with("menuk") && name.ends_with(".dds") && !files.contains(&name) && std::fs::remove_file(e.path()).is_ok() { changed = true; }
        }
    }
    if new.is_empty() {
        let _ = std::fs::remove_file(&marks);
    } else if new != old {
        crate::xxmi::write_atomic(&marks, &serde_json::to_vec(&new)?)?;
    }
    Ok(changed)
}

/// A .dds file holding `c` as plain 8-bit RGBA, the one format every loader build reads the same way.
pub(crate) fn dds(c: &Canvas) -> Vec<u8> {
    let mut b = Vec::with_capacity(148 + c.px.len());
    let u = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
    b.extend_from_slice(b"DDS ");
    u(&mut b, 124);
    u(&mut b, 0x100F); // caps, height, width, pitch, pixel format
    u(&mut b, c.h);
    u(&mut b, c.w);
    u(&mut b, c.w * 4);
    u(&mut b, 0);
    u(&mut b, 1);
    for _ in 0..11 { u(&mut b, 0); }
    u(&mut b, 32);
    u(&mut b, 0x4); // the format is named in the DX10 header below
    b.extend_from_slice(b"DX10");
    for _ in 0..5 { u(&mut b, 0); }
    u(&mut b, 0x1000); // a texture
    for _ in 0..4 { u(&mut b, 0); }
    u(&mut b, 28); // R8G8B8A8_UNORM
    u(&mut b, 3); // 2D
    u(&mut b, 0);
    u(&mut b, 1);
    u(&mut b, 0);
    b.extend_from_slice(&c.px);
    b
}

/// The menu as live.ini lays it out over something to see through, for a look at it without the game. `zone` is
/// what the mouse is over (2 the back button, 4 and 5 the up and down arrows) and `fv` which footer shows.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn mock(page: &Canvas, chrome: &Canvas, l: &Layout, rows: u32, top: u32, sel: u32, act: u32, zone: u32, fv: u32) -> Canvas {
    let vis = rows.min(l.vis);
    let m = l.s(24);
    let mut c = Canvas::new(l.w + 2 * m, l.head + vis * l.row + l.foot + 2 * m, [0, 0, 0, 255]);
    for y in 0..c.h {
        for x in 0..c.w {
            let t = (x + y) as f32 / (c.w + c.h) as f32;
            let lift = if (x / 40 + y / 40) % 2 == 0 { 30.0 } else { 0.0 };
            let i = ((y * c.w + x) * 4) as usize;
            for (k, (a, b)) in [(0x2f, 0xe6), (0x5d, 0xb0), (0x8a, 0x7a)].into_iter().enumerate() {
                c.px[i + k] = (a as f32 + (b as f32 - a as f32) * t + lift).min(255.0) as u8;
            }
        }
    }
    let copy = |c: &mut Canvas, from: &Canvas, dx: u32, dy: u32, w: u32, h: u32, u: u32, v: u32| {
        for y in 0..h {
            for x in 0..w {
                let i = (((v + y) * from.w + u + x) * 4) as usize;
                c.over((m + dx + x) as i32, (m + dy + y) as i32, [from.px[i], from.px[i + 1], from.px[i + 2]], from.px[i + 3] as f32 / 255.0);
            }
        }
    };
    copy(&mut c, page, 0, l.head, l.w, vis * l.row, 0, l.head + top * l.row);
    copy(&mut c, page, 0, 0, l.w, l.head, 0, 0);
    if zone == 2 { copy(&mut c, page, 0, 0, l.w, l.head, l.w, 0); }
    if sel >= top && sel < top + vis {
        copy(&mut c, page, 0, l.head + (sel - top) * l.row, l.w, l.row, l.w, l.head + sel * l.row);
    }
    copy(&mut c, chrome, 0, l.head + vis * l.row, l.w, l.foot, 0, fv);
    if l.round > 0 {
        copy(&mut c, chrome, 0, l.head - l.gut, l.w, l.round, 0, 3 * l.foot);
        copy(&mut c, chrome, 0, l.head + l.gut + vis * l.row - l.round, l.w, l.round, 0, 3 * l.foot + l.round);
    }
    let scrolls = rows > vis;
    let chk_x = l.chk_x - if scrolls { l.room } else { 0 };
    if act >= top && act < top + vis {
        copy(&mut c, chrome, chk_x, l.head + (act - top) * l.row + (l.row - l.chk) / 2, l.chk, l.chk, l.chk_u(act == sel), l.foot);
    }
    if scrolls {
        let ((track_rgb, track_a), (thumb_rgb, thumb_a)) = l.look.bar();
        let (track, ch, bt) = (l.track(), l.cap_h(), l.head + l.bar_in);
        let th = (track * vis / rows).max(l.thumb_min());
        let ty = bt + (track - th) * top / (rows - vis);
        let flat = |c: &mut Canvas, y: u32, h: u32, rgb: Rgb, a: f32| c.rect((m + l.bar_x) as f32, (m + y) as f32, l.bar_w as f32, h as f32, rgb, a);
        flat(&mut c, bt + ch, track - 2 * ch, track_rgb, track_a);
        flat(&mut c, ty + ch, th - 2 * ch, thumb_rgb, thumb_a);
        if ch > 0 {
            for (y, thumb, bottom) in [(bt, false, false), (bt + track - ch, false, true), (ty, true, false), (ty + th - ch, true, true)] {
                copy(&mut c, chrome, l.bar_x, y, l.bar_w, ch, l.cap_u(thumb, bottom), l.foot);
            }
        }
        let (up_y, down_y) = l.arrow_y();
        for (down, z, show, y) in [(false, 4, top > 0, up_y), (true, 5, top + vis < rows, down_y + vis * l.row)] {
            if !show { continue; }
            copy(&mut c, chrome, l.arrow_x(), y, l.arw, l.arh, l.arrow_u(down, zone == z), l.foot);
        }
    }
    c
}

// ── the files ──

/// What every picture's stamp starts with: a new version, screen size, look or language makes them all again.
fn base_mark(l: &Layout) -> String { format!("{VERSION}:{}:{:?}:{:?}", l.gen_h, l.look, l.words) }

fn stamp(parts: &[String]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for p in parts { h.update(p.as_bytes()); h.update([0]); }
    hex::encode(&h.finalize()[..12])
}

fn file_mark(path: &str) -> String {
    std::fs::metadata(path).ok().map(|m| {
        let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        format!("{}:{t}", m.len())
    }).unwrap_or_default()
}

/// The menu's own files in the live folder, and the temporary files a write cut short there left behind.
fn is_ours(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    super::options::is_file(&n) || n == "menu.hlsl" || n == "menu.json" || n == "menukeys.json" || (n.starts_with("menu") && n.ends_with(".dds")) || (n.starts_with("menu") && n.ends_with(".bin"))
        || (n.starts_with("menu") && n.ends_with(".gachamod-tmp"))
}

/// Take the menu's files out of the live folder (the menu was turned off, or nothing is live any more).
pub(crate) fn clear(dir: &Path) -> bool {
    let mut any = false;
    let Ok(rd) = std::fs::read_dir(dir) else { return false };
    for e in rd.flatten() {
        if e.file_name().to_str().is_some_and(is_ours) && std::fs::remove_file(e.path()).is_ok() { any = true; }
    }
    any
}

/// Write the shader and every picture that changed since last time. True when a file was written or removed.
/// `profiles`: the Profiles page's rows; with fewer than two there is no page (`IniProfile`).
pub(crate) fn write_assets(dir: &Path, pages: &[Page], profiles: &[ProfileRow], l: &Layout, keys: &HintKeys) -> Result<bool> {
    let mut changed = false;
    let hlsl = dir.join("menu.hlsl");
    if std::fs::read(&hlsl).ok().as_deref() != Some(HLSL.as_bytes()) {
        crate::xxmi::write_atomic(&hlsl, HLSL.as_bytes())?;
        changed = true;
    }
    let marks = dir.join("menu.json");
    let old: HashMap<String, String> = std::fs::read(&marks).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut new: HashMap<String, String> = HashMap::new();
    let prof = profiles.len() > 1;
    let many = pages.len() > 1 || prof;
    let base = base_mark(l);
    let (hint, list_hint) = hints(keys, many, &l.words);
    let prof_hint = profile_hint(keys, &l.words);
    let pad = keys.pad.as_deref().map(|k| footer_parts(k, many, &l.words).map(|p| plain(&p)));

    let mark = stamp(&[base.clone(), format!("{hint:?}"), format!("{list_hint:?}"), format!("{prof_hint:?}"), format!("{pad:?}{}", l.ps)]);
    let file = dir.join("menu.dds");
    if old.get("chrome") != Some(&mark) || !file.is_file() {
        crate::xxmi::write_atomic(&file, &dds(&render_chrome(l, &hint, &list_hint, &prof_hint, pad.as_ref())))?;
        changed = true;
    }
    new.insert("chrome".into(), mark);

    // the list of characters is menu0.dds (group numbers start at 1)
    if many {
        let mut parts = vec![base.clone(), prof.to_string()];
        for p in pages {
            let pic = p.rows.iter().find_map(|r| r.preview.clone()).unwrap_or_default();
            parts.push(p.character.clone());
            parts.push(file_mark(&pic));
            parts.push(pic);
        }
        let mark = stamp(&parts);
        let file = dir.join("menu0.dds");
        if old.get("0") != Some(&mark) || !file.is_file() {
            crate::xxmi::write_atomic(&file, &dds(&render_list(pages, l, prof)))?;
            changed = true;
        }
        new.insert("0".into(), mark);
    }

    for p in crate::progress::each(pages) {
        let mut parts = vec![base.clone(), many.to_string(), p.character.clone()];
        for r in &p.rows {
            parts.push(r.name.clone());
            parts.push(r.preview.clone().unwrap_or_default());
            parts.push(r.preview.as_deref().map(file_mark).unwrap_or_default());
        }
        let mark = stamp(&parts);
        let file = dir.join(format!("menu{}.dds", p.n));
        if old.get(&p.n.to_string()) != Some(&mark) || !file.is_file() {
            crate::xxmi::write_atomic(&file, &dds(&render_page(p, l, many)))?;
            changed = true;
        }
        new.insert(p.n.to_string(), mark);
    }
    let file = dir.join("menuprofiles.dds");
    if prof {
        let mut parts = vec![base.clone()];
        for p in profiles {
            let pic = p.picture.clone().unwrap_or_default();
            parts.extend([p.name.clone(), file_mark(&pic), pic, p.color.clone().unwrap_or_default()]);
        }
        let mark = stamp(&parts);
        if old.get("profiles") != Some(&mark) || !file.is_file() {
            crate::xxmi::write_atomic(&file, &dds(&render_profiles(profiles, l)))?;
            changed = true;
        }
        new.insert("profiles".into(), mark);
    } else if std::fs::remove_file(&file).is_ok() {
        changed = true;
    }
    // pictures of characters that aren't live any more
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            let Some(n) = name.strip_prefix("menu").and_then(|r| r.strip_suffix(".dds")) else { continue };
            if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) && !new.contains_key(n) && std::fs::remove_file(e.path()).is_ok() { changed = true; }
        }
    }
    if new != old { crate::xxmi::write_atomic(&marks, &serde_json::to_vec(&new)?)?; }
    Ok(changed)
}

/// Text drawn by Windows, so any language a mod is named in shows. A look's face is used only when Windows has it and
/// it has every letter of the text; otherwise Segoe UI, which borrows letters it lacks from other fonts.
#[cfg(windows)]
mod gdi {
    use super::Font;
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW, EnumFontFamiliesExW, GdiFlush, GetGlyphIndicesW,
        SelectObject, SetBkMode, SetTextCharacterExtra, SetTextColor, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, DEFAULT_CHARSET,
        DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, GGI_MARK_NONEXISTING_GLYPHS, HDC, HFONT,
        LOGFONTW, OUT_TT_PRECIS, TEXTMETRICW, TRANSPARENT,
    };

    const FALLBACK: &str = "Segoe UI";

    /// Whether Windows has a font family by this name. Asked once per name.
    fn has_face(face: &str) -> bool {
        static SEEN: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
        let seen = SEEN.get_or_init(Default::default);
        if let Some(&v) = seen.lock().unwrap_or_else(|e| e.into_inner()).get(face) { return v; }
        unsafe extern "system" fn found(_: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, hit: LPARAM) -> i32 {
            // SAFETY: `hit` is the address of the bool in `has_face`, alive for the whole enumeration.
            unsafe { *(hit as *mut bool) = true };
            0
        }
        let mut hit = false;
        // SAFETY: the DC is freed before returning; `lf` and `hit` outlive the enumeration.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if !dc.is_null() {
                let mut lf: LOGFONTW = std::mem::zeroed();
                lf.lfCharSet = DEFAULT_CHARSET;
                for (d, c) in lf.lfFaceName.iter_mut().zip(face.encode_utf16().take(31)) { *d = c; }
                EnumFontFamiliesExW(dc, &lf, Some(found), &mut hit as *mut bool as LPARAM, 0);
                DeleteDC(dc);
            }
        }
        seen.lock().unwrap_or_else(|e| e.into_inner()).insert(face.to_string(), hit);
        hit
    }

    fn make(face: &str, f: &Font) -> HFONT {
        let name: Vec<u16> = face.encode_utf16().chain([0]).collect();
        // SAFETY: `name` is NUL-terminated and outlives the call.
        unsafe {
            CreateFontW(-(f.size as i32), 0, 0, 0, f.weight as i32, f.italic as u32, 0, 0, DEFAULT_CHARSET as _, OUT_TT_PRECIS as _, 0,
                ANTIALIASED_QUALITY as _, 0, name.as_ptr())
        }
    }

    /// The font for `wide`: the look's face when Windows has it and it has every letter, else the fallback.
    fn font_for(dc: HDC, wide: &[u16], f: &Font) -> HFONT {
        if f.face != FALLBACK && has_face(f.face) {
            let font = make(f.face, f);
            if !font.is_null() {
                let mut glyphs = vec![0u16; wide.len()];
                // SAFETY: `dc` and `font` are live, and `glyphs` has one entry per unit of `wide`.
                let whole = unsafe {
                    let old = SelectObject(dc, font);
                    let n = GetGlyphIndicesW(dc, wide.as_ptr(), wide.len() as i32, glyphs.as_mut_ptr(), GGI_MARK_NONEXISTING_GLYPHS);
                    SelectObject(dc, old);
                    n != u32::MAX && !glyphs.contains(&0xFFFF)
                };
                if whole { return font; }
                // SAFETY: the font isn't selected into any DC.
                unsafe { DeleteObject(font) };
            }
        }
        make(FALLBACK, f)
    }

    /// How much of each pixel of a `w` by `h` box the text covers (0 to 255), centred top to bottom, and left
    /// aligned or centred.
    pub fn text_mask(s: &str, w: u32, h: u32, f: &Font, center: bool) -> Option<Vec<u8>> {
        let wide: Vec<u16> = s.encode_utf16().collect();
        // SAFETY: every handle is checked before use and freed before returning; `bits` is `w * h * 4` bytes owned
        // by the bitmap, read only while the bitmap is alive.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() { return None; }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w as i32;
            info.bmiHeader.biHeight = -(h as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() { DeleteDC(dc); return None; }
            let old_bmp = SelectObject(dc, bmp);
            let font = font_for(dc, &wide, f);
            let old_font = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT as _);
            SetTextColor(dc, 0x00FF_FFFF);
            SetTextCharacterExtra(dc, f.track);
            let mut rc = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
            let align = if center { DT_CENTER } else { 0 };
            DrawTextW(dc, wide.as_ptr(), wide.len() as i32, &mut rc, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | align);
            GdiFlush();
            let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
            // white text on black: any channel is the coverage
            let mask: Vec<u8> = px.chunks_exact(4).map(|p| p[0].max(p[1]).max(p[2])).collect();
            SelectObject(dc, old_font);
            if !font.is_null() { DeleteObject(font); }
            SelectObject(dc, old_bmp);
            DeleteObject(bmp);
            DeleteDC(dc);
            Some(mask)
        }
    }

    /// How wide the text is in pixels.
    pub fn text_width(s: &str, f: &Font) -> Option<u32> {
        let wide: Vec<u16> = s.encode_utf16().collect();
        // SAFETY: the DC and font are freed before returning.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() { return None; }
            let font = font_for(dc, &wide, f);
            let old = SelectObject(dc, font);
            SetTextCharacterExtra(dc, f.track);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            let ok = DrawTextW(dc, wide.as_ptr(), wide.len() as i32, &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dc, old);
            if !font.is_null() { DeleteObject(font); }
            DeleteDC(dc);
            (ok != 0).then(|| (rc.right - rc.left).max(0) as u32)
        }
    }
}

#[cfg(not(windows))]
mod gdi {
    use super::Font;
    pub fn text_mask(_s: &str, _w: u32, _h: u32, _f: &Font, _center: bool) -> Option<Vec<u8>> { None }
    pub fn text_width(_s: &str, _f: &Font) -> Option<u32> { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    // live.ini always has the sections and variables of who is on screen without a page (live.rs `live_ini`)
    fn sections(pages: &[IniPage], l: &Layout, keys: Option<&Keys>, key_list: Option<&KeyListIni>, profiles: &[IniProfile]) -> String {
        super::sections(pages, l, keys, key_list, profiles) + &watch_sections(&[])
    }
    fn constants(pages: &[IniPage], on: bool, key_list: bool, profiles: &[IniProfile]) -> String { super::constants(pages, on, key_list, profiles) + &watch_constants(&[]) }

    fn pages() -> Vec<IniPage> { vec![IniPage { n: 2, slots: vec![1, 4] }, IniPage { n: 7, slots: vec![3] }] }

    const LOOKS: [Look; 7] = [Look::Zzz, Look::Genshin, Look::StarRail, Look::Wuwa, Look::Hi3, Look::Endfield, Look::Plain];

    /// The keys a menu starts with. `open`: the game binds the menu key itself; `pad`: with a controller's buttons.
    fn keys(open: bool, pad: bool) -> Keys {
        let b = |key: &[&str], xb: &[&str]| key.iter().chain(if pad { xb } else { &[] }).map(|s| s.to_string()).collect::<Vec<_>>();
        let menu_key: &[&str] = if open { &["no_modifiers VK_F7"] } else { &[] };
        Keys {
            open: b(menu_key, if open { &["XB_LEFT_THUMB XB_RIGHT_THUMB"] } else { &[] }),
            up: b(&["VK_UP"], &["XB_DPAD_UP"]), down: b(&["VK_DOWN"], &["XB_DPAD_DOWN"]),
            show: if pad { b(&["VK_RIGHT", "XB_DPAD_RIGHT", "VK_RETURN", "XB_A"], &[]) } else { b(&["VK_RIGHT", "VK_RETURN"], &[]) },
            back: b(&["VK_LEFT"], &["XB_DPAD_LEFT"]), close: b(&[], &["XB_B"]), hints: HintKeys::standard("F7"),
        }
    }

    #[test]
    fn ini_has_the_menu_and_balanced_ifs() {
        let l = Layout::new(1080);
        let t = sections(&pages(), &l, Some(&keys(true, true)), None, &[]);
        assert!(t.contains("[CommandListSeen2]\r\n$s2 = 1\r\n"));
        // a keyboard key and a controller button share a section, and more keys for one thing get the next one
        assert!(t.contains("[KeyMenuShow]\r\ncondition = $open == 1\r\nkey = VK_RIGHT\r\nkey = XB_DPAD_RIGHT\r\nrun = CommandListMenuShow\r\n"));
        assert!(t.contains("[KeyMenuShow2]\r\ncondition = $open == 1\r\nkey = VK_RETURN\r\nkey = XB_A\r\nrun = CommandListMenuShow\r\n"));
        // keys the player picked, and a thing with no key at all
        let own = Keys { up: vec!["W".into()], down: vec!["S".into(), "ctrl VK_J".into(), "XB_LEFT_SHOULDER".into()], close: vec![], ..keys(false, false) };
        let t2 = sections(&pages(), &l, Some(&own), None, &[]);
        assert!(t2.contains("[KeyMenuUp]\r\ncondition = $open == 1\r\nkey = W\r\nrun = CommandListMenuUp\r\n") && !t2.contains("VK_UP"));
        assert!(t2.contains("[KeyMenuDown]\r\ncondition = $open == 1\r\nkey = S\r\nkey = ctrl VK_J\r\nrun = CommandListMenuDown\r\n"));
        assert!(t2.contains("[KeyMenuDown2]\r\ncondition = $open == 1\r\nkey = XB_LEFT_SHOULDER\r\nrun = CommandListMenuDown\r\n"));
        assert!(!t2.contains("[KeyMenuClose]") && !t2.contains("[KeyMenuOpen]"));
        balanced(&t2, &constants(&pages(), true, false, &[]));
        assert!(t.contains("[KeyMenuOpen]\r\nkey = no_modifiers VK_F7\r\nkey = XB_LEFT_THUMB XB_RIGHT_THUMB\r\nrun = CommandListMenuToggle\r\n"));
        // row 2 of the first character is slot 4
        assert!(t.contains("  if $char == 0\r\n    if $sel == 0\r\n      $g2 = 0\r\n    endif\r\n    if $sel == 1\r\n      $g2 = 1\r\n    endif\r\n    if $sel == 2\r\n      $g2 = 4\r\n    endif\r\n    $pick2 = $pick2 + 1\r\n  endif"));
        // page 2 lists the two characters: a row there opens that character, left goes back to it
        assert!(t.contains("[CommandListMenuShow]\r\n; on the list of characters a row opens that character\r\nif $char == 2\r\n  $at = $sel\r\n  run = CommandListMenuWho\r\n  $char = $who\r\n  run = CommandListMenuTurn\r\nelse\r\n"));
        assert!(t.contains("if $char == 2\r\n  $rows = 2\r\n  $act = $here\r\n") && t.contains("[ResourceMenuList]\r\nfilename = menu0.dds\r\n"));
        assert!(t.contains("[KeyMenuList]\r\ncondition = $open == 1\r\nkey = VK_LEFT\r\nkey = XB_DPAD_LEFT\r\nrun = CommandListMenuList\r\n"));
        assert!(t.contains("[ResourceMenuPage7]\r\nfilename = menu7.dds\r\n"));
        assert!(t.contains("post $s7 = 0\r\n"));
        assert!(!t.contains("Keys"), "no key list asked for");
        balanced(&t, &constants(&pages(), true, false, &[]));
    }

    #[test]
    fn ini_draws_the_picked_row_and_marks_from_the_pictures() {
        for look in LOOKS {
            let l = Layout::with_look(1440, look);
            let t = sections(&pages(), &l, Some(&keys(false, false)), None, &[]);
            let (w, head, row, foot) = (l.w, l.head, l.row, l.foot);
            // the picked row comes from the same row of the picture's right half
            assert!(t.contains(&format!("$qy = $y0 + {head} + ($sel - $top) * {row}\r\n$qw = {w}\r\n$qh = {row}\r\n$qu = {w}\r\n$qv = {head} + $who * {row}\r\n")));
            // and the back button under the mouse from its header
            assert!(t.contains(&format!("if $zone == 2\r\n$qx = {}\r\n$qy = $y0\r\n$qw = {w}\r\n$qh = {head}\r\n$qu = {w}\r\n$qv = 0\r\n", l.x0)));
            // the check, in the picked row's colours when it is that row
            let chk = format!("$qx = $cx\r\n$qy = $y0 + {} + ($act - $top) * {row}\r\n$qw = {c}\r\n$qh = {c}\r\n", head + (row - l.chk) / 2, c = l.chk);
            assert!(t.contains(&format!("if $act == $sel\r\n{chk}$qu = {}\r\n$qv = {foot}\r\n", l.chk_u(true))));
            assert!(t.contains(&format!("else\r\n{chk}$qu = {}\r\n$qv = {foot}\r\n", l.chk_u(false))));
            // the check moves in with the rows when the bar shows
            assert!(t.contains(&format!("$cx = {}\r\nif $rows > $vis\r\n  $cx = {}\r\nendif\r\n", l.x0 + l.chk_x, l.x0 + l.chk_x - l.room)));
            // the down arrow lit under the mouse, on the list's bottom edge
            let (_, down_y) = l.arrow_y();
            assert!(t.contains(&format!("if $zone == 5\r\n$qx = {}\r\n$qy = $y0 + {down_y} + $vis * {row}\r\n$qw = {}\r\n$qh = {}\r\n$qu = {}\r\n", l.x0 + l.arrow_x(), l.arw, l.arh, l.arrow_u(true, true))));
            // the footer has no scroll buttons any more: nothing is drawn from the middle strip at the footer's height
            assert!(!t.contains(&format!("$qy = $y0 + {head} + $vis * {row}\r\n$qw = {}\r\n", l.arw)));
            assert!(t.contains("$qflat = 1"));
            balanced(&t, &constants(&pages(), true, false, &[]));
        }
    }

    /// Every section closes the ifs it opens, every list it runs is there, and every variable it uses is declared.
    fn balanced(t: &str, consts: &str) {
        let mut depth = 0i32;
        let mut names = Vec::new();
        for line in t.lines() {
            let s = line.trim();
            if let Some(n) = s.strip_prefix('[') { assert_eq!(depth, 0, "{s}"); names.push(n.trim_end_matches(']').to_string()); }
            if s.starts_with("if ") { depth += 1; }
            if s == "endif" { depth -= 1; }
            assert!(depth >= 0);
        }
        assert_eq!(depth, 0);
        for line in t.lines() {
            let Some(target) = line.trim().strip_prefix("run = ") else { continue };
            assert!(target.starts_with("BuiltIn") || names.iter().any(|n| n == target), "{target} is missing");
        }
        for v in t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '$' || c == '_')).filter(|w| w.starts_with('$')) {
            assert!(v.starts_with("$g") || consts.contains(&format!("global {v} = ")) || consts.contains(&format!("global persist {v} = ")), "{v} isn't declared");
        }
    }

    /// For each line that reads `line`, the conditions of the ifs around it in its section.
    fn under(t: &str, line: &str) -> Vec<Vec<String>> {
        let (mut stack, mut out) = (Vec::<String>::new(), Vec::new());
        for s in t.lines().map(str::trim) {
            if s.starts_with('[') { stack.clear(); }
            if s == line { out.push(stack.clone()); }
            if let Some(c) = s.strip_prefix("if ") { stack.push(c.to_string()); }
            if s == "endif" { stack.pop(); }
        }
        out
    }

    #[test]
    fn the_scroll_bar_shows_only_on_a_long_list() {
        for look in LOOKS {
            for h in [720, 1080, 2160] {
                let l = Layout::with_look(h, look);
                let t = sections(&pages(), &l, Some(&keys(false, false)), None, &[]);
                // every flat rectangle is the bar's, and the thumb, the track's zones and the room for it all wait on a long list
                let mut lines = vec!["$qflat = 1".to_string(), "$zone = 6".into(), "$zone = 7".into(), format!("$th = {} / $rows", l.track() * l.vis), format!("$cx = {}", l.x0 + l.chk_x - l.room)];
                if l.cap_h() > 0 {
                    for (thumb, bottom) in [(false, false), (false, true), (true, false), (true, true)] { lines.push(format!("$qu = {}", l.cap_u(thumb, bottom))); }
                } else {
                    assert!(!t.contains(&format!("$qu = {}", l.cap_u(false, false))), "{look:?} {h}");
                }
                for line in &lines {
                    let found = under(&t, line);
                    assert!(!found.is_empty(), "{look:?} {h}: {line}");
                    assert!(found.iter().all(|c| c.iter().any(|c| c == "$rows > $vis")), "{look:?} {h}: {line} {found:?}");
                }
                // two flat pieces: the track and the thumb, each in the look's own colours
                let ((track, ta), (thumb, ha)) = look.bar();
                let rgb = |c: Rgb, a: f32| format!("$qflat = 1\r\n$qa = {a:.3}\r\n$qr = {:.3}\r\n$qg = {:.3}\r\n$qb = {:.3}\r\n", c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
                assert_eq!(t.matches("$qflat = 1").count(), 2, "{look:?} {h}");
                assert!(t.contains(&rgb(track, ta)) && t.contains(&rgb(thumb, ha)), "{look:?} {h}");
                // the thumb's place follows $top and never runs past the track
                assert!(t.contains(&format!("  $ty = $y0 + {} + ({} - $th) * $top / ($rows - $vis)\r\n", l.head + l.bar_in, l.track())));
                assert!(l.thumb_min() < l.track() && l.bar_x + l.bar_w < l.w, "{look:?} {h}");
                balanced(&t, &constants(&pages(), true, false, &[]));
            }
        }
    }

    #[test]
    fn the_arrows_show_when_rows_are_out_of_view() {
        for look in LOOKS {
            let l = Layout::with_look(1080, look);
            let t = sections(&pages(), &l, Some(&keys(false, false)), None, &[]);
            let (up_y, down_y) = l.arrow_y();
            let up = format!("$qy = $y0 + {up_y}");
            let down = format!("$qy = $y0 + {down_y} + $vis * {}", l.row);
            // the plain one and the lit one each
            for (line, cond) in [(&up, "$top > 0"), (&down, "$top + $vis < $rows"), (&"$zone = 4".to_string(), "$top > 0"), (&"$zone = 5".to_string(), "$top + $vis < $rows")] {
                let found = under(&t, line);
                assert!(!found.is_empty(), "{look:?}: {line}");
                assert!(found.iter().all(|c| c.iter().any(|c| c == cond)), "{look:?}: {line} {found:?}");
            }
            assert_eq!(under(&t, &up).len(), 2);
            assert_eq!(under(&t, &down).len(), 2);
            // where the mouse lights an arrow is where it is drawn
            let ax = l.x0 + l.arrow_x();
            assert!(t.contains(&format!("    if $mx >= {ax} && $mx < {}\r\n      if $top > 0\r\n        if $my >= $y0 + {up_y} && $my < $y0 + {}\r\n", ax + l.arw, up_y + l.arh)));
            assert!(t.contains(&format!("        if $my >= $y0 + {down_y} + $vis * {r} && $my < $y0 + {} + $vis * {r}\r\n          $zone = 5\r\n", down_y + l.arh, r = l.row)));
            // on the list's edges: partly over the header and the footer, mostly over the first and the last row
            assert!(up_y < l.head && up_y + l.arh > l.head && down_y < l.head && down_y + l.arh > l.head, "{look:?}");
        }
    }

    #[test]
    fn a_click_on_an_arrow_or_the_track_pages_the_list() {
        let l = Layout::new(1080);
        let t = sections(&pages(), &l, Some(&keys(false, false)), None, &[]);
        // the same lists the footer's scroll buttons ran: a page less one row, the picked row kept in view
        for (zone, run) in [(4, "PageUp"), (5, "PageDown"), (6, "PageUp"), (7, "PageDown")] {
            assert!(t.contains(&format!("if $zone == {zone}\r\n  run = CommandListMenu{run}\r\nendif\r\n")), "{zone}");
        }
        assert!(t.contains("[CommandListMenuPageUp]\r\n$top = $top - $vis + 1\r\nif $top < 0\r\n  $top = 0\r\nendif\r\n"));
        assert!(t.contains("[CommandListMenuPageDown]\r\n$top = $top + $vis - 1\r\nif $top > $rows - $vis\r\n  $top = $rows - $vis\r\nendif\r\n"));
        // only the left button clicks, and only on something
        assert!(t.contains("[KeyMenuClick]\r\ncondition = $open == 1 && $zone > 0\r\nkey = VK_LBUTTON\r\nrun = CommandListMenuClick\r\n"));
        // the thumb itself is no zone, so a click on it doesn't pick the row under it
        assert!(t.contains("      $zone = 0\r\n      if $my < $ty\r\n        $zone = 6\r\n      endif\r\n      if $my >= $ty + $th\r\n        $zone = 7\r\n"));
    }

    #[test]
    fn every_look_draws_at_small_and_large_sizes() {
        let (hint, list_hint) = hints(&HintKeys::standard("F7"), true, &Words::default());
        for look in LOOKS {
            for h in [720, 2160] {
                let l = Layout::with_look(h, look);
                // the middle strip of menu.dds holds four arrows, two checks and four round ends
                assert!(l.cap_u(true, true) + l.bar_w <= l.w && l.arh <= l.foot && l.cap_h() <= l.foot, "{look:?} {h}");
                let chrome = render_chrome(&l, &hint, &list_hint, &profile_hint(&HintKeys::standard("F7"), &Words::default()), None);
                assert_eq!((chrome.w, chrome.h), (2 * l.w, 4 * l.foot + 2 * l.round));
                for n in [3usize, 12] {
                    let rows: Vec<Row> = (0..n).map(|i| Row { name: format!("Skin {i}"), preview: None }).collect();
                    let p = render_page(&Page { n: 1, character: "Ellen".into(), rows }, &l, true);
                    let total = n as u32 + 1;
                    assert_eq!((p.w, p.h), (2 * l.w, l.head + total * l.row), "{look:?} {h}");
                    if total > l.vis {
                        // the picked rows (the right half, nothing under them) leave the bar's column clear
                        for y in l.head..p.h {
                            for x in l.bar_x.saturating_sub(1)..(l.bar_x + l.bar_w + 1).min(l.w) {
                                assert_eq!(p.px[((y * p.w + l.w + x) * 4 + 3) as usize], 0, "{look:?} {h} ({x}, {y})");
                            }
                        }
                    }
                    // laid out as live.ini does, scrolled to each end
                    let max_top = total.saturating_sub(l.vis);
                    for top in [0, max_top] {
                        let m = mock(&p, &chrome, &l, total, top, top, 0, 4, 0);
                        assert!(m.w > l.w && m.h > l.head);
                    }
                }
                let cast: Vec<Page> = (0..10).map(|i| Page { n: i + 1, character: format!("Character {i}"), rows: vec![] }).collect();
                let list = render_list(&cast, &l, false);
                assert_eq!(list.h, l.head + 10 * l.row);
                mock(&list, &chrome, &l, 10, 2, 5, 1, 5, 2 * l.foot);
            }
        }
    }

    #[test]
    fn one_character_has_no_arrows_and_off_keeps_the_flags() {
        let l = Layout::new(1080);
        let one = vec![IniPage { n: 1, slots: vec![1, 2] }];
        let t = sections(&one, &l, Some(&keys(false, false)), None, &[]);
        assert!(!t.contains("CommandListMenuList") && !t.contains("ResourceMenuList") && !t.contains("[KeyMenuOpen]") && !t.contains("XB_"));
        assert!(!t.contains("$zone == 2"), "no back button to light");
        assert!(t.contains("[CommandListMenuShow]\r\n; show the row the keys are on: row 0 is none of them\r\nif $char == 0\r\n  if $sel == 0\r\n    $g1 = 0\r\n"));
        // the app opens it, and a controller still moves in it
        let t = sections(&one, &l, Some(&keys(false, true)), None, &[]);
        assert!(!t.contains("[KeyMenuOpen]") && t.contains("key = XB_DPAD_UP") && t.contains("[KeyMenuClose]"));
        let off = sections(&one, &l, None, None, &[]);
        assert!(off.contains("[CommandListSeen1]") && off.contains("[CommandListOnScreen]") && !off.contains("$here") && !off.contains("CommandListMenu"));
        assert!(constants(&one, false, false, &[]).contains("global $open = 0") && constants(&one, false, false, &[]).contains("global $s1 = 0"));
    }

    #[test]
    fn games_get_their_look_and_every_look_keeps_to_its_layout() {
        assert_eq!([Look::of("zzz"), Look::of("gi"), Look::of("hsr"), Look::of("ww"), Look::of("hi3"), Look::of("ef")], LOOKS[..6]);
        assert_eq!(Look::of("pgr"), Look::Plain);
        assert_eq!(Layout::for_game(1080, "zzz").look, Look::Zzz);
        for look in LOOKS {
            for h in [720, 1080, 1440, 2160] {
                let l = Layout::with_look(h, look);
                // the middle strip of menu.dds holds two pairs of arrows, two checks and the bar's round ends
                assert!(l.cap_u(true, true) + l.bar_w <= l.w && l.chk <= l.foot, "{look:?} {h}");
                // a row: picture, name, then the check, with room for the name when the rows move in for the bar
                assert!(l.thumb < l.row && l.text_x() + l.s(120) < l.chk_x - l.room && l.chk_x + l.chk < l.w, "{look:?} {h}");
                // the check stays left of the bar
                assert!(l.chk_x - l.room + l.chk < l.bar_x, "{look:?} {h}");
            }
            let l = Layout::with_look(1080, look);
            let rows: Vec<Row> = (0..9).map(|i| Row { name: format!("Skin {i}"), preview: None }).collect();
            let p = render_page(&Page { n: 1, character: "Ellen".into(), rows }, &l, true);
            assert_eq!((p.w, p.h), (2 * l.w, l.head + 10 * l.row), "{look:?}");
            // the right half's header holds only the back button under the mouse
            let bx = l.w + l.pad + back_size(&l) as u32 + l.s(4);
            assert!((bx..2 * l.w).all(|x| p.px[((l.head / 2 * p.w + x) * 4 + 3) as usize] == 0), "{look:?}");
            let (hint, list_hint) = hints(&HintKeys::standard("F7"), true, &Words::default());
            let c = render_chrome(&l, &hint, &list_hint, &profile_hint(&HintKeys::standard("F7"), &Words::default()), None);
            assert_eq!((c.w, c.h), (2 * l.w, 4 * l.foot + 2 * l.round));
            // round corners fit between the header's bar and the first pill, and only where there is a margin
            assert!(l.round == 0 || (l.gut > 0 && l.round >= l.gut && l.round < l.row), "{look:?}");
            let k = KeyLayout::of(&l);
            let s = render_sheet(&Sheet { n: 1, slot: 1, name: "Maid".into(), rows: vec![row("Jacket", "cycle", 3)] }, &l, &key_hints("F8", &Words::default()).0);
            assert_eq!((s.w, s.h), (k.w, k.sheet_h(1)));
        }
    }

    #[cfg(windows)]
    #[test]
    fn text_in_any_language_draws_in_every_look() {
        for look in LOOKS {
            for s in ["夏日泳装", "Été", "Лето", "ELLEN"] {
                let f = look.row_font(18, true);
                let mask = gdi::text_mask(s, 200, 30, &f, false).unwrap();
                assert!(mask.iter().filter(|&&v| v > 128).count() > 20, "{look:?} {s}");
                assert!(text_w(s, f) > 10);
            }
        }
        // a face Windows doesn't have falls back
        let f = Font { face: "No Such Face 9", size: 18, weight: 400, italic: false, track: 0 };
        assert!(gdi::text_mask("Maid", 120, 30, &f, false).unwrap().iter().any(|&v| v > 128));
    }

    fn key_list(key: Option<&str>, pad: bool) -> KeyListIni {
        KeyListIni { sheets: vec![IniSheet { n: 2, slot: 4, h: 200 }, IniSheet { n: 7, slot: 3, h: 104 }], key: key.map(str::to_string), menu: if pad { vec!["XB_Y".into()] } else { vec![] } }
    }

    #[test]
    fn key_list_draws_a_sheet_per_skin_on_screen() {
        let l = Layout::new(1080);
        let k = KeyLayout::of(&l);
        let keys = keys(false, true);
        let t = sections(&pages(), &l, Some(&keys), Some(&key_list(None, true)), &[]);
        assert!(t.contains("[Present]\r\nif $keys == 1\r\n  run = CommandListKeysFrame\r\nendif\r\n"));
        // a sheet shows while its character is on screen wearing that skin, and the next one goes under it
        assert!(t.contains(&format!("  if $v2 == 1 && $g2 == 4\r\n    ps-t100 = ResourceKeys2_4\r\n$qx = $kx\r\n$qy = $ky\r\n$qw = {}\r\n$qh = 200\r\n", k.w)));
        assert!(t.contains(&format!("    $ky = $ky + {}\r\n  endif\r\n  if $v7 == 1 && $g7 == 3\r\n", 200 + k.gap)));
        assert!(t.contains(&format!("  $kx = $ww / $k - {}\r\n  $ky = {}\r\n", k.margin + k.w, k.margin)));
        assert!(t.contains(&format!("  if $ky == {}\r\n    ps-t100 = ResourceKeysNone\r\n", k.margin)) && t.contains("[ResourceKeysNone]\r\nfilename = menukeys.dds\r\n"));
        assert!(t.contains("[ResourceKeys7_3]\r\nfilename = menuk7_3.dds\r\n"));
        assert!(t.contains("[CommandListKeysToggle]\r\n$keys = 1 - $keys\r\n"));
        // the app holds the key, and Y shows it from the skin menu
        assert!(!t.contains("[KeyGachamodKeys]"));
        assert!(t.contains("[KeyMenuKeys]\r\ncondition = $open == 1\r\nkey = XB_Y\r\nrun = CommandListKeysToggle\r\n"));
        balanced(&t, &constants(&pages(), true, true, &[]));
        // the game binds the key itself, and without a controller there is no Y
        let t = sections(&pages(), &l, Some(&keys), Some(&key_list(Some("no_modifiers VK_F8"), false)), &[]);
        assert!(t.contains("[KeyGachamodKeys]\r\nkey = no_modifiers VK_F8\r\nrun = CommandListKeysToggle\r\n") && !t.contains("XB_Y"));
        balanced(&t, &constants(&pages(), true, true, &[]));
        // no sheet, or the menu off: nothing of the key list
        let none = KeyListIni { sheets: vec![], key: Some("no_modifiers VK_F8".into()), menu: vec!["XB_Y".into()] };
        assert!(!sections(&pages(), &l, Some(&keys), Some(&none), &[]).contains("Keys"));
        assert!(!sections(&pages(), &l, None, Some(&key_list(Some("no_modifiers VK_F8"), true)), &[]).contains("Keys"));
    }

    #[test]
    fn every_control_in_the_footer_is_a_button() {
        for look in LOOKS {
            let l = Layout::with_look(1080, look);
            let k = keys(false, false);
            let profiles = vec![IniProfile { id: 5, active: true, picks: vec![] }, IniProfile { id: 6, active: false, picks: vec![] }];
            let t = sections(&pages(), &l, Some(&k), None, &profiles);
            balanced(&t, &constants(&pages(), true, false, &profiles));
            // the skins of a character, the list of characters, the profiles
            let parts = footer_parts(&k.hints, true, &l.words);
            for (page, part) in [(0.0, &parts[0]), (2.0, &parts[1]), (3.0, &parts[2])] {
                let zs = zones(&l, part);
                assert_eq!(zs.iter().map(|z| z.does).collect::<Vec<_>>(), part.iter().flat_map(|p| p.keys.iter().map(|k| k.1)).collect::<Vec<_>>());
                for z in &zs {
                    assert!(z.w >= l.s(20) && z.x + z.w <= l.w, "{look:?}: {} wide at {}", z.w, z.x);
                    let open = || {
                        let mut sim = Sim::new(&t);
                        for (v, x) in [("open", 1.0), ("char", page), ("prof", 5.0), ("sel", 1.0), ("lx", -1.0)] { sim.set(v, x); }
                        sim.run("CommandListMenuFrame");
                        sim
                    };
                    let state = |s: &Sim| ["open", "char", "sel", "top", "g2", "g7", "pn"].map(|v| s.get(v));
                    let mut byclick = open();
                    let y = byclick.get("y0") + (l.head + l.foot / 2 + l.gut / 2) as f64 + byclick.get("vis") * l.row as f64;
                    byclick.set("cursor_x", (l.x0 + z.x + z.w / 2) as f64 / 1920.0);
                    byclick.set("cursor_y", y / 1080.0);
                    byclick.quads.clear();
                    byclick.run("CommandListMenuFrame");
                    assert_eq!(byclick.get("zone"), z.does as u32 as f64, "{look:?} page {page}");
                    assert!(byclick.quads.iter().any(|q| q.u == (l.w + z.x) as f64 && q.w == z.w as f64), "lit under the mouse");
                    byclick.run("CommandListMenuClick");
                    let mut bykey = open();
                    bykey.run(z.does.run());
                    assert_eq!(state(&byclick), state(&bykey), "{look:?} page {page}: {:?}", z.does);
                }
            }
        }
        // one character has no way back, so no button for it
        let one = vec![IniPage { n: 1, slots: vec![1] }];
        assert!(!sections(&one, &Layout::new(1080), Some(&keys(false, false)), None, &[]).contains("$zone = 11"));
    }

    /// The hints a menu starts with, a controller's too.
    fn pad_hints() -> HintKeys {
        HintKeys { pad: Some(Box::new(HintKeys { up: "XB_DPAD_UP".into(), down: "XB_DPAD_DOWN".into(), show: "XB_A".into(), back: "XB_DPAD_LEFT".into(), close: "XB_B".into(), pad: None })), ..HintKeys::standard("F7") }
    }

    #[test]
    fn the_footer_shows_the_buttons_of_what_works_the_menu() {
        for look in LOOKS {
            let l = Layout::with_look(1080, look);
            let k = Keys { hints: pad_hints(), ..keys(true, true) };
            let profiles = vec![IniProfile { id: 5, active: true, picks: vec![] }, IniProfile { id: 6, active: false, picks: vec![] }];
            let t = sections(&pages(), &l, Some(&k), None, &profiles);
            balanced(&t, &constants(&pages(), true, false, &profiles));
            assert!(t.contains("[KeyMenuPad]\r\ncondition = $open == 1\r\nkey = XB_DPAD_UP\r\nkey = XB_DPAD_DOWN\r\nrun = CommandListMenuPad\r\n"));
            assert!(t.contains("[KeyMenuPadOpen]\r\nkey = XB_LEFT_THUMB XB_RIGHT_THUMB\r\nrun = CommandListMenuPad\r\n") && t.contains("[KeyMenuBoardOpen]\r\nkey = no_modifiers VK_F7\r\n"));
            for (page, plain_v, n) in [(0.0, 0, 0), (2.0, 2 * l.foot, 1), (3.0, prof_foot_v(&l), 2)] {
                let mut sim = Sim::new(&t);
                for (v, x) in [("open", 1.0), ("char", page), ("prof", 5.0), ("cursor_x", 0.9), ("cursor_y", 0.5)] { sim.set(v, x); }
                let foot = |s: &mut Sim| { s.quads.clear(); s.run("CommandListMenuFrame"); s.quads.iter().find(|q| q.u == 0.0 && q.h == l.foot as f64 && q.w == l.w as f64 && q.v == s.get("fv")).expect("a footer").v };
                assert_eq!(foot(&mut sim), plain_v as f64, "{look:?} page {page}: keys until a button is pressed");
                sim.run("CommandListMenuPad");
                for _ in 0..3 { assert_eq!(foot(&mut sim), pad_feet_v(&l)[n] as f64, "{look:?} page {page}: a mouse that lies still changes nothing"); }
                sim.set("cursor_x", 0.91);
                sim.run("CommandListMenuFrame");
                assert_eq!(foot(&mut sim), plain_v as f64, "the mouse moved");
                sim.run("CommandListMenuPad");
                sim.run("CommandListMenuBoard");
                assert_eq!(foot(&mut sim), plain_v as f64, "a key");
            }
        }
        // no controller works the menu: none of it is there
        let t = sections(&pages(), &Layout::new(1080), Some(&keys(true, false)), None, &[]);
        assert!(!t.contains("CommandListMenuPad\r\n") && !t.contains("$pad"));
    }

    #[test]
    fn a_controllers_buttons_are_drawn_in_every_look() {
        for look in LOOKS {
            let mut l = Layout::with_look(1080, look);
            let feet = |l: &Layout| {
                let (hint, list_hint) = hints(&pad_hints(), true, &l.words);
                let pad = footer_parts(pad_hints().pad.as_ref().unwrap(), true, &l.words).map(|p| plain(&p));
                let c = render_chrome(l, &hint, &list_hint, &profile_hint(&pad_hints(), &l.words), Some(&pad));
                assert_eq!(c.h, 7 * l.foot + 2 * l.round);
                let strip = |v: u32| c.px[(v * c.w * 4) as usize..((v + l.foot) * c.w * 4) as usize].to_vec();
                pad_feet_v(l).map(strip)
            };
            let xbox = feet(&l);
            l.ps = true;
            let ps = feet(&l);
            for (a, b) in xbox.iter().zip(&ps) { assert!(a != b && a.iter().any(|p| *p > 0), "{look:?}: PlayStation's are others"); }
            // every button fits its box and has something on it
            let h = l.f(22.0);
            for b in ["XB_A", "XB_B", "XB_X", "XB_Y", "XB_DPAD_UP", "XB_DPAD_LEFT", "XB_LEFT_SHOULDER", "XB_RIGHT_TRIGGER", "XB_LEFT_THUMB", "XB_START", "XB_BACK", "XB_LEFT_SHOULDER XB_A"] {
                let w = cap_w(&l, h, b, 1e4);
                let mut c = Canvas::new(w.ceil() as u32 + 8, h.ceil() as u32 + 8, [0, 0, 0, 0]);
                assert_eq!(cap(&mut c, &l, 4.0, 4.0, h, b, 1e4), w, "{look:?} {b}");
                let edge = |x: u32, y: u32| x < 3 || y < 3 || x + 3 >= c.w || y + 3 >= c.h;
                let mut colours = std::collections::HashSet::new();
                for (i, p) in c.px.chunks(4).enumerate() { let (x, y) = (i as u32 % c.w, i as u32 / c.w); assert!(p[3] == 0 || !edge(x, y), "{look:?} {b} leaves its box"); if p[3] == 255 { colours.insert([p[0], p[1], p[2]]); } }
                assert!(colours.len() > 1, "{look:?} {b} is blank");
            }
        }
    }

    /// The footers as pictures to look at (GM_LOOK: a folder), each look with Xbox's and PlayStation's buttons.
    #[test]
    #[ignore]
    fn footers_to_look_at() {
        let Some(dir) = std::env::var_os("GM_LOOK").map(std::path::PathBuf::from) else { return };
        for look in LOOKS { for ps in [false, true] {
            let l = Layout { ps, ..Layout::with_look(1440, look) };
            let (hint, list_hint) = hints(&pad_hints(), true, &l.words);
            let pad = footer_parts(pad_hints().pad.as_ref().unwrap(), true, &l.words).map(|p| plain(&p));
            let mut c = render_chrome(&l, &hint, &list_hint, &profile_hint(&pad_hints(), &l.words), Some(&pad));
            // and every button there is, under them
            let (mut all, h) = (Canvas::new(c.w, 80, [90, 90, 100, 255]), 44.0);
            let mut x = 8.0;
            for b in ["XB_A", "XB_B", "XB_X", "XB_Y", "XB_DPAD_UP", "XB_DPAD_RIGHT", "XB_LEFT_SHOULDER", "XB_RIGHT_SHOULDER", "XB_LEFT_TRIGGER", "XB_RIGHT_TRIGGER", "XB_LEFT_THUMB", "XB_BACK", "XB_START"] { x += cap(&mut all, &l, x, 18.0, h, b, 1e4) + 8.0; }
            c.px.extend_from_slice(&all.px);
            image::save_buffer(dir.join(format!("foot-{look:?}-{}.png", if ps { "ps" } else { "xbox" })), &c.px, c.w, c.h + 80, image::ColorType::Rgba8).unwrap();
        } }
    }

    #[test]
    fn a_click_on_a_sheets_footer_hides_the_key_list() {
        let l = Layout::new(1080);
        let k = KeyLayout::of(&l);
        let t = sections(&pages(), &l, Some(&keys(false, false)), Some(&key_list(None, false)), &[]);
        assert!(t.contains("[KeyGachamodKeysClick]\r\ncondition = $keys == 1 && $kz == 1\r\nkey = VK_LBUTTON\r\nrun = CommandListKeysToggle\r\n"));
        let mut sim = Sim::new(&t);
        for (v, x) in [("v2", 1.0), ("g2", 4.0), ("keys", 1.0)] { sim.set(v, x); }
        sim.set("cursor_x", (1920 - k.margin - k.w / 2) as f64 / 1920.0);
        for (y, hit) in [(k.margin + 100, 0.0), (k.margin + 200 - k.foot / 2, 1.0), (k.margin + 210, 0.0)] {
            sim.set("cursor_y", y as f64 / 1080.0);
            sim.run("CommandListKeysFrame");
            assert_eq!(sim.get("kz"), hit, "at {y}");
        }
    }

    #[test]
    fn the_drawn_key_list_never_misses_a_skin_that_is_on() {
        let l = Layout::new(1080);
        let k = KeyLayout::of(&l);
        let cast = vec![IniPage { n: 2, slots: vec![1, 4] }, IniPage { n: 7, slots: vec![3] }, IniPage { n: 9, slots: vec![1] }];
        let sheets = |h: u32| KeyListIni { sheets: vec![IniSheet { n: 2, slot: 1, h: 100 }, IniSheet { n: 2, slot: 4, h: 200 }, IniSheet { n: 7, slot: 3, h: 104 }, IniSheet { n: 9, slot: 1, h }], key: None, menu: vec![] };
        let shown = |h: u32, on: &[u32], last: f64| {
            let t = sections(&cast, &l, Some(&keys(false, false)), Some(&sheets(h)), &[]);
            balanced(&t, &constants(&cast, true, true, &[]));
            let mut sim = Sim::new(&t);
            for (v, x) in [("g2", 4.0), ("g7", 3.0), ("g9", 1.0), ("ls", last)] { sim.set(v, x); }
            for n in on { sim.set(&format!("v{n}"), 1.0); }
            sim.run("CommandListKeysFrame");
            sim.quads.iter().map(|q| q.h as u32).collect::<Vec<_>>()
        };
        // someone on screen: their sheets
        assert_eq!(shown(90, &[7], 7.0), vec![104]);
        assert_eq!(shown(90, &[7, 2], 7.0), vec![200, 104]);
        // nobody: the picture that says so, then every skin that is on (not the standby one), the one seen last first
        assert_eq!(shown(90, &[], 7.0), vec![k.none_h(), 104, 200, 90]);
        assert_eq!(shown(90, &[], 0.0), vec![k.none_h(), 200, 104, 90]);
        // one that doesn't fit under the others is left out
        assert_eq!(shown(900, &[], 7.0), vec![k.none_h(), 104, 200]);
    }

    fn row(what: &str, kind: &str, options: u32) -> crate::keylist::KeyRow {
        crate::keylist::KeyRow { keys: vec!["F6".into()], what: what.into(), kind: kind.into(), options, on_screen: true, ..Default::default() }
    }

    #[test]
    fn key_sheets_are_written_once_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let l = Layout::new(1080);
        let k = KeyLayout::of(&l);
        let sheets = vec![Sheet { n: 3, slot: 1, name: "Maid".into(), rows: vec![row("Jacket", "cycle", 3), row("Glow", "hold", 0)] }];
        assert!(write_key_assets(dir.path(), &sheets, &l, "F8").unwrap());
        assert!(dir.path().join("menuk3_1.dds").is_file() && dir.path().join("menukeys.dds").is_file() && dir.path().join("menukeys.json").is_file());
        assert!(!write_key_assets(dir.path(), &sheets, &l, "F8").unwrap());
        // another key in the footer makes it again
        assert!(write_key_assets(dir.path(), &sheets, &l, "F9").unwrap());
        // so does another game's look
        assert!(write_key_assets(dir.path(), &sheets, &Layout::for_game(1080, "zzz"), "F9").unwrap());
        // a long list is cut, and its picture is as high as the ini says
        let many: Vec<_> = (0..20).map(|i| row(&format!("Part {i}"), "toggle", 2)).collect();
        assert_eq!(render_sheet(&Sheet { n: 3, slot: 1, name: "Maid".into(), rows: many.clone() }, &l, &key_hints("F8", &Words::default()).0).h, k.sheet_h(many.len()));
        assert_eq!(k.sheet_h(many.len()), k.head + 14 * k.row + k.foot);
        // a sheet that's gone loses its picture, and no sheets take every key list file away
        let other = vec![Sheet { n: 4, slot: 2, name: "Coat".into(), rows: many }];
        assert!(write_key_assets(dir.path(), &other, &l, "F8").unwrap());
        assert!(!dir.path().join("menuk3_1.dds").exists() && dir.path().join("menuk4_2.dds").is_file());
        // the menu's own pictures are left alone
        std::fs::write(dir.path().join("menu4.dds"), b"x").unwrap();
        assert!(write_key_assets(dir.path(), &[], &l, "F8").unwrap());
        let left: Vec<String> = std::fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert_eq!(left, vec!["menu4.dds".to_string()]);
        assert_eq!(key_note(&row("Jacket", "cycle", 2), &Words::default()), "");
        assert_eq!(key_note(&row("Jacket", "cycle", 5), &Words::default()), "5 options");
    }

    #[test]
    fn dds_reads_back() {
        let mut c = Canvas::new(3, 2, [10, 20, 30, 255]);
        c.fill(1, 1, 1, 1, [200, 100, 50, 128]);
        let bytes = dds(&c);
        let d = image_dds::ddsfile::Dds::read(&bytes[..]).unwrap();
        let img = image_dds::image_from_dds(&d, 0).unwrap();
        assert_eq!((img.width(), img.height()), (3, 2));
        assert_eq!(img.get_pixel(0, 0).0, [10, 20, 30, 255]);
        assert_eq!(img.get_pixel(1, 1).0, [200, 100, 50, 128]);
    }

    #[test]
    fn files_are_written_once() {
        let dir = tempfile::tempdir().unwrap();
        let l = Layout::new(1080);
        let pages = vec![Page { n: 3, character: "Ellen".into(), rows: vec![Row { name: "Maid".into(), preview: None }] }];
        assert!(write_assets(dir.path(), &pages, &[], &l, &HintKeys::standard("F7")).unwrap());
        assert!(dir.path().join("menu.hlsl").is_file() && dir.path().join("menu3.dds").is_file() && dir.path().join("menu.dds").is_file());
        assert!(!write_assets(dir.path(), &pages, &[], &l, &HintKeys::standard("F7")).unwrap());
        assert!(!dir.path().join("menu0.dds").exists(), "one character has no list of characters");
        // a renamed skin makes its page again; a character that left loses its picture
        let renamed = vec![Page { n: 4, character: "Ellen".into(), rows: vec![Row { name: "Maid 2".into(), preview: None }] }];
        assert!(write_assets(dir.path(), &renamed, &[], &l, &HintKeys::standard("F7")).unwrap());
        assert!(!dir.path().join("menu3.dds").exists() && dir.path().join("menu4.dds").is_file());
        // a second character brings the list, and leaving takes it away again
        let two = vec![Page { n: 4, character: "Ellen".into(), rows: vec![] }, Page { n: 5, character: "Anby".into(), rows: vec![] }];
        assert!(write_assets(dir.path(), &two, &[], &l, &HintKeys::standard("F7")).unwrap() && dir.path().join("menu0.dds").is_file());
        assert!(write_assets(dir.path(), &renamed, &[], &l, &HintKeys::standard("F7")).unwrap() && !dir.path().join("menu0.dds").exists());
        // a write cut short left its temporary file, which goes too; anything else in the folder stays
        std::fs::write(dir.path().join("menu4.dds.gachamod-tmp"), b"x").unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"mine").unwrap();
        assert!(clear(dir.path()));
        let left: Vec<String> = std::fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert_eq!(left, vec!["notes.txt".to_string()]);
    }

    /// The window saves the words in the app's language: every picture is made again with them, and the ones it didn't
    /// save stay English.
    #[test]
    fn the_words_are_in_the_apps_language() {
        let db = crate::db::Db::memory().unwrap();
        assert_eq!(Words::saved(&db), Words::default());
        let (dir, mut l) = (tempfile::tempdir().unwrap(), Layout::new(1080));
        let pages = |n: &str| vec![Page { n: 3, character: n.into(), rows: vec![Row { name: "Maid".into(), preview: None }] }, Page { n: 4, character: "Anby".into(), rows: vec![] }];
        let sheets = [Sheet { n: 3, slot: 1, name: "Maid".into(), rows: vec![row("Jacket", "cycle", 5)] }];
        let write = |l: &Layout| (write_assets(dir.path(), &pages("Ellen"), &[], l, &HintKeys::standard("F7")).unwrap(), write_key_assets(dir.path(), &sheets, l, "F8").unwrap());
        assert_eq!((write(&l), write(&l)), ((true, true), (false, false)));
        let marks = || ["menu.json", "menukeys.json"].map(|f| serde_json::from_slice::<HashMap<String, String>>(&std::fs::read(dir.path().join(f)).unwrap()).unwrap());
        let english = marks();
        db.set_setting("menu.words", r#"{"none":"なし","options":"オプション{n}個","hideKeys":"キーを隠す"}"#).unwrap();
        l.words = Words::saved(&db);
        assert_eq!((l.words.none.as_str(), l.words.close.as_str()), ("なし", "close"));
        assert_eq!(key_note(&row("Jacket", "cycle", 5), &l.words), "オプション5個");
        assert_eq!((write(&l), write(&l)), ((true, true), (false, false)));
        for (was, now) in english.iter().zip(marks()) { assert!(now.len() == was.len() && now.iter().all(|(k, v)| was[k] != *v), "{now:?}"); }
    }

    #[test]
    fn unchanged_pictures_keep_their_files() {
        // a sync with nothing new writes nothing: the files keep their time
        let dir = tempfile::tempdir().unwrap();
        let l = Layout::new(1080);
        let pages = vec![Page { n: 3, character: "Ellen".into(), rows: vec![Row { name: "Maid".into(), preview: None }] }];
        write_assets(dir.path(), &pages, &[], &l, &HintKeys::standard("F7")).unwrap();
        let times = || -> Vec<_> { ["menu.hlsl", "menu.json", "menu.dds", "menu3.dds"].iter().map(|f| std::fs::metadata(dir.path().join(f)).unwrap().modified().unwrap()).collect() };
        let before = times();
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(!write_assets(dir.path(), &pages, &[], &l, &HintKeys::standard("F7")).unwrap());
        assert_eq!(times(), before);
    }

    /// A rectangle the menu drew: where, how big, and from where in the bound picture.
    #[derive(Debug, Clone, Copy)]
    struct Quad { y: f64, w: f64, h: f64, u: f64, v: f64 }

    /// Runs live.ini's lists the way 3DMigoto does for the lines the menu writes: assignments, ifs, runs and `post`.
    /// Variables are kept without their `$`; the loader's own values (`cursor_x`, `window_width`) go in by name.
    struct Sim { secs: HashMap<String, Vec<String>>, vars: HashMap<String, f64>, quads: Vec<Quad>, post: Vec<String> }

    impl Sim {
        fn new(ini: &str) -> Self {
            let (mut secs, mut cur) = (HashMap::<String, Vec<String>>::new(), String::new());
            for s in ini.lines().map(str::trim) {
                if let Some(n) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                    secs.insert(n.to_string(), Vec::new());
                    cur = n.to_string();
                } else if !s.is_empty() && !s.starts_with(';') {
                    if let Some(v) = secs.get_mut(&cur) { v.push(s.to_string()); }
                }
            }
            let mut sim = Sim { secs, vars: HashMap::new(), quads: Vec::new(), post: Vec::new() };
            sim.set("window_width", 1920.0);
            sim.set("window_height", 1080.0);
            sim
        }
        fn get(&self, v: &str) -> f64 { self.vars.get(v).copied().unwrap_or(0.0) }
        fn set(&mut self, v: &str, x: f64) { self.vars.insert(v.to_string(), x); }
        fn run(&mut self, name: &str) {
            let lines = self.secs.get(name).unwrap_or_else(|| panic!("no [{name}]")).clone();
            // each open if: whether the lines around it run, whether a branch was taken, whether this branch runs
            let mut stack: Vec<(bool, bool, bool)> = Vec::new();
            for s in &lines {
                let on = stack.last().is_none_or(|f| f.2);
                if let Some(c) = s.strip_prefix("if ") {
                    let a = on && self.eval(c) != 0.0;
                    stack.push((on, a, a));
                } else if let Some(c) = s.strip_prefix("else if ") {
                    let (p, t, _) = *stack.last().unwrap();
                    let a = p && !t && self.eval(c) != 0.0;
                    *stack.last_mut().unwrap() = (p, t || a, a);
                } else if s == "else" {
                    let (p, t, _) = *stack.last().unwrap();
                    *stack.last_mut().unwrap() = (p, true, p && !t);
                } else if s == "endif" {
                    stack.pop();
                } else if !on {
                } else if let Some(p) = s.strip_prefix("post ") {
                    self.post.push(p.to_string());
                } else if let Some(t) = s.strip_prefix("run = ") {
                    if t == "CustomShaderMenuQuad" {
                        self.quads.push(Quad { y: self.get("qy"), w: self.get("qw"), h: self.get("qh"), u: self.get("qu"), v: self.get("qv") });
                    } else if !t.starts_with("BuiltIn") {
                        self.run(t);
                    }
                } else {
                    self.assign(s);
                }
            }
            assert!(stack.is_empty(), "[{name}] leaves an if open");
        }
        fn assign(&mut self, s: &str) {
            let Some((name, e)) = s.strip_prefix('$').and_then(|v| v.split_once('=')) else { return };
            let x = self.eval(e);
            self.set(name.trim(), x);
        }
        /// One frame: [Present], then its `post` lines.
        fn frame(&mut self) {
            self.post.clear();
            self.run("Present");
            for p in std::mem::take(&mut self.post) { self.assign(&p); }
        }
        fn eval(&self, e: &str) -> f64 {
            let mut toks = Vec::new();
            let cs: Vec<char> = e.chars().collect();
            let mut i = 0;
            while i < cs.len() {
                let c = cs[i];
                if c.is_whitespace() { i += 1; continue; }
                let two: String = cs[i..(i + 2).min(cs.len())].iter().collect();
                if ["==", "!=", "<=", ">=", "&&", "||"].contains(&two.as_str()) { toks.push(two); i += 2; continue; }
                let start = i;
                if c.is_ascii_alphanumeric() || c == '$' || c == '_' || c == '.' {
                    while i < cs.len() && (cs[i].is_ascii_alphanumeric() || cs[i] == '$' || cs[i] == '_' || cs[i] == '.') { i += 1; }
                } else {
                    i += 1;
                }
                toks.push(cs[start..i].iter().collect());
            }
            let mut at = 0;
            let v = self.or(&toks, &mut at);
            assert_eq!(at, toks.len(), "can't read {e}");
            v
        }
        fn or(&self, t: &[String], i: &mut usize) -> f64 {
            let mut v = self.and(t, i);
            while t.get(*i).is_some_and(|s| s == "||") { *i += 1; let r = self.and(t, i); v = (v != 0.0 || r != 0.0) as u8 as f64; }
            v
        }
        fn and(&self, t: &[String], i: &mut usize) -> f64 {
            let mut v = self.cmp(t, i);
            while t.get(*i).is_some_and(|s| s == "&&") { *i += 1; let r = self.cmp(t, i); v = (v != 0.0 && r != 0.0) as u8 as f64; }
            v
        }
        fn cmp(&self, t: &[String], i: &mut usize) -> f64 {
            let a = self.add(t, i);
            let Some(op) = t.get(*i).filter(|s| ["==", "!=", "<", "<=", ">", ">="].contains(&s.as_str())).cloned() else { return a };
            *i += 1;
            let b = self.add(t, i);
            let r = match op.as_str() { "==" => a == b, "!=" => a != b, "<" => a < b, "<=" => a <= b, ">" => a > b, _ => a >= b };
            r as u8 as f64
        }
        fn add(&self, t: &[String], i: &mut usize) -> f64 {
            let mut v = self.mul(t, i);
            while let Some(op) = t.get(*i).filter(|s| *s == "+" || *s == "-").cloned() {
                *i += 1;
                let r = self.mul(t, i);
                v = if op == "+" { v + r } else { v - r };
            }
            v
        }
        fn mul(&self, t: &[String], i: &mut usize) -> f64 {
            let mut v = self.atom(t, i);
            while let Some(op) = t.get(*i).filter(|s| *s == "*" || *s == "/").cloned() {
                *i += 1;
                let r = self.atom(t, i);
                v = if op == "*" { v * r } else { v / r };
            }
            v
        }
        fn atom(&self, t: &[String], i: &mut usize) -> f64 {
            let s = t[*i].clone();
            *i += 1;
            match s.as_str() {
                "-" => -self.atom(t, i),
                "(" => { let v = self.or(t, i); assert_eq!(t[*i], ")"); *i += 1; v }
                _ => s.parse::<f64>().unwrap_or_else(|_| self.get(s.trim_start_matches('$'))),
            }
        }
    }

    #[test]
    fn the_flags_are_there_with_the_menu_off_and_on() {
        let l = Layout::new(1080);
        for menu in [None, Some(keys(false, false))] {
            let t = sections(&pages(), &l, menu.as_ref(), None, &[]);
            let c = constants(&pages(), menu.is_some(), false, &[]);
            // saved, so the app can read it; the frame's flag and the count are not
            assert!(c.contains("global persist $o2 = 0\r\n") && c.contains("global persist $o7 = 0\r\n") && c.contains("global $h7 = 0\r\n"));
            assert!(!c.contains("global persist $s") && !c.contains("global persist $h"));
            // the one that came on screen last is saved too, and what the last run saved is cleared once it loads
            assert!(c.contains("global persist $last = 0\r\n") && c.contains("post $o2 = 0\r\npost $o7 = 0\r\n"), "{c}");
            assert!(t.contains("[Present]\r\n") && t.contains("run = CommandListOnScreen\r\npost $s2 = 0\r\npost $s7 = 0\r\n"), "{t}");
            assert!(t.contains("[CommandListOnScreen]\r\n; v<group>") && t.contains(&format!("if $v7 == 0\r\n  if $s7 == 1\r\n    $h7 = $h7 + 2\r\n  else if $h7 > 0\r\n    $h7 = $h7 - 1\r\n  endif\r\n  if $h7 >= {}\r\n    $v7 = 1\r\n    $h7 = 0\r\n    $ls = 7\r\n  endif\r\nelse\r\n  if $s7 == 1\r\n    $h7 = 0\r\n  else\r\n    $h7 = $h7 + 1\r\n  endif\r\n  if $h7 >= {HOLD}\r\n    $v7 = 0\r\n", 2 * HOLD_ON)), "{t}");
            assert!(c.contains("global persist $told = 0\r\n") && c.contains("post $ls = $last\r\n") && !c.contains("persist $v") && !c.contains("persist $ls"));
            balanced(&t, &c);
        }
    }

    #[test]
    fn on_screen_follows_the_flag_after_the_hold() {
        let l = Layout::new(1080);
        for menu in [None, Some(keys(false, false))] {
            let mut sim = Sim::new(&sections(&pages(), &l, menu.as_ref(), None, &[]));
            let seen = |sim: &mut Sim, frames: u32| for _ in 0..frames { sim.set("s7", 1.0); sim.frame(); };
            let gone = |sim: &mut Sim, frames: u32| for _ in 0..frames { sim.frame(); };
            seen(&mut sim, HOLD_ON - 1);
            assert_eq!(sim.get("v7"), 0.0, "not yet");
            assert_eq!(sim.get("s7"), 0.0, "the flag clears after each frame");
            // a frame out of view takes one off the count, so it takes a frame more
            gone(&mut sim, 1);
            seen(&mut sim, 1);
            assert_eq!(sim.get("v7"), 0.0, "still not");
            seen(&mut sim, 1);
            assert_eq!((sim.get("v7"), sim.get("ls")), (1.0, 7.0));
            assert_eq!(sim.get("v2"), 0.0);
            // a few frames out of view change nothing, and the count starts again when it's back
            gone(&mut sim, HOLD - 1);
            seen(&mut sim, 1);
            gone(&mut sim, HOLD - 1);
            assert_eq!(sim.get("v7"), 1.0);
            gone(&mut sim, 1);
            assert_eq!(sim.get("v7"), 0.0);
            assert_eq!(sim.get("ls"), 7.0, "the character seen last stays known after it left");
            if menu.is_some() { assert_eq!(sim.get("here"), 1.0, "the menu still knows who was seen last"); }
            // another character comes on screen: it is the last one now
            for _ in 0..HOLD_ON { sim.set("s2", 1.0); sim.frame(); }
            assert_eq!((sim.get("v2"), sim.get("ls")), (1.0, 2.0));
        }
    }

    #[test]
    fn who_is_on_screen_is_saved_when_asked_and_once_a_minute() {
        let l = Layout::new(1080);
        let mut sim = Sim::new(&sections(&pages(), &l, Some(&keys(false, false)), None, &[]));
        let mut now = 0.0;
        // `secs` seconds of the game with one character in view, and how often a saved value changed
        let mut play = |sim: &mut Sim, seen: &str, secs: f64| {
            let mut saves = 0;
            for _ in 0..(secs * 60.0) as u32 {
                now += 1.0 / 60.0;
                sim.set("time", now);
                sim.set(seen, 1.0);
                let was = ["o2", "o7", "last"].map(|v| sim.get(v));
                sim.frame();
                if was != ["o2", "o7", "last"].map(|v| sim.get(v)) { saves += 1; }
            }
            saves
        };
        play(&mut sim, "s2", 1.0);
        // swaps every few seconds for a minute: the saved values change once at most
        let swaps: u32 = (0..12).map(|i| play(&mut sim, if i % 2 == 0 { "s7" } else { "s2" }, 5.0)).sum();
        assert!(swaps <= 2, "{swaps} saves in a minute");
        // the app asks: what is saved is what is there now, and follows a swap at once
        sim.set("till", sim.get("time") + TELL_SECS as f64);
        play(&mut sim, "s2", 0.1);
        assert_eq!((sim.get("o2"), sim.get("o7"), sim.get("last")), (sim.get("v2"), sim.get("v7"), sim.get("ls")));
        play(&mut sim, "s7", 1.5);
        assert_eq!((sim.get("o2"), sim.get("o7"), sim.get("last")), (0.0, 1.0, 7.0));
        // and stops following when nobody asks any more
        play(&mut sim, "s7", TELL_SECS as f64);
        play(&mut sim, "s2", 5.0);
        assert_eq!((sim.get("v2"), sim.get("o2")), (1.0, 0.0));
    }

    #[test]
    fn a_character_without_a_mod_is_seen_and_a_lone_unknown_hash_is_not() {
        let l = Layout::new(1080);
        let hashes: Vec<String> = ["aaaaaaaa", "bbbbbbbb"].map(String::from).to_vec();
        let none = HashMap::new();
        let watch: Vec<Watch> = [(Some(2), 1, "Paged"), (None, 5, "Ellen"), (None, 9, "Jane"), (None, 11, "Belle")].map(|(page, n, name)| Watch { page, n, name, hashes: &hashes, counts: &none }).into();
        let ini = super::sections(&pages(), &l, None, None, &[]) + &watch_sections(&watch);
        balanced(&ini, &(super::constants(&pages(), false, false, &[]) + &watch_constants(&watch)));
        let mut sim = Sim::new(&ini);
        for w in &watch { sim.set(&format!("t{}", w.n), -10.0); }
        let mut now = 0.0;
        // `secs` seconds in which these sections match in every frame
        let mut play = |sim: &mut Sim, drawn: &[&str], secs: f64, asked: bool| for _ in 0..(secs * 60.0) as u32 {
            now += 1.0 / 60.0;
            sim.set("time", now);
            if asked { sim.set("till", now + 1.0); }
            for s in drawn { sim.run(s); }
            sim.frame();
        };
        let on = |sim: &Sim| { let mut v: Vec<u32> = (1..=OTHERS).map(|i| sim.get(&format!("w{i}")) as u32).filter(|n| *n > 0).collect(); v.sort_unstable(); v };
        play(&mut sim, &["TextureOverrideWho9x0", "TextureOverrideWho5x1", "TextureOverrideWho1x0"], 1.0, true);
        assert_eq!((on(&sim), sim.get("o2")), (vec![5, 9], 1.0), "two without a page, and the one with a page on it");
        // one leaves, another comes
        play(&mut sim, &["TextureOverrideWho11x0", "TextureOverrideWho5x0"], 1.5, true);
        assert_eq!((on(&sim), sim.get("o2")), (vec![5, 11], 0.0));
        // nobody asks: what is saved doesn't follow, so playing costs no saves
        play(&mut sim, &[], 1.1, false);
        let was = on(&sim);
        play(&mut sim, &["TextureOverrideWho9x0"], 5.0, false);
        assert_eq!(on(&sim), was);

        // two unknown hashes of a mod: one of them alone, as often as it likes, says nothing; both in a frame do
        let near = |sim: &mut Sim, which: &[f64], secs: f64| for _ in 0..(secs * 60.0) as u32 {
            for k in which { sim.set("near", *k); sim.run("CommandListNear7"); }
            sim.frame();
        };
        near(&mut sim, &[1.0, 1.0, 1.0], 2.0);
        assert_eq!(sim.get("v7"), 0.0);
        near(&mut sim, &[1.0, 2.0], 1.0);
        assert_eq!(sim.get("v7"), 1.0);
    }

    #[test]
    fn a_story_scene_names_more_than_a_team() {
        let hashes = vec!["aaaaaaaa".to_string()];
        let none = HashMap::new();
        let watch: Vec<Watch> = (1..=9).map(|n| Watch { page: None, n, name: "Someone", hashes: &hashes, counts: &none }).collect();
        let ini = super::sections(&pages(), &Layout::new(1080), None, None, &[]) + &watch_sections(&watch);
        let mut sim = Sim::new(&ini);
        for n in 1..=9 { sim.set(&format!("t{n}"), -10.0); }
        let mut scene = |drawn: std::ops::RangeInclusive<u32>, from: f64| {
            for f in 0..60 {
                let now = from + f as f64 / 60.0;
                sim.set("time", now);
                sim.set("till", now + 1.0);
                for n in drawn.clone() { sim.run(&format!("TextureOverrideWho{n}x0")); }
                sim.frame();
            }
            (1..=OTHERS).map(|i| sim.get(&format!("w{i}")) as u32).filter(|n| *n > 0).collect::<Vec<_>>()
        };
        assert_eq!(scene(2..=8, 1.0), (2..=8).collect::<Vec<u32>>());
        // more than there is room for: the first ones, and nothing breaks
        assert_eq!(scene(1..=9, 5.0), (1..=8).collect::<Vec<u32>>());
        assert_eq!(scene(4..=4, 9.0), [4]);
    }

    #[test]
    fn a_character_drawn_every_other_frame_comes_on_screen_and_a_stray_match_fades() {
        let l = Layout::new(1080);
        let mut sim = Sim::new(&sections(&pages(), &l, Some(&keys(false, false)), None, &[]));
        // drawn in every other frame (a game that draws the model in alternate frames, frame generation): with a run
        // of frames in a row it never got there
        let mut frames = 0;
        while sim.get("v7") == 0.0 && frames < 200 {
            if frames % 2 == 0 { sim.set("s7", 1.0); }
            sim.frame();
            frames += 1;
        }
        assert_eq!((sim.get("v7"), sim.get("ls")), (1.0, 7.0));
        assert!(frames <= 4 * HOLD_ON, "{frames} frames");
        // and it stays on while it is drawn now and then
        for f in 0..(3 * HOLD) { if f % 2 == 0 { sim.set("s7", 1.0); } sim.frame(); }
        assert_eq!(sim.get("v7"), 1.0);
        // a hash that matches for one frame every second (a menu picture, a shared texture) never turns another on
        for f in 0..600 { if f % 60 == 0 { sim.set("s2", 1.0); } sim.frame(); }
        assert_eq!((sim.get("v2"), sim.get("ls")), (0.0, 7.0));
        // nor does one frame in three
        for f in 0..600 { if f % 3 == 0 { sim.set("s2", 1.0); } sim.frame(); }
        assert_eq!(sim.get("v2"), 0.0);
    }

    /// What the list of characters shows: the character on each row in view (from the picture's rows), the row with the
    /// picked row's art and the character in it, and the rows with a check (true: in the picked row's colours).
    fn list_view(sim: &mut Sim, l: &Layout) -> (Vec<u32>, Option<(u32, u32)>, Vec<(u32, bool)>) {
        sim.quads.clear();
        sim.run("CommandListMenuFrame");
        let (y0, head, row) = (sim.get("y0"), l.head as f64, l.row as f64);
        let body = |q: &Quad| q.y >= y0 + head && q.y < y0 + head + sim.get("vis") * row;
        let mut rows: Vec<(f64, u32)> = Vec::new();
        let (mut pick, mut checks) = (None, Vec::new());
        for q in sim.quads.iter().filter(|q| body(q)) {
            let at = ((q.y - y0 - head) / row).floor() as u32;
            if q.w == l.w as f64 && q.u == 0.0 && q.v >= head {
                for i in 0..(q.h / row) as u32 { rows.push((q.y + i as f64 * row, ((q.v - head) / row) as u32 + i)); }
            } else if q.w == l.w as f64 && q.u == l.w as f64 {
                pick = Some((at, ((q.v - head) / row) as u32));
            } else if q.w == l.chk as f64 {
                checks.push((at, q.u == l.chk_u(true) as f64));
            }
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        (rows.into_iter().map(|r| r.1).collect(), pick, checks)
    }

    #[test]
    fn characters_on_screen_come_first_on_the_list() {
        let l = Layout::new(1080);
        let cast = vec![IniPage { n: 2, slots: vec![1, 2] }, IniPage { n: 5, slots: vec![1] }, IniPage { n: 7, slots: vec![3, 4] }, IniPage { n: 9, slots: vec![1] }];
        let t = sections(&cast, &l, Some(&keys(false, false)), None, &[]);
        balanced(&t, &constants(&cast, true, false, &[]));
        let mut sim = Sim::new(&t);

        // two on screen (pages 1 and 3): the menu opens on the list, with them first and checked, on the first of them
        sim.set("v5", 1.0);
        sim.set("v9", 1.0);
        sim.run("CommandListMenuToggle");
        assert_eq!((sim.get("open"), sim.get("char"), sim.get("seen"), sim.get("sel")), (1.0, 4.0, 2.0, 0.0));
        assert_eq!(list_view(&mut sim, &l), (vec![1, 3, 0, 2], Some((0, 1)), vec![(0, true), (1, false)]));
        sim.run("CommandListMenuDown");
        assert_eq!(list_view(&mut sim, &l), (vec![1, 3, 0, 2], Some((1, 3)), vec![(0, false), (1, true)]));
        // the second row opens the character on it, and back on the list the rows haven't moved though the game's
        // flags did, with the keys on that character
        sim.set("v5", 0.0);
        sim.set("v7", 1.0);
        sim.run("CommandListMenuShow");
        assert_eq!(sim.get("char"), 3.0);
        sim.run("CommandListMenuList");
        assert_eq!((sim.get("char"), sim.get("sel")), (4.0, 1.0));
        assert_eq!(list_view(&mut sim, &l).0, vec![1, 3, 0, 2]);
        // a click on the third row opens the character drawn there
        let y = (sim.get("y0") + (l.head + 2 * l.row + l.row / 2) as f64) / 1080.0;
        sim.set("cursor_x", (l.x0 + 100) as f64 / 1920.0);
        sim.set("cursor_y", y);
        assert_eq!(list_view(&mut sim, &l).1, Some((2, 0)), "the mouse picks the row under it");
        assert_eq!((sim.get("zone"), sim.get("hover")), (1.0, 2.0));
        sim.run("CommandListMenuClick");
        assert_eq!(sim.get("char"), 0.0);

        // one on screen: its skins, as before
        sim.run("CommandListMenuToggle");
        assert_eq!(sim.get("open"), 0.0);
        sim.set("v9", 0.0);
        sim.run("CommandListMenuToggle");
        assert_eq!((sim.get("char"), sim.get("seen")), (2.0, 1.0));

        // none: the character seen last, and the list in its usual order with the check on them
        sim.run("CommandListMenuToggle");
        sim.set("v7", 0.0);
        sim.set("here", 3.0);
        sim.run("CommandListMenuToggle");
        assert_eq!((sim.get("char"), sim.get("seen")), (3.0, 0.0));
        sim.run("CommandListMenuList");
        assert_eq!(sim.get("sel"), 3.0);
        assert_eq!(list_view(&mut sim, &l), (vec![0, 1, 2, 3], Some((3, 3)), vec![(3, true)]));
        sim.run("CommandListMenuShow");
        assert_eq!(sim.get("char"), 3.0);
    }

    #[test]
    fn a_long_list_scrolls_with_characters_on_screen_first() {
        let l = Layout::new(1080);
        let cast: Vec<IniPage> = (1..=10).map(|n| IniPage { n, slots: vec![1] }).collect();
        let t = sections(&cast, &l, Some(&keys(false, false)), None, &[]);
        balanced(&t, &constants(&cast, true, false, &[]));
        let mut sim = Sim::new(&t);
        // pages 7 and 9 on screen
        sim.set("v8", 1.0);
        sim.set("v10", 1.0);
        sim.run("CommandListMenuToggle");
        assert_eq!(list_view(&mut sim, &l).0, vec![7, 9, 0, 1, 2, 3, 4, 5]);
        // up from the top goes to the last row, and the list scrolls to it
        sim.run("CommandListMenuUp");
        let (rows, pick, checks) = list_view(&mut sim, &l);
        assert_eq!((rows, pick, checks), (vec![0, 1, 2, 3, 4, 5, 6, 8], Some((7, 8)), vec![]));
        assert_eq!(sim.get("top"), 2.0);
        sim.run("CommandListMenuShow");
        assert_eq!(sim.get("char"), 8.0);
        // back on the list, on that character's row, then a page up shows the marked ones again
        sim.run("CommandListMenuList");
        assert_eq!(sim.get("sel"), 9.0);
        sim.run("CommandListMenuPageUp");
        assert_eq!(list_view(&mut sim, &l).2, vec![(0, false), (1, false)]);
    }

    /// What the game keeps across a reload: the values live.ini declares `global persist`.
    fn reload(sim: &Sim, ini: &str, consts: &str) -> Sim {
        let mut next = Sim::new(ini);
        for (v, x) in &sim.vars {
            if consts.contains(&format!("global persist ${v} = 0")) { next.set(v, *x); }
        }
        for line in consts.lines() {
            if let Some(p) = line.trim().strip_prefix("post ") { next.assign(p); }
        }
        next
    }

    #[test]
    fn the_menu_stays_open_on_its_page_across_a_reload() {
        let l = Layout::new(1080);
        let cast = vec![IniPage { n: 2, slots: vec![1, 2] }, IniPage { n: 5, slots: vec![1, 2] }, IniPage { n: 7, slots: vec![3, 4] }];
        let (t, c) = (sections(&cast, &l, Some(&keys(false, false)), None, &[]), constants(&cast, true, false, &[]));
        balanced(&t, &c);
        assert!(c.contains("global persist $open = 0") && c.contains("global persist $pg = 0") && c.contains("global $warm = 0"));
        assert!(constants(&cast, false, false, &[]).contains("global $open = 0"), "with the menu off the mods' keys can't wait on a kept $open");
        let mut sim = Sim::new(&t);
        sim.frame();
        sim.set("v5", 1.0);
        sim.run("CommandListMenuToggle");
        assert_eq!((sim.get("open"), sim.get("char"), sim.get("pg")), (1.0, 1.0, 5.0));

        // a profile switch reloads the game's mods: every value not kept starts over, and the first frame opens
        // the same character again
        let mut sim = reload(&sim, &t, &c);
        assert_eq!((sim.get("open"), sim.get("char"), sim.get("v5")), (1.0, 0.0, 0.0));
        sim.frame();
        assert_eq!((sim.get("open"), sim.get("char"), sim.get("warm")), (1.0, 1.0, 1.0));

        // the new profile has a character fewer before it: the page is found by its group, not its place
        let fewer = vec![IniPage { n: 5, slots: vec![1] }, IniPage { n: 7, slots: vec![3, 4] }];
        let (t2, c2) = (sections(&fewer, &l, Some(&keys(false, false)), None, &[]), constants(&fewer, true, false, &[]));
        let mut sim = reload(&sim, &t2, &c2);
        sim.frame();
        assert_eq!((sim.get("open"), sim.get("char")), (1.0, 0.0));

        // on the list of characters it comes back on the list
        sim.run("CommandListMenuList");
        assert_eq!((sim.get("char"), sim.get("pg")), (2.0, 0.0));
        let mut sim = reload(&sim, &t2, &c2);
        sim.frame();
        assert_eq!((sim.get("open"), sim.get("char")), (1.0, 2.0));

        // closed stays closed, and a later frame doesn't turn the page
        sim.run("CommandListMenuToggle");
        let mut sim = reload(&sim, &t2, &c2);
        sim.frame();
        sim.frame();
        assert_eq!(sim.get("open"), 0.0);
        sim.run("CommandListMenuToggle");
        sim.run("CommandListMenuList");
        sim.frame();
        assert_eq!((sim.get("open"), sim.get("char")), (1.0, 2.0));
    }

    /// Three profiles in the app's order, `active` the one in use, each with what groups 2 and 7 show.
    fn cast_profiles(active: i64) -> Vec<IniProfile> {
        [(4, [(2, 1), (7, 0)]), (9, [(2, 4), (7, 3)]), (12, [(2, 0), (7, 3)])]
            .into_iter().map(|(id, picks)| IniProfile { id, active: id == active, picks: picks.to_vec() }).collect()
    }

    #[test]
    fn the_profiles_page_switches_and_marks_the_profile_in_use() {
        let l = Layout::new(1080);
        let profiles = cast_profiles(9);
        let (t, c) = (sections(&pages(), &l, Some(&keys(false, false)), None, &profiles), constants(&pages(), true, false, &profiles));
        balanced(&t, &c);
        // the profile in use comes from live.ini at each load; the pick and its count are kept for the app to read
        assert!(c.contains("global $prof = 9\r\n") && c.contains("global persist $pn = 0\r\n") && c.contains("global persist $pp = 0\r\n"), "{c}");
        assert!(t.contains("[ResourceMenuProfiles]\r\nfilename = menuprofiles.dds\r\n"));
        let mut sim = Sim::new(&t);
        for (v, x) in [("prof", 9.0), ("g2", 4.0), ("g7", 3.0)] { sim.set(v, x); }
        sim.frame();
        sim.run("CommandListMenuToggle");
        // left goes to the list of characters, which ends with a Profiles row
        sim.run("CommandListMenuList");
        assert_eq!(sim.get("char"), 2.0);
        sim.run("CommandListMenuUp");
        assert_eq!(sim.get("sel"), 2.0, "up from the top: the last row, Profiles");
        assert_eq!(list_view(&mut sim, &l).0, vec![0, 1, 2], "the picture's third row is drawn there");
        // it opens the profiles on the one in use, with the check on it
        sim.run("CommandListMenuShow");
        assert_eq!((sim.get("char"), sim.get("pg"), sim.get("sel"), sim.get("act")), (3.0, PROFILE_PAGE as f64, 1.0, 1.0));
        sim.run("CommandListMenuFrame");
        assert_eq!((sim.get("rows"), sim.get("fv")), (3.0, prof_foot_v(&l) as f64));
        // another one switches: it is marked, its skins show in the same frame, and the app is told
        sim.run("CommandListMenuDown");
        sim.run("CommandListMenuShow");
        assert_eq!((sim.get("prof"), sim.get("pp"), sim.get("pn")), (12.0, 12.0, 1.0));
        assert_eq!((sim.get("g2"), sim.get("g7")), (0.0, 3.0));
        sim.run("CommandListMenuFrame");
        assert_eq!((sim.get("act"), sim.get("char")), (2.0, 3.0), "the menu stays on the profiles");
        // the one in use again does nothing
        sim.run("CommandListMenuShow");
        assert_eq!(sim.get("pn"), 1.0);
        sim.run("CommandListMenuUp");
        sim.run("CommandListMenuUp");
        sim.run("CommandListMenuShow");
        assert_eq!((sim.get("prof"), sim.get("pn"), sim.get("g2"), sim.get("g7")), (4.0, 2.0, 1.0, 0.0));

        // a reload (the app turning the rest on and off) opens the profiles again; the mark comes from live.ini then
        let mut sim = reload(&sim, &t, &c);
        assert_eq!((sim.get("pn"), sim.get("pp"), sim.get("prof")), (2.0, 4.0, 0.0));
        sim.frame();
        assert_eq!((sim.get("open"), sim.get("char")), (1.0, 3.0));
        // back on the list on the Profiles row, by the key or a click on the header's back button
        sim.run("CommandListMenuList");
        assert_eq!((sim.get("char"), sim.get("sel"), sim.get("pg")), (2.0, 2.0, 0.0));
        sim.run("CommandListMenuShow");
        sim.set("cursor_x", (l.x0 + 100) as f64 / 1920.0);
        sim.set("cursor_y", (sim.get("y0") + (l.head / 2) as f64) / 1080.0);
        sim.run("CommandListMenuFrame");
        assert_eq!(sim.get("zone"), 2.0);
        sim.run("CommandListMenuClick");
        assert_eq!((sim.get("char"), sim.get("sel")), (2.0, 2.0));
    }

    #[test]
    fn profiles_come_with_one_character_and_need_two() {
        let l = Layout::new(1080);
        let one = vec![IniPage { n: 1, slots: vec![1, 2] }];
        let t = sections(&one, &l, Some(&keys(false, false)), None, &cast_profiles(4));
        balanced(&t, &constants(&one, true, false, &cast_profiles(4)));
        // the list of characters is there for the Profiles row, with left to it and a back button
        assert!(t.contains("[ResourceMenuList]") && t.contains("[KeyMenuList]") && t.contains("if $char == 1\r\n  $rows = 2\r\n"));
        let mut sim = Sim::new(&t);
        sim.run("CommandListMenuToggle");
        sim.run("CommandListMenuList");
        sim.run("CommandListMenuDown");
        sim.run("CommandListMenuShow");
        assert_eq!(sim.get("char"), 2.0);
        // one profile, or none: nothing of the page, and the menu is what it was
        let solo = vec![IniProfile { id: 4, active: true, picks: vec![(1, 2)] }];
        for few in [&solo[..], &[]] {
            assert_eq!(sections(&one, &l, Some(&keys(false, false)), None, few), sections(&one, &l, Some(&keys(false, false)), None, &[]));
            assert_eq!(constants(&one, true, false, few), constants(&one, true, false, &[]));
            let t = sections(&pages(), &l, Some(&keys(false, false)), None, few);
            assert!(!t.contains("$prof") && !t.contains("Profile"));
        }
        // the menu off: no page either
        assert!(!sections(&one, &l, None, None, &cast_profiles(4)).contains("Profile") && !constants(&one, false, false, &cast_profiles(4)).contains("prof"));
    }

    #[test]
    fn what_follows_the_profiles_asks_for_no_reload() {
        let l = Layout::new(1080);
        let ini = |p: &[IniProfile]| format!("[Constants]\r\n{}{}", constants(&pages(), true, false, p), sections(&pages(), &l, Some(&keys(false, false)), None, p));
        let mut other = cast_profiles(12);
        other[0].picks = vec![(2, 4), (7, 3)];
        // another profile in use, or a profile's skins changed: the same to the game but for what the app keys in
        assert_ne!(ini(&cast_profiles(9)), ini(&other));
        assert_eq!(steady(&ini(&cast_profiles(9)), true), steady(&ini(&other), true));
        assert!(!steady(&ini(&other), true).contains(&format!("[{PICKS}]")) && steady(&ini(&other), true).contains("[CommandListMenuShow]"));
        // a profile more is a new page: that needs the game to load it
        let mut more = cast_profiles(9);
        more.push(IniProfile { id: 20, active: false, picks: vec![] });
        assert_ne!(steady(&ini(&cast_profiles(9)), true), steady(&ini(&more), true));
        // not for a player whose menu is the window
        assert_eq!(steady(&ini(&cast_profiles(9)), false), steady(&ini(&more), false));
    }

    #[test]
    fn the_profiles_picture_comes_and_goes() {
        let dir = tempfile::tempdir().unwrap();
        let l = Layout::new(1080);
        let pages = vec![Page { n: 3, character: "Ellen".into(), rows: vec![Row { name: "Maid".into(), preview: None }] }];
        let rows = |n: usize| (0..n).map(|i| ProfileRow { name: ["Default", "Night out", "夏日"][i].into(), picture: None, color: Some("#ff8800".into()) }).collect::<Vec<_>>();
        assert!(write_assets(dir.path(), &pages, &rows(3), &l, &HintKeys::standard("F7")).unwrap());
        // one character gets the list of characters for the Profiles row
        assert!(dir.path().join("menuprofiles.dds").is_file() && dir.path().join("menu0.dds").is_file());
        assert!(!write_assets(dir.path(), &pages, &rows(3), &l, &HintKeys::standard("F7")).unwrap());
        assert!(write_assets(dir.path(), &pages, &rows(2), &l, &HintKeys::standard("F7")).unwrap(), "a profile fewer");
        assert!(write_assets(dir.path(), &pages, &rows(1), &l, &HintKeys::standard("F7")).unwrap());
        assert!(!dir.path().join("menuprofiles.dds").exists() && !dir.path().join("menu0.dds").exists());
        // the pictures are as tall as live.ini lays them out
        let p = render_profiles(&rows(3), &l);
        assert_eq!((p.w, p.h), (2 * l.w, l.head + 3 * l.row));
        let list = render_list(&pages, &l, true);
        assert_eq!(list.h, l.head + 2 * l.row);
        assert_eq!(initials("night out party"), "NO");
        assert_eq!(initials("夏日"), "夏");
    }

    /// Pictures side by side with a gap, for one file per look.
    fn side_by_side(cs: &[Canvas]) -> Canvas {
        let gap = 16;
        let w = cs.iter().map(|c| c.w + gap).sum::<u32>() - gap;
        let mut out = Canvas::new(w, cs.iter().map(|c| c.h).max().unwrap_or(1), [40, 40, 40, 255]);
        let mut x0 = 0;
        for c in cs {
            for y in 0..c.h {
                for x in 0..c.w {
                    let i = ((y * c.w + x) * 4) as usize;
                    out.over((x0 + x) as i32, y as i32, [c.px[i], c.px[i + 1], c.px[i + 2]], c.px[i + 3] as f32 / 255.0);
                }
            }
            x0 += c.w + gap;
        }
        out
    }

    /// Set GACHAMOD_MENU_PNG to a folder to get a picture of each look's menu as the game would draw it,
    /// GACHAMOD_MENU_THUMB to a picture to use for every skin, and GACHAMOD_MENU_WORDS to a file with another language's
    /// words (`Words` as JSON).
    #[test]
    fn mock_picture() {
        let Some(out) = std::env::var_os("GACHAMOD_MENU_PNG") else { return };
        let out = std::path::Path::new(&out);
        let pic = std::env::var("GACHAMOD_MENU_THUMB").ok();
        let words: Words = std::env::var_os("GACHAMOD_MENU_WORDS").map(|f| serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap()).unwrap_or_default();
        let names = ["Beach day", "School uniform (long sleeves, with the jacket off)", "夏日泳装", "Maid", "Casual", "Winter coat", "Idol", "Gym", "Pyjamas"];
        for look in LOOKS {
            let l = Layout { words: words.clone(), ..Layout::with_look(1080, look) };
            let rows: Vec<Row> = names.iter().map(|n| Row { name: n.to_string(), preview: pic.clone() }).collect();
            let n = rows.len() as u32 + 1;
            let (hint, list_hint) = hints(&HintKeys::standard("F7"), true, &l.words);
            let chrome = render_chrome(&l, &hint, &list_hint, &profile_hint(&HintKeys::standard("F7"), &l.words), None);
            let page = render_page(&Page { n: 1, character: "Ellen Joe".into(), rows }, &l, true);
            // a character's skins scrolled down one, the keys on row 3 and the mouse on the up button; the check on
            // row 2. Then the list of characters with the keys on the one with the check.
            let skins = mock(&page, &chrome, &l, n, 1, 3, 2, 4, 0);
            let cast: Vec<Page> = ["Anby Demara", "Burnice White", "Ellen Joe", "Hoshimi Miyabi", "Jane Doe"].iter().enumerate()
                .map(|(i, c)| Page { n: i as u32 + 1, character: c.to_string(), rows: vec![Row { name: String::new(), preview: pic.clone() }] }).collect();
            // the list ends with Profiles, the keys on it; then the profiles, the keys on the second, the third in use
            let list = mock(&render_list(&cast, &l, true), &chrome, &l, cast.len() as u32 + 1, 0, 5, 2, 0, 2 * l.foot);
            let profiles = [("Default", None), ("Night out", Some("#ff8800")), ("Beach day", Some("#3aa0ff")), ("夏日", None)]
                .map(|(name, color)| ProfileRow { name: name.into(), picture: None, color: color.map(str::to_string) });
            let prof = mock(&render_profiles(&profiles, &l), &chrome, &l, profiles.len() as u32, 0, 1, 2, 0, prof_foot_v(&l));
            // the back button under the mouse
            let back = mock(&page, &chrome, &l, n, 0, 0, 0, 2, 0);
            // the first rows as the mod's description names them (keylist.rs set_names)
            let mut rows = vec![row("Toggle the jacket (3 styles)", "cycle", 3), row("Glow", "hold", 0), row("Hat", "toggle", 2)];
            rows[1].keys = vec!["Ctrl+H".into(), "Pad LB+Pad A".into()];
            rows.extend((0..14).map(|i| row(&format!("Accessory {i}"), "toggle", 2)));
            let (khint, none_hint) = key_hints("F8", &l.words);
            let sheet = render_sheet(&Sheet { n: 1, slot: 1, name: "Ellen Joe: Maid (School uniform)".into(), rows }, &l, &khint);
            let none = render_no_keys(&l, &none_hint);
            let all = side_by_side(&[skins, list, prof, back, sheet, none]);
            let name = format!("menu-{}.png", format!("{look:?}").to_lowercase());
            image::RgbaImage::from_raw(all.w, all.h, all.px).unwrap().save(out.join(name)).unwrap();
            // the footers, and beside them the same with every control lit as under the mouse
            let name = format!("footers-{}.png", format!("{look:?}").to_lowercase());
            image::RgbaImage::from_raw(chrome.w, chrome.h, chrome.px).unwrap().save(out.join(name)).unwrap();
        }
        // and the sections as they go into live.ini, to read through
        let keys = keys(true, true);
        let text = format!("[Constants]\r\n{}{}", constants(&pages(), true, true, &cast_profiles(9)), sections(&pages(), &Layout::for_game(1080, "zzz"), Some(&keys), Some(&key_list(None, true)), &cast_profiles(9)));
        std::fs::write(out.join("menu-sections.ini"), text).unwrap();
    }
}
