//! Tests on inis shaped like the ones mods ship (GIMI, ZZMI, WWMI, SRMI and merged mods, pad keys, namespaces,
//! odd encodings). Every write is checked by its exact text, and every undo by comparing bytes with the original.
use super::*;
use std::fs;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gachamod-keys-{name}-{}", crate::library::new_id()));
    fs::create_dir_all(&d).unwrap();
    d
}

fn doc(text: &str) -> Doc { Doc::from_bytes(text.as_bytes()) }

fn idoc(rel: &str, text: &str) -> IniDoc {
    IniDoc { rel: rel.into(), abs: PathBuf::from(rel), raw: text.as_bytes().to_vec(), doc: doc(text) }
}

fn text(d: &IniDoc) -> String { String::from_utf8(d.doc.to_bytes()).unwrap() }

/// A plain toggle mod made by hand: no on-screen check, CRLF, a pad binding next to a keyboard one.
const PLAIN: &str = "; Ayaka swimsuit\r\n; Down cycles the outfit, H takes the hat off\r\n\r\n[Constants]\r\nglobal persist $swapvar = 0\r\nglobal persist $hat = 1\r\n\r\n\
[KeySwap]\r\nkey = VK_DOWN\r\nback = VK_UP\r\ntype = cycle\r\n$swapvar = 0,1,2\r\n\r\n\
[KeyHat]\r\nkey = no_modifiers h\r\nkey = XB_LEFT_SHOULDER XB_A\r\ntype = toggle\r\n$hat = 0\r\n\r\n\
[TextureOverrideAyakaPosition]\r\nhash = 1a2b3c4d\r\nvb0 = ResourceAyakaPosition\r\n\r\n\
[TextureOverrideAyakaBlend]\r\nhash = 2b3c4d5e\r\nvb1 = ResourceAyakaBlend\r\nhandling = skip\r\ndraw = 21000,0\r\n\r\n\
[TextureOverrideAyakaVertexLimitRaise]\r\nhash = 3c4d5e6f\r\noverride_vertex_count = 21000\r\n\r\n\
[TextureOverrideAyakaIB]\r\nhash = 4d5e6f70\r\nhandling = skip\r\n\r\n\
[TextureOverrideAyakaHead]\r\nhash = 4d5e6f70\r\nmatch_first_index = 0\r\nib = ResourceAyakaHeadIB\r\nps-t0 = ResourceAyakaHeadDiffuse\r\n\r\n\
[ResourceAyakaPosition]\r\ntype = Buffer\r\nstride = 40\r\nfilename = AyakaPosition.buf\r\n";

/// ZZMI style: the mod tracks `$active` itself and its menu keys hang off `$menu`. LF endings, two [Constants].
const OWN: &str = "[KeyMenu]\ncondition = $active == 1\nkey = no_modifiers /\ntype = cycle\n$menu = 0,1\n\n[Constants]\nglobal $window_width = 1920\n\n\
[KeyMenu.Up]\ncondition = $menu == 1\nkey = no_alt no_shift ctrl VK_UP\ntype = hold\n\n[Constants]\nglobal $active\nglobal $menu = 0\n\n\
[Present]\nif $active\n\tif $menu\n\t\trun = CommandListMenu\n\tendif\nendif\n\npost $active = 0\n\n\
[TextureOverrideEllenBlend]\nhash = c06c0417\nhandling = skip\nvb2 = ResourceEllenBlend\nif DRAW_TYPE == 1\n\tvb0 = ResourceEllenPosition\n\tdraw = 35688,0\nendif\n$active = 1\n";

/// WWMI style: `$object_detected` is set by the component draws and cleared in [Present] inside an if, but the
/// keys only check `$mod_enabled`, which stays 1 once the mod registered. So the keys work off screen.
const WWMI: &str = "[KeyMenu]\ncondition = $mod_enabled == 1\nkey = no_modifiers VK_OEM_2\nkey = XB_RIGHT_THUMB\ntype = cycle\n$menu = 0,1\n\n\
[Constants]\nglobal $mod_enabled = 0\nglobal $object_detected = 0\nglobal $menu = 0\n\n\
[Present]\nif $object_detected\n    if $mod_enabled\n        post $object_detected = 0\n    else\n        run = CommandListRegisterMod\n    endif\nendif\n\n\
[CommandListRegisterMod]\n$mod_enabled = 1\n\n\
[TextureOverrideComponent0]\nhash = 5b33088a\nmatch_first_index = 0\nmatch_index_count = 14832\n$object_detected = 1\nif $mod_enabled\n    drawindexed = 14832, 0, 0\nendif\n\n\
[TextureOverrideComponent1]\nhash = 5b33088a\nmatch_first_index = 14832\nmatch_index_count = 900\n$object_detected = 1\n\n\
[TextureOverrideTexture0]\nhash = 9a8b7c6d\nif $object_detected\n    this = ResourceTexture0\nendif\n";

fn rt(rel: &str, original: &str, change: impl FnOnce(&mut [IniDoc])) -> String {
    let mut docs = vec![idoc(rel, original)];
    change(&mut docs);
    let changed = text(&docs[0]);
    // the way back: stripping gives the original bytes
    let mut back = vec![idoc(rel, &changed)];
    strip_on_screen(&mut back[0].doc);
    reset_doc(&mut back[0].doc);
    assert_eq!(text(&back[0]), original, "undoing from the file alone gives the original");
    changed
}

#[test]
fn lines_and_endings_survive() {
    for t in ["", "a", "a\n", "a\r\nb", "a\r\nb\n\nc\r\n", "[x]\r\n\r\n"] {
        assert_eq!(String::from_utf8(doc(t).to_bytes()).unwrap(), t);
    }
    assert_eq!(doc("a\r\nb\r\nc\n").nl, "\r\n");
    assert_eq!(doc("a\nb\n").nl, "\n");
    // BOMs and UTF-16 come back byte for byte
    let bom = b"\xEF\xBB\xBF[KeyA]\r\nkey = x\r\n".to_vec();
    assert_eq!(Doc::from_bytes(&bom).to_bytes(), bom);
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("[KeyA]\r\nkey = x\r\n".encode_utf16().flat_map(|u| u.to_le_bytes())).collect();
    assert_eq!(Doc::from_bytes(&utf16).to_bytes(), utf16);
    // GBK comments (not UTF-8) are kept exactly, also after an edit
    let gbk = b"; \xb0\xb4\xbc\xfc\xc7\xd0\xbb\xbb\r\n[KeySwap]\r\nkey = VK_DOWN\r\n".to_vec();
    let mut d = Doc::from_bytes(&gbk);
    assert_eq!(d.enc, Enc::Bytes);
    rebind_doc(&mut d, "a.ini", &KeyTarget { ini: "a.ini".into(), section: "KeySwap".into(), field: "key".into(), index: 0 }, "VK_F6").unwrap();
    let out = d.to_bytes();
    assert!(out.starts_with(b"; \xb0\xb4\xbc\xfc\xc7\xd0\xbb\xbb\r\n[KeySwap]\r\n"));
    assert!(out.ends_with(b"; gachamod changed this key. It was: key = VK_DOWN\r\nkey = VK_F6\r\n"));
}

#[test]
fn composes_bindings_in_the_lines_style() {
    let c = |old: &str, new: &str| compose(old, new).unwrap();
    assert_eq!(c("no_modifiers h", "VK_F6"), "no_modifiers VK_F6");
    assert_eq!(c("no_modifiers h", "ctrl VK_J"), "no_alt no_shift ctrl J");
    assert_eq!(c("NO_MODIFIERS h", "f6"), "NO_MODIFIERS VK_F6");
    assert_eq!(c("CTRL 1", "ctrl 2"), "CTRL 2");
    assert_eq!(c("ALT VK_NUMPAD1", "alt shift VK_NUMPAD2"), "ALT shift VK_NUMPAD2");
    assert_eq!(c("no_ctrl no_alt VK_F5", "ctrl VK_F6"), "no_alt ctrl VK_F6");
    assert_eq!(c("no_alt no_ctrl no_shift right", "left"), "no_alt no_ctrl no_shift VK_LEFT");
    assert_eq!(c("VK_DOWN", "XB_LEFT_SHOULDER xb_a"), "XB_LEFT_SHOULDER XB_A");
    assert_eq!(c("no_modifiers h", "XB_B"), "XB_B");
    assert_eq!(c("x", "/"), "VK_OEM_2");
    assert_eq!(c("x", "alt shift r"), "alt shift R");
    assert_eq!(c("x", "shift alt 0x41"), "alt shift A");
    assert_eq!(c("x", "0x7b"), "0x7B");
    assert_eq!(c("x", "no_ctrl VK_UP"), "no_ctrl VK_UP");
    assert_eq!(c("x", "ctrl VK_F10"), "ctrl VK_F10");
    for bad in ["", "ctrl", "VK_F10", "ctrl alt VK_F10", "VK_NOPE", "XB_Z"] { assert!(compose("x", bad).is_err(), "{bad}"); }
}

#[test]
fn rebinds_and_puts_back() {
    let t = |section: &str, field: &str, index: u32| KeyTarget { ini: "a.ini".into(), section: section.into(), field: field.into(), index };
    let out = rt("a.ini", PLAIN, |d| {
        rebind_doc(&mut d[0].doc, "a.ini", &t("KeySwap", "key", 0), "VK_F6").unwrap();
        rebind_doc(&mut d[0].doc, "a.ini", &t("keyhat", "key", 1), "XB_RIGHT_SHOULDER XB_Y").unwrap();
        // a second change keeps the author's line in the marker
        rebind_doc(&mut d[0].doc, "a.ini", &t("KeySwap", "key", 0), "VK_F7").unwrap();
    });
    assert!(out.contains("[KeySwap]\r\n; gachamod changed this key. It was: key = VK_DOWN\r\nkey = VK_F7\r\nback = VK_UP\r\n"), "{out}");
    assert!(out.contains("key = no_modifiers h\r\n; gachamod changed this key. It was: key = XB_LEFT_SHOULDER XB_A\r\nkey = XB_RIGHT_SHOULDER XB_Y\r\n"), "{out}");
    // binding the author's key again drops the marker: the file is as it was
    let mut d = vec![idoc("a.ini", &out)];
    rebind_doc(&mut d[0].doc, "a.ini", &t("KeySwap", "key", 0), "VK_DOWN").unwrap();
    rebind_doc(&mut d[0].doc, "a.ini", &t("KeyHat", "key", 1), "XB_LEFT_SHOULDER XB_A").unwrap();
    assert_eq!(text(&d[0]), PLAIN);
    // lines that aren't there
    assert!(rebind_doc(&mut d[0].doc, "a.ini", &t("KeySwap", "key", 1), "VK_F6").is_err());
    assert!(rebind_doc(&mut d[0].doc, "a.ini", &t("KeyNope", "key", 0), "VK_F6").is_err());
    assert!(rebind_doc(&mut d[0].doc, "a.ini", &t("TextureOverrideAyakaIB", "key", 0), "VK_F6").is_err());
}

#[test]
fn turns_keys_off_and_on() {
    let out = rt("a.ini", PLAIN, |d| {
        set_off_doc(&mut d[0].doc, "a.ini", "KeySwap", true).unwrap();
    });
    assert!(out.contains("[KeySwap]\r\n; gachamod turned this key off: key = VK_DOWN\r\n; gachamod turned this key off: back = VK_UP\r\ntype = cycle\r\n"), "{out}");
    let mut d = vec![idoc("a.ini", &out)];
    let k = read_keys("m", &d);
    let swap = k.keys.iter().find(|e| e.section == "KeySwap").unwrap();
    assert!(swap.off && swap.lines.iter().all(|l| l.off));
    assert!(k.changed);
    // can't rebind while off; on again gives the original
    let t = KeyTarget { ini: "a.ini".into(), section: "KeySwap".into(), field: "key".into(), index: 0 };
    assert!(rebind_doc(&mut d[0].doc, "a.ini", &t, "VK_F6").is_err());
    set_off_doc(&mut d[0].doc, "a.ini", "KeySwap", false).unwrap();
    assert_eq!(text(&d[0]), PLAIN);
    // a changed key that is off comes back as the author's key and on
    let mut d = vec![idoc("a.ini", PLAIN)];
    rebind_doc(&mut d[0].doc, "a.ini", &t, "ctrl VK_F6").unwrap();
    set_off_doc(&mut d[0].doc, "a.ini", "KeySwap", true).unwrap();
    assert!(text(&d[0]).contains("; gachamod changed this key. It was: key = VK_DOWN\r\n; gachamod turned this key off: key = ctrl VK_F6\r\n"));
    reset_doc(&mut d[0].doc);
    assert_eq!(text(&d[0]), PLAIN);
}

#[test]
fn lists_keys_with_readable_names() {
    let k = read_keys("m", &[idoc("a.ini", PLAIN)]);
    assert_eq!(k.keys.len(), 2);
    let swap = &k.keys[0];
    assert_eq!((swap.section.as_str(), swap.kind.as_str(), swap.name.as_str()), ("KeySwap", "cycle", "Swap"));
    assert_eq!(swap.lines.iter().map(|l| (l.field.as_str(), l.label.as_str())).collect::<Vec<_>>(), vec![("key", "Down"), ("back", "Up")]);
    assert_eq!(swap.vars[0].values, vec!["0", "1", "2"]);
    let hat = &k.keys[1];
    assert_eq!(hat.name, "Hat");
    assert_eq!(hat.lines.iter().map(|l| (l.label.as_str(), l.pad)).collect::<Vec<_>>(), vec![("H", false), ("Pad LB+Pad A", true)]);
    assert!(!hat.on_screen && hat.condition.is_none());
    assert_eq!(k.on_screen, "off");
    assert!(!k.changed);
    // after a rebind the original shows
    let mut d = vec![idoc("a.ini", PLAIN)];
    rebind_doc(&mut d[0].doc, "a.ini", &KeyTarget { ini: "a.ini".into(), section: "KeyHat".into(), field: "key".into(), index: 0 }, "ctrl VK_F6").unwrap();
    let d = vec![idoc("a.ini", &text(&d[0]))];
    let hat = read_keys("m", &d).keys.into_iter().find(|e| e.section == "KeyHat").unwrap();
    assert_eq!(hat.lines[0].label, "Ctrl+F6");
    assert_eq!(hat.lines[0].value, "no_alt no_shift ctrl VK_F6");
    assert_eq!(hat.lines[0].original_label.as_deref(), Some("H"));
    assert_eq!(hat.lines[1].original, None);
}

#[test]
fn on_screen_for_a_plain_mod() {
    let out = rt("a.ini", PLAIN, |d| {
        assert!(on_screen_docs(d, None, &Signs::default()).is_empty());
    });
    let want = "; Ayaka swimsuit\r\n; Down cycles the outfit, H takes the hat off\r\n\r\n[Constants]\r\n\
; gachamod added the next line (keys only while on screen)\r\nglobal $gachamod_onscreen = 0\r\nglobal persist $swapvar = 0\r\nglobal persist $hat = 1\r\n\r\n\
[KeySwap]\r\n; gachamod added the next line (keys only while on screen)\r\ncondition = $gachamod_onscreen == 1\r\nkey = VK_DOWN\r\nback = VK_UP\r\ntype = cycle\r\n$swapvar = 0,1,2\r\n\r\n\
[KeyHat]\r\n; gachamod added the next line (keys only while on screen)\r\ncondition = $gachamod_onscreen == 1\r\nkey = no_modifiers h\r\nkey = XB_LEFT_SHOULDER XB_A\r\ntype = toggle\r\n$hat = 0\r\n\r\n\
[TextureOverrideAyakaPosition]\r\nhash = 1a2b3c4d\r\n; gachamod added the next line (keys only while on screen)\r\n$gachamod_onscreen = 1\r\nvb0 = ResourceAyakaPosition\r\n\r\n\
[TextureOverrideAyakaBlend]\r\nhash = 2b3c4d5e\r\n; gachamod added the next line (keys only while on screen)\r\n$gachamod_onscreen = 1\r\nvb1 = ResourceAyakaBlend\r\nhandling = skip\r\ndraw = 21000,0\r\n\r\n\
[TextureOverrideAyakaVertexLimitRaise]\r\nhash = 3c4d5e6f\r\noverride_vertex_count = 21000\r\n\r\n[TextureOverrideAyakaIB]\r\nhash = 4d5e6f70\r\nhandling = skip\r\n\r\n";
    assert!(out.starts_with(want), "{out}");
    assert!(out.ends_with("filename = AyakaPosition.buf\r\n; gachamod added this section (keys only while on screen)\r\n[Present]\r\npost $gachamod_onscreen = 0\r\n"), "{out}");
    let k = read_keys("m", &[idoc("a.ini", &out)]);
    assert_eq!(k.on_screen, "on");
    assert!(k.keys.iter().all(|e| e.on_screen && e.condition.is_none()));
    // a second time changes nothing
    let mut again = vec![idoc("a.ini", &out)];
    on_screen_docs(&mut again, None, &Signs::default());
    assert!(!again[0].changed());
}

#[test]
fn leaves_mods_that_do_it_themselves() {
    let mut d = vec![idoc("Ellen.ini", OWN)];
    let k = read_keys("m", &d);
    assert_eq!(k.on_screen, "own");
    assert!(k.keys[0].on_screen, "the menu key checks $active");
    assert!(k.keys[1].on_screen, "the menu's keys need $menu, which only the gated menu key opens");
    on_screen_docs(&mut d, None, &Signs::default());
    assert!(!d[0].changed());
    // when something else can open the menu too, its keys work any time
    let open = format!("{OWN}\n[KeyMenuAnywhere]\nkey = F6\n$menu = 1\n");
    let k = read_keys("m", &[idoc("Ellen.ini", &open)]);
    assert!(!k.keys[1].on_screen);
    let open = format!("{OWN}\n[CommandListOpen]\n$menu = 1\n");
    assert!(!read_keys("m", &[idoc("Ellen.ini", &open)]).keys[1].on_screen);
    // keys in the same mod: no clash with each other (same mod), and KeyMenu reads as "Menu"
    assert_eq!(k.keys[0].name, "Menu");
    assert_eq!(k.keys[1].lines[0].label, "Ctrl+Up");
}

#[test]
fn on_screen_wwmi_keeps_the_authors_condition() {
    let out = rt("mod.ini", WWMI, |d| { assert!(on_screen_docs(d, None, &Signs::default()).is_empty()); });
    assert!(out.starts_with("[KeyMenu]\n; gachamod changed the next line (keys only while on screen). It was: condition = $mod_enabled == 1\n\
condition = ($mod_enabled == 1) && $gachamod_onscreen == 1\nkey = no_modifiers VK_OEM_2\n"), "{out}");
    // the flag goes where the mod sets its own "drawn" variable: both components, not the texture
    assert!(out.contains("[TextureOverrideComponent0]\nhash = 5b33088a\n; gachamod added the next line (keys only while on screen)\n$gachamod_onscreen = 1\nmatch_first_index = 0\n"), "{out}");
    assert!(out.contains("[TextureOverrideComponent1]\nhash = 5b33088a\n; gachamod added the next line (keys only while on screen)\n$gachamod_onscreen = 1\n"), "{out}");
    assert!(!out.contains("[TextureOverrideTexture0]\nhash = 9a8b7c6d\n; gachamod"), "{out}");
    assert!(out.contains("[Present]\n; gachamod added the next line (keys only while on screen)\npost $gachamod_onscreen = 0\nif $object_detected\n"), "{out}");
    assert!(out.contains("[Constants]\n; gachamod added the next line (keys only while on screen)\nglobal $gachamod_onscreen = 0\nglobal $mod_enabled = 0\n"), "{out}");
    let k = read_keys("m", &[idoc("mod.ini", &out)]);
    assert_eq!(k.on_screen, "on");
    assert_eq!(k.keys[0].condition.as_deref(), Some("$mod_enabled == 1"));
}

#[test]
fn multi_ini_mods_share_the_flag_by_namespace() {
    let main = "namespace = AyakaMain\r\n\r\n[Constants]\r\nglobal persist $swapvar = 0\r\n\r\n[Present]\r\n\r\n[TextureOverrideAyakaPosition]\r\nhash = 1a2b3c4d\r\nvb0 = ResourceAyakaPosition\r\n";
    let keys = "[KeyHair]\r\nkey = ctrl 1\r\n$\\AyakaMain\\swapvar = 0,1\r\n";
    let mut d = vec![idoc("Ayaka.ini", main), idoc("Toggles/hair.ini", keys)];
    assert_eq!(read_keys("m", &d).on_screen, "off");
    assert!(on_screen_docs(&mut d, None, &Signs::default()).is_empty());
    assert_eq!(text(&d[1]), "[KeyHair]\r\n; gachamod added the next line (keys only while on screen)\r\ncondition = $\\AyakaMain\\gachamod_onscreen == 1\r\nkey = ctrl 1\r\n$\\AyakaMain\\swapvar = 0,1\r\n");
    let m = text(&d[0]);
    assert!(m.contains("[Present]\r\n; gachamod added the next line (keys only while on screen)\r\npost $gachamod_onscreen = 0\r\n"), "{m}");
    assert!(m.contains("hash = 1a2b3c4d\r\n; gachamod added the next line (keys only while on screen)\r\n$gachamod_onscreen = 1\r\n"), "{m}");
    let after: Vec<IniDoc> = d.iter().map(|x| idoc(&x.rel, &text(x))).collect();
    let k = read_keys("m", &after);
    assert_eq!(k.on_screen, "on");
    assert!(k.keys[0].on_screen);
    // without a namespace the keys' ini can't reach the other one's flag
    let plain_main = main.replacen("namespace = AyakaMain\r\n", "", 1);
    let mut d = vec![idoc("Ayaka.ini", &plain_main), idoc("Toggles/hair.ini", keys)];
    assert_eq!(read_keys("m", &d).on_screen, "cant");
    assert_eq!(on_screen_docs(&mut d, None, &Signs::default()), vec!["Toggles/hair.ini".to_string()]);
    assert!(!d[0].changed() && !d[1].changed());
}

#[test]
fn finds_flags_set_elsewhere() {
    // reset in a command list that [Present] runs (the menu template some Endfield mods use)
    let via_list = "[KeyMenu]\ncondition = $active == 1\nkey = /\n$menu = 0,1\n\n[Present]\nrun = CommandListMain\n\n\
[CommandListMain]\nif $active\n\trun = CommandListDraw\nendif\npost $active = 0\n\n[CommandListDraw]\n$x = 1\n\n\
[TextureOverrideBody]\nhash = 01020304\nvb0 = ResourceBody\n$active = 1\n";
    assert_eq!(read_keys("m", &[idoc("mod.ini", via_list)]).on_screen, "own");
    // the same reset in a command list nothing runs from [Present] isn't a reset
    let unused = via_list.replace("[Present]\nrun = CommandListMain\n", "[Present]\n");
    assert_eq!(read_keys("m", &[idoc("mod.ini", &unused)]).on_screen, "off");
    // a menu's command list setting $hovering isn't the character being drawn (nothing drawn runs it)
    let menu = "[KeyHold]\ncondition = $hovering == 0\nkey = VK_LBUTTON\n\n[Present]\npost $hovering = 0\n\n\
[CommandListArrows]\n$hovering = 1\n\n[TextureOverrideBody]\nhash = 01020304\nvb0 = ResourceBody\n";
    assert_eq!(read_keys("m", &[idoc("mod.ini", menu)]).on_screen, "off");
    // the same list run from the body override is
    let drawn = menu.replace("vb0 = ResourceBody\n", "vb0 = ResourceBody\nrun = CommandListArrows\n");
    assert_eq!(read_keys("m", &[idoc("mod.ini", &drawn.replace("$hovering == 0", "$hovering == 1"))]).on_screen, "own");
    // and a key that asks for 0 works while nobody is drawn, so it doesn't wait for the character
    assert_eq!(read_keys("m", &[idoc("mod.ini", &drawn)]).on_screen, "off");
    // a part's ini sets the main ini's flag through its namespace
    let main = "namespace = Beacons\\Master\n\n[KeyStyle]\ncondition = $chest_detected == 1\nkey = VK_UP\n$style = 0,1\n\n\
[Present]\npost $chest_detected = 0\n";
    let part = "[TextureOverrideChest]\nhash = 0a0b0c0d\n$\\Beacons\\Master\\chest_detected = 1\n";
    assert_eq!(read_keys("m", &[idoc("mod.ini", main), idoc("Chests/mod.ini", part)]).on_screen, "own");
    assert_eq!(read_keys("m", &[idoc("mod.ini", main)]).on_screen, "global");
}

#[test]
fn merged_mods_flag_every_skin() {
    // the merge script's shape: one ini, the skins picked by $swapvar inside command lists, $active already there
    let merged = "[Constants]\r\nglobal persist $swapvar = 0\r\nglobal $active\r\n\r\n[KeySwap]\r\ncondition = $active == 1\r\nkey = VK_DOWN\r\ntype = cycle\r\n$swapvar = 0,1\r\n\r\n\
[Present]\r\npost $active = 0\r\n\r\n[TextureOverrideKiraraPosition]\r\nhash = 11112222\r\nrun = CommandListKiraraPosition\r\n$active = 1\r\n\r\n\
[CommandListKiraraPosition]\r\nif $swapvar == 0\r\n\tvb0 = ResourceKiraraPosition.0\r\nelse if $swapvar == 1\r\n\tvb0 = ResourceKiraraPosition.1\r\nendif\r\n";
    assert_eq!(read_keys("m", &[idoc("merged.ini", merged)]).on_screen, "own");
    // the same without $active: several characters' position overrides all set the flag
    let bare = "[KeySwap]\r\nkey = VK_DOWN\r\ntype = cycle\r\n$swapvar = 0,1\r\n\r\n[TextureOverrideKiraraPosition]\r\nhash = 11112222\r\nvb0 = ResourceA\r\n\r\n\
[TextureOverrideQiqiPosition]\r\nhash = 33334444\r\nvb0 = ResourceB\r\n\r\n[TextureOverrideQiqiIB]\r\nhash = 55556666\r\nhandling = skip\r\n";
    let out = rt("merged.ini", bare, |d| { on_screen_docs(d, None, &Signs::default()); });
    assert_eq!(out.matches("$gachamod_onscreen = 1").count(), 2, "{out}");
    assert!(out.starts_with("; gachamod added this section (keys only while on screen)\r\n[Constants]\r\nglobal $gachamod_onscreen = 0\r\n\r\n[KeySwap]\r\n"), "{out}");
}

/// The sections that get the flag, by name.
fn flagged(out: &str) -> Vec<String> {
    let d = doc(out);
    sections(&d).into_iter()
        .filter(|s| s.lower.starts_with("textureoverride") && d.lines[s.head + 1..s.end].iter().any(|l| l.trim() == "$gachamod_onscreen = 1"))
        .map(|s| s.name).collect()
}

#[test]
fn other_per_frame_flags_are_not_the_character() {
    // the underwater censor remover: a flag set by the swim icon, a texture that shows without any character
    let swim = "[KeyFH]\nkey = ctrl alt 0\n$fh = 0,1\n\n[Present]\npost $submerged_start = 0\n\n\
[TextureOverrideSwimIcon]\nhash = 45cbdd97\n$submerged_start = 1\n";
    let mut d = vec![idoc("Water.ini", swim)];
    assert_eq!(read_keys("m", &d).on_screen, "cant");
    on_screen_docs(&mut d, None, &Signs::default());
    assert!(!d[0].changed());
    // a weapon check (`$detectskyward`, held by whoever holds the weapon) doesn't outrank the body
    let weapon = "[KeySwap]\nkey = VK_DOWN\n$swapvar = 0,1\n\n[Present]\npost $detectskyward = 0\n\n\
[TextureOverrideSkyward]\nhash = 0a0b0c0d\n$detectskyward = 1\n\n[TextureOverrideHuTaoPosition]\nhash = 11112222\nvb0 = ResourceA\n";
    let out = rt("HuTao.ini", weapon, |d| { assert!(on_screen_docs(d, None, &Signs::default()).is_empty()); });
    assert_eq!(flagged(&out), ["TextureOverrideHuTaoPosition"]);
    // part checks named after buffers (`$position`, `$blend`) on a back accessory: the body's Blend wins
    let parts = "[KeySwapTop]\nkey = alt 1\n$top = 0,1\n\n[Present]\npost $position = 0\npost $blend = 0\n\n\
[TextureOverrideMiyabiBodyBlend]\nhash = 9a4227c8\nvb2 = ResourceBlend\nif DRAW_TYPE == 1\n\tvb0 = ResourceBodyPosition\n\tdraw = 12713, 0\nendif\n\n\
[TextureOverrideMiyabiBackAccBlend]\nhash = a69b6bc7\n$blend = 1\n\n[TextureOverrideMiyabiBackAccPosition]\nhash = 7927e483\n$position = 1\n";
    let out = rt("Miyabi.ini", parts, |d| { on_screen_docs(d, None, &Signs::default()); });
    assert_eq!(flagged(&out), ["TextureOverrideMiyabiBodyBlend"]);
    // gachamod's own flag from an earlier pick doesn't vouch for that pick
    let ours = "[Present]\npost $gachamod_onscreen = 0\n\n[TextureOverrideSwimIcon]\nhash = 45cbdd97\n$gachamod_onscreen = 1\n";
    let d = doc(ours);
    assert!(draw_sections(&d, &sections(&d), &Signs::default()).is_empty());
}

#[test]
fn weapons_in_a_character_file_are_left_out() {
    // Raiden and her weapon in one file: the weapon's Position is the better kind of section, but any character
    // can hold the weapon
    let both = "[KeySwap]\nkey = VK_DOWN\n$swapvar = 0,1\n\n\
[TextureOverrideEngulfingLightningPosition]\nhash = 0a0b0c0d\nvb0 = ResourceWeapon\n\n\
[TextureOverrideRaidenShogunHead]\nhash = 11112222\nmatch_first_index = 0\nib = ResourceHeadIB\n";
    let signs = Signs::of("gi");
    let out = rt("RaidenShogun.ini", both, |d| { assert!(on_screen_docs(d, None, &signs).is_empty()); });
    assert_eq!(flagged(&out), ["TextureOverrideRaidenShogunHead"]);
    // with no section named after a character, every candidate stays as before
    let out = rt("RaidenShogun.ini", both, |d| { on_screen_docs(d, None, &Signs::default()); });
    assert_eq!(flagged(&out), ["TextureOverrideEngulfingLightningPosition"]);
    // short names don't match inside other words ("Ei" in "Weight")
    assert!(!signs.words.iter().any(|w| w.chars().count() < 4));
}

#[test]
fn toggles_work_with_every_model_of_the_character() {
    // the model far away has sections of another kind than the one close up, a pet and a health bar are there without her
    let mod_of = |named: &str| format!("[KeySwap]\nkey = VK_DOWN\n$swapvar = 0,1\n\n\
[TextureOverride{named}HairPosition]\nhash = 0a0b0c0d\nvb0 = ResourceHair\n\n\
[TextureOverrideFar]\nhash = 01c57af2\nmatch_first_index = 0\nib = ResourceFarIB\n\n\
[TextureOverrideFarTexture]\nhash = 11112222\nps-t0 = ResourceFar\n");
    let zzz = Signs::of("zzz");
    let out = rt("Piper.ini", &mod_of("Piper"), |d| { assert!(on_screen_docs(d, None, &zzz).is_empty()); });
    assert_eq!(flagged(&out), ["TextureOverridePiperHairPosition", "TextureOverrideFar"]);
    // where nothing is known about hashes it stays with the best kind
    let out = rt("Piper.ini", &mod_of("Piper"), |d| { on_screen_docs(d, None, &Signs::default()); });
    assert_eq!(flagged(&out), ["TextureOverridePiperHairPosition"]);
    // Xiangling's bear stays when she is switched out: beside her body it doesn't count, by itself it is all there is
    let bear = "[KeySwap]\nkey = VK_DOWN\n$swapvar = 0,1\n\n[TextureOverrideBear]\nhash = f05857b1\nmatch_first_index = 0\nib = ResourceBear\n";
    let both = format!("{bear}\n[TextureOverrideBody]\nhash = BODY\nmatch_first_index = 0\nib = ResourceBody\n").replace("BODY", "6bb79582");
    let gi = Signs::of("gi");
    assert_eq!(flagged(&rt("Xiangling.ini", &both, |d| { on_screen_docs(d, None, &gi); })), ["TextureOverrideBody"]);
    assert_eq!(flagged(&rt("Xiangling.ini", bear, |d| { on_screen_docs(d, None, &gi); })), ["TextureOverrideBear"]);
}

#[test]
fn draws_in_command_lists_count() {
    // merged mods bind vb0 in a command list per skin: the Position section is still the best one
    let merged = "[KeySwap]\nkey = VK_DOWN\n$swapvar = 0,1\n\n\
[TextureOverrideAyakaPosition]\nhash = 11112222\nrun = CommandListAyakaPosition\n\n\
[CommandListAyakaPosition]\nif $swapvar == 0\n\tvb0 = ResourceAyakaPosition.0\nelse\n\tvb0 = ResourceAyakaPosition.1\nendif\n\n\
[TextureOverrideAyakaHead]\nhash = 33334444\nmatch_first_index = 0\nrun = CommandListAyakaHead\n";
    let out = rt("merged.ini", merged, |d| { on_screen_docs(d, None, &Signs::default()); });
    assert_eq!(flagged(&out), ["TextureOverrideAyakaPosition"]);
}

/// Two keys (one with the author's condition, one without) and a body, edited by the in-game menu and by "only
/// while on screen" in turn.
const STACK: &str = "[KeySwapTop]\ncondition = $active == 0\nkey = alt 1\n$top = 1,2\n\n[KeySwapShadow]\nkey = alt 7\n$shadow = 0,1\n\n\
[TextureOverrideMiyabiBodyBlend]\nhash = 9a4227c8\nvb2 = ResourceBlend\nif DRAW_TYPE == 1\n\tvb0 = ResourceBodyPosition\n\tdraw = 12713, 0\nendif\n";

fn keys_on(t: &str) -> String { let mut d = vec![idoc("Miyabi.ini", t)]; on_screen_docs(&mut d, None, &Signs::default()); text(&d[0]) }
fn keys_off(t: &str) -> String { let mut d = doc(t); strip_on_screen(&mut d); String::from_utf8(d.to_bytes()).unwrap() }
fn menu(t: &str, group: u32, slot: u32) -> String { crate::live::wrap(t, group, slot).unwrap().unwrap() }

/// The live `condition =` values of a section.
fn conds(t: &str, section: &str) -> Vec<String> {
    let d = doc(t);
    let s = sections(&d).into_iter().find(|s| s.name == section).unwrap();
    d.lines[s.head + 1..s.end].iter().filter_map(|l| kv(l).filter(|(k, _)| k == "condition").map(|(_, v)| v.to_string())).collect()
}

#[test]
fn menu_and_on_screen_stack_in_either_order() {
    let g10 = "$\\gachamod\\live\\g10 == 2 && $\\gachamod\\live\\open == 0";
    // the menu first, then on screen, then the mod moves to another group
    let moved = menu(&keys_on(&menu(STACK, 6, 1)), 10, 2);
    assert_eq!(conds(&moved, "KeySwapTop"), [format!("(($active == 0) && $gachamod_onscreen == 1) && {g10}")], "{moved}");
    assert_eq!(conds(&moved, "KeySwapShadow"), [format!("($gachamod_onscreen == 1) && {g10}")], "{moved}");
    let k = read_keys("m", &[idoc("Miyabi.ini", &moved)]);
    assert_eq!(k.on_screen, "on");
    assert_eq!(k.keys[0].condition.as_deref(), Some("$active == 0"), "the author's part, without either gate");
    assert_eq!(k.keys[1].condition, None);
    // each comes out on its own, in either order, and the file is the author's again
    let off = keys_off(&moved);
    assert_eq!(conds(&off, "KeySwapTop"), [format!("($active == 0) && {g10}")], "{off}");
    assert_eq!(conds(&off, "KeySwapShadow"), [g10.to_string()], "{off}");
    assert_eq!(crate::live::unwrap(&off), STACK);
    assert_eq!(keys_off(&crate::live::unwrap(&moved)), STACK);
    // on screen first, then the menu, moved too
    let moved = menu(&menu(&keys_on(STACK), 6, 1), 10, 2);
    assert_eq!(conds(&moved, "KeySwapTop"), [format!("(($active == 0) && $gachamod_onscreen == 1) && {g10}")], "{moved}");
    assert_eq!(crate::live::unwrap(&keys_off(&moved)), STACK);
    assert_eq!(keys_off(&crate::live::unwrap(&moved)), STACK);
}

#[test]
fn the_menu_repairs_keys_an_older_version_doubled() {
    // what an older version left after a mod with both moved from group 6 to group 10
    let g6 = "$\\gachamod\\live\\g6 == 1 && $\\gachamod\\live\\open == 0";
    let g10 = "$\\gachamod\\live\\g10 == 2 && $\\gachamod\\live\\open == 0";
    let broken = format!("[KeySwapTop]\n; gachamod:was condition = $active == 0\ncondition = ($active == 0) && {g10}\n\
condition = (($active == 0) && {g6}) && $gachamod_onscreen == 1\nkey = alt 1\n\n\
[KeySwapShadow]\n; gachamod:was condition = ({g6}) && $gachamod_onscreen == 1\ncondition = (({g6}) && $gachamod_onscreen == 1) && {g10}\nkey = alt 7\n");
    let clean = crate::live::unwrap(&broken);
    assert_eq!(clean, "[KeySwapTop]\n; gachamod changed the next line (keys only while on screen). It was: condition = $active == 0\n\
condition = ($active == 0) && $gachamod_onscreen == 1\nkey = alt 1\n\n\
[KeySwapShadow]\n; gachamod added the next line (keys only while on screen)\ncondition = $gachamod_onscreen == 1\nkey = alt 7\n");
    // gated again on its group: one condition per key, nothing from group 6
    let again = menu(&broken, 10, 2);
    assert_eq!(conds(&again, "KeySwapTop"), [format!("(($active == 0) && $gachamod_onscreen == 1) && {g10}")], "{again}");
    assert_eq!(conds(&again, "KeySwapShadow"), [format!("($gachamod_onscreen == 1) && {g10}")], "{again}");
    // and on screen still comes out
    assert_eq!(keys_off(&clean), "[KeySwapTop]\ncondition = $active == 0\nkey = alt 1\n\n[KeySwapShadow]\nkey = alt 7\n");
    // an author's own second condition line is left alone
    let two = "[KeyA]\ncondition = $a == 1\ncondition = $b == 1\nkey = x\n";
    assert_eq!(crate::live::unwrap(two), two);
}

#[test]
fn ui_and_texture_mods() {
    let ui = "[KeyHideHud]\nkey = no_modifiers VK_F11\ntype = toggle\n$hide = 1\n\n[ShaderOverrideHud]\nhash = 0123456789abcdef\nif $hide\n\thandling = skip\nendif\n";
    assert_eq!(read_keys("m", &[idoc("hud.ini", ui)]).on_screen, "global");
    let tex = "[KeyColor]\nkey = ctrl c\ntype = cycle\n$color = 0,1,2\n\n[TextureOverrideHairDiffuse]\nhash = 0a0b0c0d\nthis = ResourceHair\n";
    let mut d = vec![idoc("hair.ini", tex)];
    assert_eq!(read_keys("m", &d).on_screen, "cant");
    assert!(!on_screen_docs(&mut d, None, &Signs::default()).is_empty());
    // the AI helper (or the user) names the section, and it works
    let pick = [DrawRef { ini: "hair.ini".into(), section: "TextureOverrideHairDiffuse".into() }];
    let mut d = vec![idoc("hair.ini", tex)];
    assert!(on_screen_docs(&mut d, Some(&pick), &Signs::default()).is_empty());
    let out = text(&d[0]);
    assert!(out.contains("[TextureOverrideHairDiffuse]\nhash = 0a0b0c0d\n; gachamod added the next line (keys only while on screen)\n$gachamod_onscreen = 1\n"), "{out}");
    assert_eq!(read_keys("m", &[idoc("hair.ini", &out)]).on_screen, "on");
    let mut back = vec![idoc("hair.ini", &out)];
    strip_on_screen(&mut back[0].doc);
    assert_eq!(text(&back[0]), tex);
}

#[test]
fn rebinds_and_on_screen_undo_separately() {
    let t = KeyTarget { ini: "a.ini".into(), section: "KeySwap".into(), field: "key".into(), index: 0 };
    let mut d = vec![idoc("a.ini", PLAIN)];
    on_screen_docs(&mut d, None, &Signs::default());
    rebind_doc(&mut d[0].doc, "a.ini", &t, "VK_F6").unwrap();
    set_off_doc(&mut d[0].doc, "a.ini", "KeyHat", true).unwrap();
    // keys back: the on-screen part stays
    let mut a = vec![idoc("a.ini", &text(&d[0]))];
    reset_doc(&mut a[0].doc);
    let ka = read_keys("m", &[idoc("a.ini", &text(&a[0]))]);
    assert_eq!(ka.on_screen, "on");
    assert!(!ka.changed);
    // on screen off: the key changes stay
    let mut b = vec![idoc("a.ini", &text(&d[0]))];
    strip_on_screen(&mut b[0].doc);
    let kb = read_keys("m", &[idoc("a.ini", &text(&b[0]))]);
    assert_eq!(kb.on_screen, "off");
    assert!(kb.changed);
    assert_eq!(kb.keys[0].lines[0].label, "F6");
    reset_doc(&mut b[0].doc);
    assert_eq!(text(&b[0]), PLAIN);
}

#[test]
fn utf16_inis_are_edited_in_utf16() {
    let src = "[KeySwap]\r\nkey = VK_DOWN\r\n\r\n[TextureOverrideBodyPosition]\r\nhash = 1a2b3c4d\r\nvb0 = ResourceBody\r\n";
    let bytes: Vec<u8> = [0xFF, 0xFE].into_iter().chain(src.encode_utf16().flat_map(|u| u.to_le_bytes())).collect();
    let mut d = vec![IniDoc { rel: "a.ini".into(), abs: PathBuf::from("a.ini"), raw: bytes.clone(), doc: Doc::from_bytes(&bytes) }];
    on_screen_docs(&mut d, None, &Signs::default());
    let out = d[0].doc.to_bytes();
    assert_eq!(&out[..2], &[0xFF, 0xFE]);
    let back = Doc::from_bytes(&out);
    assert!(back.text().contains("condition = $gachamod_onscreen == 1\r\n"));
    let mut b = back.clone();
    strip_on_screen(&mut b);
    assert_eq!(b.to_bytes(), bytes);
}

#[test]
fn clash_rules() {
    let c = |s: &str| combo(s).unwrap();
    assert!(overlap(&c("VK_UP"), &c("up")));
    assert!(overlap(&c("VK_UP"), &c("ctrl VK_UP")), "Ctrl+Up fires a plain Up binding too");
    assert!(!overlap(&c("no_modifiers VK_UP"), &c("ctrl VK_UP")));
    assert!(!overlap(&c("no_ctrl 1"), &c("CTRL 1")));
    assert!(overlap(&c("no_alt 1"), &c("CTRL 1")));
    assert!(overlap(&c("no_modifiers /"), &c("VK_OEM_2")));
    assert!(overlap(&c("XB_A"), &c("XB2_A")));
    assert!(!overlap(&c("XB_A"), &c("XB_LEFT_SHOULDER XB_A")));
    assert!(overlap(&c("0x41"), &c("a")));
    assert!(!overlap(&c("VK_UP"), &c("VK_DOWN")));
}

fn mod_at(dir: &Path, id: &str, character: Option<&str>) -> ModEntry {
    ModEntry {
        id: id.into(), name: format!("Mod {id}"), path: dir.to_string_lossy().into_owned(), enabled: true,
        character: character.map(String::from), has_keys: true, ..Default::default()
    }
}

#[test]
fn finds_real_clashes_only() {
    let base = temp("clash");
    let write = |name: &str, text: &str| { let d = base.join(name); fs::create_dir_all(&d).unwrap(); fs::write(d.join("m.ini"), text).unwrap(); d };
    let plain = |key: &str| format!("[KeySwap]\nkey = {key}\ntype = cycle\n$swapvar = 0,1\n\n[TextureOverrideXPosition]\nhash = 1a2b3c4d\nvb0 = ResourceX\n");
    let gated = |key: &str| format!("[Constants]\nglobal $active\n[Present]\npost $active = 0\n[KeySwap]\ncondition = $active == 1\nkey = {key}\ntype = cycle\n$swapvar = 0,1\n\n[TextureOverrideXPosition]\nhash = 1a2b3c4d\nvb0 = ResourceX\n$active = 1\n");
    let a = write("a", &plain("VK_DOWN"));
    let b = write("b", &gated("no_modifiers VK_DOWN"));
    let c = write("c", &gated("VK_DOWN"));
    let d = write("d", &gated("VK_DOWN"));
    // nobody knows who this one is for, and its mesh is its own
    let e = write("e", &plain("ctrl VK_DOWN").replace("1a2b3c4d", "5e6f7a8b"));
    let f = write("f", &plain("no_ctrl VK_UP"));
    let g = write("g", &plain("ctrl VK_UP"));
    let find_clashes = |mods: &[ModEntry]| find_clashes(mods, &clash_lines(mods));
    // a (any time) clashes with b, c, d and e; c and d are the same character; b and c aren't; f and g never fire together
    let mods = vec![mod_at(&a, "a", Some("Ellen")), mod_at(&b, "b", Some("Miyabi")), mod_at(&c, "c", Some("Ellen")),
        mod_at(&d, "d", Some("Ellen")), mod_at(&e, "e", None), mod_at(&f, "f", None), mod_at(&g, "g", None)];
    let found = find_clashes(&mods);
    let said = |c: &KeyClash| (c.fix.clone(), c.keys.iter().map(|k| format!("{}{}", k.mod_id, if k.moves { " moves" } else { "" })).collect::<Vec<_>>(), c.others.iter().map(|o| o.mod_id.clone()).collect::<Vec<_>>());
    let strs = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    // a, c and d are for one character, so waiting can't end that: two of them take another key. a and e work any time, and
    // waiting ends that. b waits until it's on screen, so it isn't at fault anywhere
    assert_eq!(found.iter().map(said).collect::<Vec<_>>(), [("key".to_string(), strs(&["a", "c moves", "d moves"]), strs(&[])), ("check".to_string(), strs(&["a", "e"]), strs(&["b", "c", "d"]))]);
    assert!(found[1].keys[0].fixable && !found[0].keys[1].fixable);
    // one that always listens beside many that wait: only that one is named
    let found = find_clashes(&[mod_at(&b, "b", Some("Miyabi")), mod_at(&a, "a", Some("Burnice")), mod_at(&c, "c", Some("Ellen"))]);
    assert_eq!((found.len(), found[0].keys.len(), found[0].keys[0].mod_id.as_str(), found[0].others.len()), (1, 1, "a", 2));
    // only gated mods for different characters: nothing
    let found = find_clashes(&[mod_at(&b, "b", Some("Miyabi")), mod_at(&c, "c", Some("Ellen"))]);
    assert!(found.is_empty());
    // for one character the check is never the way out, whether both work any time or neither does, and however the name is written
    for pair in [[mod_at(&a, "a", Some("Ellen")), mod_at(&e, "e", Some("ellen"))], [mod_at(&c, "a", Some("Ellen")), mod_at(&d, "e", Some("Ellen"))]] {
        assert_eq!(find_clashes(&pair).iter().map(said).collect::<Vec<_>>(), [("key".to_string(), strs(&["a", "e moves"]), strs(&[]))]);
    }
    // nobody knows who they are for, and both draw the same mesh
    let body = |key: &str| format!("{}\n[TextureOverrideXIB]\nhash = 9a8b7c6d\nib = ResourceIB\ndrawindexed = auto\n", plain(key));
    let (h, i) = (write("h", &body("VK_DOWN")), write("i", &body("VK_DOWN")));
    assert_eq!(find_clashes(&[mod_at(&h, "h", None), mod_at(&i, "i", None)]).iter().map(said).collect::<Vec<_>>(), [("key".to_string(), strs(&["h", "i moves"]), strs(&[]))]);
    // one that draws nobody can't wait, so it's the one that moves
    let menu = write("menu", "[KeyMenu]\nkey = VK_DOWN\ntype = cycle\n$menu = 0,1\n\n[TextureOverrideHud]\nhash = 0badf00d\nps-t0 = ResourceHud\n");
    assert_eq!(find_clashes(&[mod_at(&c, "c", Some("Ellen")), mod_at(&menu, "menu", None)]).iter().map(said).collect::<Vec<_>>(), [("key".to_string(), strs(&["menu moves"]), strs(&["c"]))]);
    // off mods and off keys don't count
    let mut off = mod_at(&a, "a", None);
    off.enabled = false;
    assert!(find_clashes(&[off, mod_at(&e, "e", None)]).is_empty());
    let _ = fs::remove_dir_all(base);
}

/// Seen in two mods of the owner: the author limits every key but the one of an extra file, whose own check is set when the part is
/// drawn and never cleared. One press covers what was forgotten, the rest stays as the author wrote it, and Undo's strip takes it out.
#[test]
fn the_keys_an_author_forgot_can_wait_too() {
    let main = "[Constants]\nglobal $active\n[Present]\npost $active = 0\n[KeyTop]\ncondition = $active == 1\nkey = alt VK_UP\ntype = cycle\n$top = 0,1\n\n[TextureOverrideDanPosition]\nhash = 1a2b3c4d\nvb0 = ResourceX\n$active = 1\n";
    let extra = "[Constants]\nglobal $rhrw = 0\nglobal persist $wing = 0\n\n[KeySwapWing]\ncondition = $rhrw == 1\nkey = alt VK_UP\ntype = cycle\n$wing = 0,1\n\n[TextureOverrideDanWingsPosition]\nhash = 9004a39a\nvb0 = ResourceY\n$rhrw = 1\n";
    let base = temp("forgot");
    let write = |name: &str, files: &[(&str, &str)]| { let d = base.join(name); fs::create_dir_all(&d).unwrap(); for (f, t) in files { fs::write(d.join(f), t).unwrap(); } d };
    let dan = write("dan", &[("Main.ini", main), ("Extra.ini", extra)]);
    let other = write("other", &[("m.ini", main)]);
    let k = keys_in("dan", &dan);
    assert_eq!((k.on_screen.as_str(), k.left), ("own", true));
    let find_clashes = |mods: &[ModEntry]| find_clashes(mods, &clash_lines(mods));
    let mods = [mod_at(&dan, "dan", Some("Remielle Dan")), mod_at(&other, "other", Some("Ellen"))];
    let found = find_clashes(&mods);
    assert_eq!((found.len(), found[0].keys.len(), found[0].keys[0].section.as_str(), found[0].keys[0].fixable), (1, 1, "KeySwapWing", true));
    let mut docs = load(&dan);
    assert!(on_screen_docs(&mut docs, None, &Signs::default()).is_empty());
    for d in docs.iter().filter(|d| d.changed()) { fs::write(&d.abs, d.doc.to_bytes()).unwrap(); }
    assert_eq!(fs::read_to_string(dan.join("Main.ini")).unwrap(), main, "the author's own checks stay");
    assert!(find_clashes(&mods).is_empty());
    let mut docs = load(&dan);
    for d in docs.iter_mut() { strip_on_screen(&mut d.doc); }
    assert!(docs.iter().any(|d| d.rel == "Extra.ini" && d.doc.to_bytes() == extra.as_bytes()), "and it comes out again");
    assert!(!keys_in("other", &other).left);
    let _ = fs::remove_dir_all(base);
}

#[test]
fn mods_on_the_menu_key() {
    let base = temp("menukey");
    let write = |name: &str, key: &str| {
        let d = base.join(name);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("m.ini"), format!("[KeySwap]
key = {key}
type = cycle
$swapvar = 0,1
")).unwrap();
        d
    };
    let (a, b, c) = (write("a", "VK_F7"), write("b", "shift VK_F7"), write("c", "no_modifiers F8"));
    let mods = vec![mod_at(&a, "a", None), mod_at(&b, "b", None), mod_at(&c, "c", None)];
    let names = |key: &str| on_key(&mods, &combo(&crate::hotkeys::migoto_form(key)).unwrap());
    // plain F7 fires a's toggle; Shift+F7 is b's alone
    assert_eq!(names("F7"), vec!["Mod a".to_string()]);
    assert_eq!(names("Shift+F7"), vec!["Mod a".to_string(), "Mod b".to_string()]);
    assert!(names("Ctrl+Alt+M").is_empty());
    let _ = fs::remove_dir_all(base);
}

#[test]
fn outline_for_the_ai_helper() {
    let o = outline_docs(&[idoc("a.ini", PLAIN)]);
    assert_eq!(o.len(), 1);
    assert_eq!(o[0].keys, vec!["KeySwap", "KeyHat"]);
    let pos = o[0].sections.iter().find(|s| s.section == "TextureOverrideAyakaPosition").unwrap();
    assert_eq!(pos.lines, vec!["hash = 1a2b3c4d", "vb0 = ResourceAyakaPosition"]);
    assert!(o[0].sections.iter().all(|s| !s.section.starts_with("Resource")));
}

#[test]
fn edits_through_the_library_with_backups() {
    let root = temp("lib");
    let mods = root.join("Mods");
    let dir = mods.join("Ayaka").join("Swimsuit");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("Ayaka.ini"), PLAIN).unwrap();
    let db = crate::db::Db::memory().unwrap();
    crate::games::save_paths(&db, "gi", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
    let m = crate::library::add_folder(&db, "gi", &dir, None).unwrap();

    let t = KeyTarget { ini: "Ayaka.ini".into(), section: "KeySwap".into(), field: "key".into(), index: 0 };
    let e = rebind(&db, "gi", &m.id, &t, "ctrl VK_F6").unwrap();
    let b = e.backup.expect("a backup");
    assert_eq!(b.files, vec!["Ayaka.ini"]);
    assert_eq!(e.keys.keys[0].lines[0].label, "Ctrl+F6");
    assert!(fs::read_to_string(dir.join("Ayaka.ini")).unwrap().contains("key = ctrl VK_F6\r\n"));
    // the same binding again changes nothing and takes no backup
    assert!(rebind(&db, "gi", &m.id, &t, "ctrl VK_F6").unwrap().backup.is_none());

    let e = on_screen(&db, "gi", &m.id, true, None).unwrap();
    assert_eq!(e.keys.on_screen, "on");
    let os = e.backup.unwrap();
    let e = set_off(&db, "gi", &m.id, "Ayaka.ini", "KeyHat", true).unwrap();
    assert!(e.keys.keys[1].off);
    // one click takes every change out
    let e = put_back(&db, "gi", &m.id).unwrap();
    assert!(!e.keys.changed && e.keys.on_screen == "off");
    assert!(e.backup.is_some(), "and can be undone");
    assert_eq!(fs::read_to_string(dir.join("Ayaka.ini")).unwrap(), PLAIN);
    assert!(put_back(&db, "gi", &m.id).unwrap().backup.is_none(), "nothing left to put back");

    // Undo of the on-screen step puts that file state back; its "before" backup redoes the undo
    let before = backups::restore(&db, &os.id).unwrap();
    assert!(fs::read_to_string(dir.join("Ayaka.ini")).unwrap().contains("key = ctrl VK_F6\r\n"));
    assert!(!fs::read_to_string(dir.join("Ayaka.ini")).unwrap().contains("gachamod_onscreen"));
    backups::restore(&db, &before.id).unwrap();
    assert_eq!(fs::read_to_string(dir.join("Ayaka.ini")).unwrap(), PLAIN);
    backups::restore(&db, &b.id).unwrap();
    assert_eq!(fs::read_to_string(dir.join("Ayaka.ini")).unwrap(), PLAIN);

    // the outline and errors for files that aren't there
    assert_eq!(outline(&db, "gi", &m.id).unwrap()[0].ini, "Ayaka.ini");
    assert!(set_off(&db, "gi", &m.id, "Nope.ini", "KeyHat", true).is_err());
    let _ = fs::remove_dir_all(root);
}

/// A library with one mod made of PLAIN.
fn library_mod(name: &str) -> (PathBuf, PathBuf, crate::db::Db, ModEntry) {
    let root = temp(name);
    let mods = root.join("Mods");
    let dir = mods.join("Ayaka").join("Swimsuit");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("Ayaka.ini"), PLAIN).unwrap();
    let db = crate::db::Db::memory().unwrap();
    crate::games::save_paths(&db, "gi", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
    let m = crate::library::add_folder(&db, "gi", &dir, None).unwrap();
    (root, dir, db, m)
}

/// Seen in a mod of the owner: one namespace over several files, its flag declared and cleared in one, set by a draw in another and handed
/// on each frame, and the keys of a menu in a namespace of its own look at it by name. Those keys wait already.
#[test]
fn files_with_one_namespace_share_their_flags() {
    let base = temp("one-namespace");
    let write = |name: &str, files: &[(&str, &str)]| { let d = base.join(name); fs::create_dir_all(&d).unwrap(); for (f, t) in files { fs::write(d.join(f), t).unwrap(); } d };
    let state = "namespace = Bird\n[Constants]\nglobal $active = 0\nglobal $seen = 0\n[Present]\npost $active = $seen\npost $seen = 0\n";
    let draw = "namespace = Bird\n[TextureOverrideBody]\nhash = 1a2b3c4d\nib = ResourceIB\n$seen = 1\n";
    let face = "namespace = Bird\n[KeyFace]\ncondition = $active\nkey = VK_F1\ntype = cycle\n$face = 0,1\n[TextureOverrideFace]\nhash = 2b3c4d5e\nps-t0 = ResourceFace\n";
    let menu = "namespace = BirdUI\n[KeyToggleUI]\ncondition = $\\Bird\\active\nkey = alt 6\ntype = cycle\n$open = 0,1\n[KeyClick]\ncondition = $open\nkey = VK_LBUTTON\ntype = hold\n$down = 1\n";
    let bird = write("bird", &[("a_state.ini", state), ("b_draw.ini", draw), ("c_face.ini", face), ("d_menu.ini", menu)]);
    let k = keys_in("bird", &bird);
    assert!(k.on_screen == "own" && !k.left && k.keys.len() == 3 && k.keys.iter().all(|e| e.on_screen), "{k:?}");
    // the same mod without any check: one file declares gachamod's flag, and every key waits after it
    let bare = |t: &str| t.replace("condition = $active\n", "").replace("condition = $\\Bird\\active\n", "").replace("$seen = 1\n", "").replace("post $active = $seen\npost $seen = 0\n", "");
    let plain = write("plain", &[("a_state.ini", &bare(state)), ("b_draw.ini", &format!("{}[KeyBody]\nkey = VK_F2\ntype = cycle\n$body = 0,1\n", bare(draw))), ("c_face.ini", &bare(face).replace("ps-t0", "ib")), ("d_menu.ini", &bare(menu))]);
    let mut docs = load(&plain);
    assert!(on_screen_docs(&mut docs, None, &Signs::default()).is_empty());
    let text: String = docs.iter().map(|d| String::from_utf8(d.doc.to_bytes()).unwrap()).collect();
    assert_eq!(text.lines().filter(|l| l.trim().starts_with("global") && l.contains(FLAG)).count(), 1, "{text}");
    let k = read_keys("plain", &docs);
    assert!(k.on_screen == "on" && k.keys.iter().all(|e| e.on_screen), "{k:?}");
    let _ = fs::remove_dir_all(base);
}

/// Each of these is in a mod of the owner's library, and all of them were called "any time" (2026-12-27).
#[test]
fn every_way_an_author_checks_the_screen_counts() {
    let base = temp("ways");
    let on = |name: &str, files: &[(&str, &str)]| {
        let d = base.join(name);
        fs::create_dir_all(&d).unwrap();
        for (f, t) in files { fs::write(d.join(f), t).unwrap(); }
        keys_in(name, &d).keys.iter().map(|e| e.on_screen).collect::<Vec<_>>()
    };
    let key = |cond: &str| format!("[KeyA]\ncondition = {cond}\nkey = VK_F1\ntype = cycle\n$a = 0,1\n");
    let body = |set: &str| format!("[TextureOverrideBody]\nhash = 1a2b3c4d\nib = ResourceIB\n{set}\n");
    // counts down from the last time it was drawn
    let count = |cond: &str| format!("[Constants]\nglobal $active = 0\n[Present]\nif $active > 0\n\tpost $active = $active - 1\nendif\n{}{}", key(cond), body("$active = 2"));
    assert_eq!(on("count", &[("m.ini", &count("$active > 0"))]), [true]);
    // the draw runs a command list of another file, by its bare name or through the namespace
    for run in ["RUN = CommandListBody", "run = CommandList\\Bird\\Body"] {
        let main = format!("namespace = Bird\n[Constants]\nglobal $active = 0\n[Present]\npost $active = 0\n{}{}", key("$active == 1"), body(run));
        assert_eq!(on("list", &[("m.ini", &main), ("draw.ini", "namespace = Bird\n[CommandListBody]\n$active = 1\ndrawindexed = auto\n")]), [true], "{run}");
    }
    // nothing ever sets it, so the key never works at all
    assert_eq!(on("never", &[("m.ini", &format!("[Constants]\nglobal $active\n[Present]\npost $active = 0\n{}{}", key("$active == 1"), body("")))]), [true]);
    // works while the character is NOT there, always (it starts as 1), or from the first time they were seen on
    for (n, t) in [count("$active == 0"), count("!$active"), format!("[Constants]\nglobal $active = 1\n{}{}", key("$active == 1"), body("")), format!("[Constants]\nglobal $active = 0\n{}{}", key("$active == 1"), body("$active = 1"))].iter().enumerate() {
        assert_eq!(on(&format!("no{n}"), &[("m.ini", t)]), [false], "{t}");
    }
    let _ = fs::remove_dir_all(base);
}

/// Two mods of one character both answer while that character is on screen, so the check changes nothing about it. One press gives the
/// second one free keys, and its backup brings the clash back.
#[test]
fn mods_of_one_character_get_free_keys() {
    let (root, dir, db, m) = library_mod("free-key");
    let hat = dir.parent().unwrap().join("Hat");
    fs::create_dir_all(&hat).unwrap();
    fs::write(hat.join("Hat.ini"), PLAIN).unwrap();
    let h = crate::library::add_folder(&db, "gi", &hat, None).unwrap();
    let look = || clashes(&db, "gi").unwrap();
    let ways = |l: &[KeyClash]| { let mut w: Vec<(String, String, Vec<Option<String>>)> = l.iter().map(|c| (c.label.clone(), c.fix.clone(), c.keys.iter().filter(|k| k.moves).map(|k| k.to_label.clone()).collect())).collect(); w.sort(); w };
    let before = ways(&look());
    assert_eq!(before.len(), 4, "{before:?}");
    assert!(before.iter().all(|(_, fix, to)| fix == "key" && to.len() == 1), "{before:?}");
    // a controller's buttons are left to the player, and no key is given out twice
    let mut free: Vec<String> = before.iter().filter_map(|(_, _, to)| to[0].clone()).collect();
    free.sort();
    free.dedup();
    assert_eq!(free.len(), 3, "{before:?}");
    for id in [&m.id, &h.id] { on_screen(&db, "gi", id, true, None).unwrap(); }
    let found = look();
    assert!(found.len() == 4 && found.iter().all(|c| c.fix == "key"), "{found:?}");
    let moves: Vec<&ClashKey> = found.iter().flat_map(|c| &c.keys).filter(|k| k.moves && k.to.is_some()).collect();
    assert!(moves.iter().all(|k| k.mod_id == moves[0].mod_id));
    let list: Vec<KeyMove> = moves.iter().map(|k| KeyMove { target: KeyTarget { ini: k.ini.clone(), section: k.section.clone(), field: k.field.clone(), index: k.index }, binding: k.to.clone().unwrap() }).collect();
    let e = rebind_many(&db, "gi", &moves[0].mod_id, &list).unwrap();
    assert_eq!(ways(&look()).iter().map(|w| w.2.clone()).collect::<Vec<_>>(), [vec![None]], "only the controller's buttons are left");
    crate::backups::restore(&db, &e.backup.unwrap().id).unwrap();
    assert_eq!(look().len(), 4);
    let _ = fs::remove_dir_all(root);
}

/// What else a new key does is said a sentence each: the window translates sentence by sentence, and has no line for
/// two of them joined.
#[test]
fn a_key_that_does_more_says_each_in_a_sentence() {
    let (root, dir, db, m) = library_mod("clash");
    fs::write(dir.join("Ayaka.ini"), format!("{PLAIN}\r\n[KeyBow]\r\nkey = VK_F6\r\ntype = toggle\r\n$bow = 0,1\r\n\r\n[KeyRing]\r\nkey = VK_F6\r\ntype = toggle\r\n$ring = 0,1\r\n")).unwrap();
    let t = KeyTarget { ini: "Ayaka.ini".into(), section: "KeySwap".into(), field: "key".into(), index: 0 };
    assert_eq!(rebind(&db, "gi", &m.id, &t, "VK_F6").unwrap().note.as_deref(), Some("F6 also changes Bow. F6 also changes Ring"));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn taking_on_screen_out_writes_the_kept_original() {
    let (root, dir, db, m) = library_mod("orig");
    let ini = dir.join("Ayaka.ini");
    assert!(on_screen_mods(&db, "gi").unwrap().is_empty());
    on_screen(&db, "gi", &m.id, true, None).unwrap();
    assert_eq!(on_screen_mods(&db, "gi").unwrap().iter().map(|o| o.mod_id.clone()).collect::<Vec<_>>(), vec![m.id.clone()]);
    assert_eq!(originals::original(&db, "gi", &m.id, "Ayaka.ini", &fs::read(&ini).unwrap()).as_deref(), Some(PLAIN.as_bytes()));

    // pretend taking the check out by its markers misses a line: the kept copy still gives back the exact file
    let gated = fs::read(&ini).unwrap();
    let missed = String::from_utf8(gated.clone()).unwrap().replace("global persist $hat = 1\r\n", "global persist $hat = 1\r\nglobal $leftover = 1\r\n");
    originals::keep(&db, "gi", &m.id, &[originals::Write { rel: "Ayaka.ini", before: &gated, clean: PLAIN.as_bytes(), after: missed.as_bytes() }]).unwrap();
    fs::write(&ini, &missed).unwrap();
    let e = on_screen(&db, "gi", &m.id, false, None).unwrap();
    assert_eq!(e.keys.on_screen, "off");
    assert_eq!(fs::read_to_string(&ini).unwrap(), PLAIN);
    assert!(on_screen_mods(&db, "gi").unwrap().is_empty());

    // a rebind stays when only the check comes out, and rebinding back gives the original bytes again
    let t = KeyTarget { ini: "Ayaka.ini".into(), section: "KeySwap".into(), field: "key".into(), index: 0 };
    on_screen(&db, "gi", &m.id, true, None).unwrap();
    rebind(&db, "gi", &m.id, &t, "VK_F7").unwrap();
    on_screen(&db, "gi", &m.id, false, None).unwrap();
    assert!(fs::read_to_string(&ini).unwrap().contains("key = VK_F7\r\n"));
    rebind(&db, "gi", &m.id, &t, "VK_DOWN").unwrap();
    assert_eq!(fs::read_to_string(&ini).unwrap(), PLAIN);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_update_or_a_hand_edit_is_never_rolled_back() {
    let (root, dir, db, m) = library_mod("stale");
    let ini = dir.join("Ayaka.ini");
    on_screen(&db, "gi", &m.id, true, None).unwrap();
    // the user adds a line by hand: taking the check out keeps it, since the kept copy is out of date
    let hand = fs::read_to_string(&ini).unwrap().replace("; Ayaka swimsuit\r\n", "; Ayaka swimsuit\r\n; my note\r\n");
    fs::write(&ini, &hand).unwrap();
    on_screen(&db, "gi", &m.id, false, None).unwrap();
    assert_eq!(fs::read_to_string(&ini).unwrap(), PLAIN.replace("; Ayaka swimsuit\r\n", "; Ayaka swimsuit\r\n; my note\r\n"));

    // the mod is updated to a new version: the next change keeps that version, and putting back gives it, not v1
    let v2 = PLAIN.replace("type = cycle", "type = cycle\r\n; v2");
    fs::write(&ini, &v2).unwrap();
    on_screen(&db, "gi", &m.id, true, None).unwrap();
    put_back(&db, "gi", &m.id).unwrap();
    assert_eq!(fs::read_to_string(&ini).unwrap(), v2);
    let _ = fs::remove_dir_all(root);
}

/// Toggle sections on the given `key =` values, named KeyT0, KeyT1 and so on.
fn toggles(keys: &[&str]) -> String {
    keys.iter().enumerate().map(|(n, k)| format!("[KeyT{n}]\r\nkey = {k}\r\ntype = toggle\r\n$t{n} = 0,1\r\n\r\n")).collect()
}

fn proposals(db: &crate::db::Db, m: &ModEntry) -> Vec<Option<String>> { numpad(db, "gi", &m.id).unwrap().into_iter().map(|n| n.to).collect() }

fn some(list: &[&str]) -> Vec<Option<String>> { list.iter().map(|s| Some(s.to_string())).collect() }

#[test]
fn number_pad_keys_are_found_however_they_are_spelled() {
    let (root, dir, db, m) = library_mod("spell");
    fs::write(dir.join("Ayaka.ini"), toggles(&["VK_NUMPAD1", "numpad2", "0x63", "VK_ADD", "subtract", "MULTIPLY", "VK_DIVIDE", "Decimal", "no_modifiers VK_NUMPAD0",
        "1", "VK_F1", "XB_A"])).unwrap();
    let found = numpad(&db, "gi", &m.id).unwrap();
    let sections: Vec<&str> = found.iter().map(|n| n.section.as_str()).collect();
    assert_eq!(sections, ["KeyT0", "KeyT1", "KeyT2", "KeyT3", "KeyT4", "KeyT5", "KeyT6", "KeyT7", "KeyT8"]);
    assert_eq!(found[3].label, "Num +");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_set_keeps_its_order_and_stays_off_other_keys() {
    let (root, dir, db, m) = library_mod("order");
    let nine: Vec<String> = (1..=9).map(|n| format!("no_modifiers VK_NUMPAD{n}")).collect();
    let nine: Vec<&str> = nine.iter().map(String::as_str).collect();
    fs::write(dir.join("Ayaka.ini"), toggles(&nine)).unwrap();
    // never a digit: the games read it with Alt or Ctrl held too
    assert_eq!(proposals(&db, &m), some(&["Ctrl+F8", "Ctrl+F9", "Ctrl+F11", "Ctrl+F7", "Shift+F8", "Shift+F9", "Shift+F11", "Shift+F7", "Alt+F8"]));
    crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { mods_dir: Some(root.join("Z").to_string_lossy().into_owned()), ..Default::default() }).unwrap();
    fs::create_dir_all(root.join("Z").join("Ellen")).unwrap();
    fs::write(root.join("Z").join("Ellen").join("Ellen.ini"), toggles(&["VK_NUMPAD3", "VK_NUMPAD1", "ctrl VK_NUMPAD1"])).unwrap();
    let z = crate::library::add_folder(&db, "zzz", &root.join("Z").join("Ellen"), None).unwrap();
    let to: Vec<Option<String>> = numpad(&db, "zzz", &z.id).unwrap().into_iter().map(|n| n.to).collect();
    assert_eq!(to, some(&["Ctrl+F11", "Ctrl+F8", "Ctrl+F9"]));

    // another mod that is on holds Ctrl+F8, and the mod's own menu Ctrl+F11
    let other = dir.parent().unwrap().join("Other");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("Other.ini"), toggles(&["no_alt ctrl VK_F8"])).unwrap();
    let o = crate::library::add_folder(&db, "gi", &other, None).unwrap();
    assert!(o.enabled && o.has_keys);
    fs::write(dir.join("Ayaka.ini"), toggles(&["VK_NUMPAD1", "VK_NUMPAD2", "VK_NUMPAD3", "ctrl VK_F11"])).unwrap();
    assert_eq!(proposals(&db, &m), some(&["Ctrl+F9", "Ctrl+F7", "Shift+F8"]));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn one_undo_takes_every_moved_key_back() {
    let (root, dir, db, m) = library_mod("move");
    let ini = dir.join("Ayaka.ini");
    // off lines and controller lines stay as they are, comments and odd spacing too
    let before = format!("; by someone\r\n{}[KeyOff]\r\n; gachamod turned this key off: key = VK_NUMPAD7\r\n$off = 0,1\r\n\r\n[KeyPad]\r\n  key=VK_NUMPAD2\r\nkey = XB_A\r\n$pad = 0,1\r\n",
        toggles(&["VK_NUMPAD1"]));
    fs::write(&ini, &before).unwrap();
    fs::write(dir.join("second.ini"), toggles(&["VK_NUMPAD3"])).unwrap();
    let e = numpad_move(&db, "gi", &m.id).unwrap();
    let after = fs::read_to_string(&ini).unwrap();
    assert!(after.contains("; gachamod changed this key. It was: key = VK_NUMPAD1\r\nkey = no_alt ctrl VK_F8\r\n"), "{after}");
    assert!(after.contains("  key=no_alt ctrl VK_F9\r\nkey = XB_A\r\n"), "{after}");
    assert!(after.contains("; gachamod turned this key off: key = VK_NUMPAD7\r\n"), "{after}");
    assert!(numpad(&db, "gi", &m.id).unwrap().is_empty());
    let b = e.backup.expect("one backup");
    assert_eq!(b.files.len(), 2);
    backups::restore(&db, &b.id).unwrap();
    assert_eq!(fs::read_to_string(&ini).unwrap(), before);
    assert_eq!(fs::read_to_string(dir.join("second.ini")).unwrap(), toggles(&["VK_NUMPAD3"]));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_line_with_no_free_key_stays() {
    let (root, dir, db, m) = library_mod("full");
    let ini = dir.join("Ayaka.ini");
    // unguarded keys fire with any modifier held, so every candidate is used
    let text = toggles(&["VK_NUMPAD1", "VK_F7", "VK_F8", "VK_F9", "VK_F11"]);
    fs::write(&ini, &text).unwrap();
    assert_eq!(proposals(&db, &m), vec![None]);
    assert!(numpad_move(&db, "gi", &m.id).unwrap().backup.is_none());
    assert_eq!(fs::read_to_string(&ini).unwrap(), text);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn more_toggles_than_free_keys_leaves_the_rest() {
    let (root, dir, db, m) = library_mod("many");
    let pad: Vec<String> = (0..=9).map(|n| format!("VK_NUMPAD{n}")).chain(["VK_MULTIPLY", "VK_ADD", "VK_SUBTRACT", "VK_DECIMAL", "VK_DIVIDE"].map(String::from)).collect();
    let pad: Vec<&str> = pad.iter().map(String::as_str).collect();
    let ini = dir.join("Ayaka.ini");
    fs::write(&ini, toggles(&pad)).unwrap();
    let mut want = some(&["Ctrl+F8", "Ctrl+F9", "Ctrl+F11", "Ctrl+F7", "Shift+F8", "Shift+F9", "Shift+F11", "Shift+F7", "Alt+F8", "Alt+F11", "Alt+F7",
        // F8 alone shows gachamod's key list
        "F9", "F11"]);
    want.extend([None, None]);
    assert_eq!(proposals(&db, &m), want);
    numpad_move(&db, "gi", &m.id).unwrap();
    let after = fs::read_to_string(&ini).unwrap();
    assert!(after.contains("key = no_ctrl no_alt no_shift VK_F9\r\n"), "{after}");
    assert!(after.contains("[KeyT13]\r\nkey = VK_DECIMAL\r\n") && after.contains("[KeyT14]\r\nkey = VK_DIVIDE\r\n"), "{after}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn turns_on_after_install_when_asked() {
    let root = temp("install");
    let mods = root.join("Mods");
    let dir = mods.join("Ayaka").join("Swimsuit");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("Ayaka.ini"), PLAIN).unwrap();
    let db = crate::db::Db::memory().unwrap();
    crate::games::save_paths(&db, "gi", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
    let m = crate::library::add_folder(&db, "gi", &dir, None).unwrap();
    let shared = std::sync::Arc::new(std::sync::Mutex::new(db));
    let mut notes = Vec::new();
    after_install(&shared, "gi", std::slice::from_ref(&m), &mut notes);
    assert!(notes.is_empty(), "off unless the setting is on");
    assert_eq!(fs::read_to_string(dir.join("Ayaka.ini")).unwrap(), PLAIN);
    shared.lock().unwrap().set_setting("keys.onScreenOnInstall", "1").unwrap();
    after_install(&shared, "gi", std::slice::from_ref(&m), &mut notes);
    assert_eq!(notes.len(), 1);
    assert!(fs::read_to_string(dir.join("Ayaka.ini")).unwrap().contains("condition = $gachamod_onscreen == 1"));
    // and for all mods: off again, then on
    let r = on_screen_all(&shared, "gi", false).unwrap();
    assert_eq!(r.changed.len(), 1);
    assert_eq!(fs::read_to_string(dir.join("Ayaka.ini")).unwrap(), PLAIN);
    let r = on_screen_all(&shared, "gi", true).unwrap();
    assert_eq!((r.changed.len(), r.skipped.len()), (1, 0));
    let r = on_screen_all(&shared, "gi", true).unwrap();
    assert_eq!((r.changed.len(), r.already), (0, 1));
    let _ = fs::remove_dir_all(root);
}

/// Runs the readers and writers over real mods in a folder given by GACHAMOD_REAL_MODS (each mod copied to a temp
/// folder first) and writes what changed into GACHAMOD_REAL_OUT. `cargo test -p gacha-core real_mods -- --ignored`
#[test]
#[ignore]
fn real_mods() {
    let Ok(src) = std::env::var("GACHAMOD_REAL_MODS") else { return };
    let out = PathBuf::from(std::env::var("GACHAMOD_REAL_OUT").unwrap_or_else(|_| std::env::temp_dir().join("gachamod-real-out").to_string_lossy().into_owned()));
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).unwrap();
    let mut report = String::new();
    let mut entries: Vec<_> = fs::read_dir(&src).unwrap().flatten().filter(|e| e.path().is_dir()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        let x = e.path().join("x");
        if !x.is_dir() { continue; }
        // each mod root: folders with an ini, the way the library finds them
        let roots = crate::install::find_roots(&x).unwrap_or_default();
        for (n, r) in roots.iter().enumerate() {
            let from = if r.key.is_empty() { x.clone() } else { x.join(&r.key) };
            let work = temp(&format!("real-{n}"));
            copy(&from, &work);
            let original: Vec<(String, Vec<u8>)> = ini::mod_inis(&work).into_iter().map(|(a, rel)| (rel, fs::read(a).unwrap())).collect();
            let k = keys_in("m", &work);
            report += &format!("{name} [{}] inis {} keys {} state {} {}\n", r.key, k.inis.len(), k.keys.len(), k.on_screen, k.on_screen_note.clone().unwrap_or_default());
            for e in k.keys.iter().take(40) {
                let lines: Vec<String> = e.lines.iter().map(|l| format!("{}{}={}({})", if l.off { "off " } else { "" }, l.field, l.value, l.label)).collect();
                report += &format!("    {} [{}] {} '{}' {} cond={:?} {}\n", e.ini, e.section, e.kind, e.name, if e.on_screen { "ONSCREEN" } else { "" }, e.condition, lines.join(" | "));
            }
            // on screen, then a rebind of the first key, then everything back
            let mut docs = load(&work);
            let missing = on_screen_docs(&mut docs, None, &Signs::default());
            if let Some(first) = k.keys.iter().find(|e| e.lines.iter().any(|l| !l.off)) {
                let l = first.lines.iter().find(|l| !l.off).unwrap();
                let t = KeyTarget { ini: first.ini.clone(), section: first.section.clone(), field: l.field.clone(), index: l.index };
                let d = docs.iter_mut().find(|d| d.rel == first.ini).unwrap();
                if let Err(err) = rebind_doc(&mut d.doc, &d.rel.clone(), &t, "ctrl alt VK_F7") { report += &format!("    rebind failed: {err}\n"); }
            }
            report += &format!("    on screen missing {missing:?}, changed files {:?}\n", docs.iter().filter(|d| d.changed()).map(|d| d.rel.clone()).collect::<Vec<_>>());
            for d in docs.iter().filter(|d| d.changed()) {
                let safe = format!("{name}-{n}-{}", d.rel.replace(['/', '\\'], "_"));
                fs::write(out.join(format!("{safe}.before")), &d.raw).unwrap();
                fs::write(out.join(format!("{safe}.after")), d.doc.to_bytes()).unwrap();
                crate::xxmi::write_atomic(&d.abs, &d.doc.to_bytes()).unwrap();
            }
            let after = keys_in("m", &work);
            report += &format!("    after: state {} changed {}\n", after.on_screen, after.changed);
            // undo from the files alone
            let mut docs = load(&work);
            for d in docs.iter_mut() { strip_on_screen(&mut d.doc); reset_doc(&mut d.doc); }
            for (rel, bytes) in &original {
                let d = docs.iter().find(|d| &d.rel == rel).unwrap();
                if &d.doc.to_bytes() != bytes { report += &format!("    NOT EXACT after undo: {rel}\n"); }
            }
            let _ = fs::remove_dir_all(&work);
        }
    }
    fs::write(out.join("report.txt"), report).unwrap();
}

fn copy(from: &Path, to: &Path) {
    for e in walkdir::WalkDir::new(from).into_iter().flatten() {
        let rel = e.path().strip_prefix(from).unwrap();
        let dst = to.join(rel);
        if e.file_type().is_dir() { fs::create_dir_all(&dst).unwrap(); } else if e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")) {
            fs::copy(e.path(), &dst).unwrap();
        }
    }
}

#[test]
fn shared_key_settings_make_the_same_file() {
    // the sender's copy: a rebind, a key turned off and "only while on screen"
    let a = temp("share-a");
    let mut d = vec![IniDoc { rel: "a.ini".into(), abs: a.join("a.ini"), raw: PLAIN.as_bytes().to_vec(), doc: doc(PLAIN) }];
    let t = KeyTarget { ini: "a.ini".into(), section: "KeySwap".into(), field: "key".into(), index: 0 };
    rebind_doc(&mut d[0].doc, "a.ini", &t, "ctrl VK_F6").unwrap();
    set_off_doc(&mut d[0].doc, "a.ini", "KeyHat", true).unwrap();
    on_screen_docs(&mut d, None, &Signs::default());
    fs::write(a.join("a.ini"), d[0].doc.to_bytes()).unwrap();
    let (changes, on_screen) = shared_changes(&a);
    assert!(on_screen);
    assert_eq!(changes.len(), 2, "{changes:?}");
    assert!(matches!(&changes[0], KeyChange::Set { value, original, .. } if value == "ctrl VK_F6" && original == "VK_DOWN"), "{changes:?}");
    // the list survives JSON
    let json = serde_json::to_string(&changes).unwrap();
    assert!(json.contains("\"kind\":\"set\"") && json.contains("\"kind\":\"off\""), "{json}");
    let back: Vec<KeyChange> = serde_json::from_str(&json).unwrap();
    // a fresh copy gets the same file
    let mut fresh = vec![idoc("a.ini", PLAIN)];
    assert_eq!(apply_shared_docs(&mut fresh, &back, true, &Signs::default()), 0);
    assert_eq!(text(&fresh[0]), String::from_utf8(d[0].doc.to_bytes()).unwrap());
    // a section the copy doesn't have is counted, the rest still happens
    let mut other = vec![idoc("a.ini", PLAIN)];
    let missing = [KeyChange::Off { ini: "a.ini".into(), section: "KeyNope".into() }, KeyChange::Off { ini: "b.ini".into(), section: "KeySwap".into() }, back[1].clone()];
    assert_eq!(apply_shared_docs(&mut other, &missing, false, &Signs::default()), 2);
    assert!(other[0].changed());
    let _ = fs::remove_dir_all(&a);
}

#[test]
fn reload_bindings_become_a_key_to_press() {
    assert_eq!(press_of("no_modifiers VK_F10"), Some((0x79, vec![], "F10".into())));
    assert_eq!(press_of("ctrl no_alt VK_F5"), Some((0x74, vec![0x11], "Ctrl+F5".into())));
    assert_eq!(press_of("shift alt r"), Some((0x52, vec![0x10, 0x12], "Shift+Alt+R".into())));
    assert_eq!(press_of("VK_HOME"), Some((0x24, vec![], "HOME".into())));
    assert_eq!(press_of("XB_BACK"), None);
    assert_eq!(press_of("no_modifiers"), None);
}

fn read_only(p: &Path, on: bool) {
    let mut perm = fs::metadata(p).unwrap().permissions();
    perm.set_readonly(on);
    fs::set_permissions(p, perm).unwrap();
}

/// Broken text (bad bytes after a BOM, half a UTF-16 character) can't be written back as it was, so it is left alone.
/// Bytes that aren't UTF-8 without a BOM (a code page) are kept one for one.
#[test]
fn knows_text_it_can_keep_exactly() {
    assert!(exact(b"[KeySwap]\r\nkey = x\r\n"));
    assert!(exact(b"; \xC5\xAE\r\nkey = x\n"));
    assert!(!exact(b"\xEF\xBB\xBF; \xFF\r\n"));
    let mut odd: Vec<u8> = [0xFF, 0xFE].into_iter().chain("key = x".encode_utf16().flat_map(|u| u.to_le_bytes())).collect();
    assert!(exact(&odd));
    odd.push(b'x');
    assert!(!exact(&odd));
}

/// When one file of a change can't be written, the ones already written go back, so a mod is never half changed.
#[test]
fn writes_every_file_or_none() {
    let d = temp("all-or-none");
    let (a, b) = (d.join("a.ini"), d.join("b.ini"));
    fs::write(&a, "a1").unwrap();
    fs::write(&b, "b1").unwrap();
    read_only(&b, true);
    assert!(write_all(&[(a.as_path(), b"a1", b"a2"), (b.as_path(), b"b1", b"b2")]).is_err());
    assert_eq!((fs::read(&a).unwrap(), fs::read(&b).unwrap()), (b"a1".to_vec(), b"b1".to_vec()));
    read_only(&b, false);
    write_all(&[(a.as_path(), b"a1", b"a2"), (b.as_path(), b"b1", b"b2")]).unwrap();
    assert_eq!((fs::read(&a).unwrap(), fs::read(&b).unwrap()), (b"a2".to_vec(), b"b2".to_vec()));
    assert_eq!(fs::read_dir(&d).unwrap().count(), 2, "no temporary files left");
    let _ = fs::remove_dir_all(&d);
}

/// A key change to a file that can't be written changes nothing and leaves no Undo behind.
#[test]
fn a_file_that_cant_be_written_changes_nothing() {
    let (root, dir, db, m) = library_mod("read-only");
    let ini = dir.join("Ayaka.ini");
    read_only(&ini, true);
    let t = KeyTarget { ini: "Ayaka.ini".into(), section: "KeySwap".into(), field: "key".into(), index: 0 };
    assert!(rebind(&db, "gi", &m.id, &t, "VK_F7").is_err());
    assert_eq!(fs::read_to_string(&ini).unwrap(), PLAIN);
    assert!(backups::list(&db, Some("gi"), Some(&m.id)).unwrap().is_empty(), "no Undo for a change that didn't happen");
    read_only(&ini, false);
    rebind(&db, "gi", &m.id, &t, "VK_F7").unwrap();
    assert_eq!(backups::list(&db, Some("gi"), Some(&m.id)).unwrap().len(), 1);
    let _ = fs::remove_dir_all(root);
}

/// The shared keys of a real library: GACHAMOD_DB is a copy of the database, GACHAMOD_GAME the game. The mods are only read.
/// `cargo test -p gacha-core real_clashes -- --ignored --nocapture`
#[test]
#[ignore]
fn real_clashes() {
    let (Some(db), Ok(game)) = (std::env::var_os("GACHAMOD_DB"), std::env::var("GACHAMOD_GAME")) else { return };
    for c in clashes(&crate::db::Db::open(Path::new(&db)).unwrap(), &game).unwrap() {
        println!("{} ({}): {} lines at fault, {} mods wait until they're on screen", c.label, c.fix, c.keys.len(), c.others.len());
        for k in &c.keys { println!("    {} [{}] {} {} [{}] on_screen={} fixable={} moves={} to={}", k.name, k.character.as_deref().unwrap_or("-"), k.what, k.ini, k.section, k.on_screen, k.fixable, k.moves, k.to_label.as_deref().unwrap_or("-")); }
    }
}

/// Every mod of a real library as if all were on, read only: where the check is offered it takes, and it's never offered for two mods of
/// one look. Same variables as `real_clashes`; without a game it goes through all of them.
/// `cargo test -p gacha-core real_ways_out -- --ignored --nocapture`
#[test]
#[ignore]
fn real_ways_out() {
    let Some(db) = std::env::var_os("GACHAMOD_DB") else { return };
    let db = crate::db::Db::open(Path::new(&db)).unwrap();
    let mut wrong = Vec::new();
    for game in ["gi", "hsr", "zzz", "wuwa", "hi3", "ef"] {
        let Ok(mut mods) = crate::library::list(&db, game) else { continue };
        for m in &mut mods { m.enabled = true; }
        let lines = clash_lines(&mods);
        let mut found = find_clashes(&mods, &lines);
        give_keys(&db, game, &mods, &lines, &mut found);
        let (check, key): (Vec<&KeyClash>, Vec<&KeyClash>) = found.iter().partition(|c| c.fix == "check");
        let moving: Vec<&ClashKey> = key.iter().flat_map(|c| &c.keys).filter(|k| k.moves).collect();
        // what is left to look at by hand: keys that count as working any time though the author wrote a condition
        if std::env::var_os("GACHAMOD_SHOW").is_some() {
            for m in mods.iter().filter(|m| m.has_keys) {
                for e in keys_in(&m.id, Path::new(&m.path)).keys.iter().filter(|e| !e.on_screen && e.condition.is_some()) { println!("    {} | {} [{}] | {}", m.name, e.ini, e.section, e.condition.as_deref().unwrap_or_default()); }
            }
        }
        println!("{game}: {} mods, {} key lines. {} clashes the check ends, {} that need a key: {} lines move, {} of them have a free one, {} are on a controller", mods.len(), lines.len(), check.len(), key.len(),
            moving.len(), moving.iter().filter(|k| k.to.is_some()).count(), moving.iter().filter(|k| is_pad_binding(&k.value)).count());
        let mut after: HashMap<&str, ModKeys> = HashMap::new();
        for k in check.iter().flat_map(|c| &c.keys) {
            let now = after.entry(&k.mod_id).or_insert_with(|| {
                let mut docs = load(Path::new(&mods.iter().find(|m| m.id == k.mod_id).unwrap().path));
                on_screen_docs(&mut docs, None, &Signs::default());
                read_keys(&k.mod_id, &docs)
            });
            if !now.keys.iter().any(|e| e.ini == k.ini && e.section == k.section && e.on_screen) { wrong.push(format!("{game}: the check doesn't take in {} {} [{}]", k.name, k.ini, k.section)); }
        }
        for c in &check {
            let on: Vec<&ModEntry> = c.keys.iter().map(|k| k.mod_id.as_str()).chain(c.others.iter().map(|o| o.mod_id.as_str())).filter_map(|id| mods.iter().find(|m| m.id == id)).collect();
            for (n, a) in on.iter().enumerate() {
                for b in on[n + 1..].iter().filter(|b| b.id != a.id && b.character.is_some() && b.character == a.character && !crate::library::never_together(a, b)) {
                    // the two of them share this key, so they are in a clash that needs another key as well
                    let both = |c: &KeyClash| [&a.id, &b.id].iter().all(|id| c.keys.iter().any(|k| k.mod_id == **id) || c.others.iter().any(|o| o.mod_id == **id));
                    let share = lines.iter().filter(|l| l.key.mod_id == a.id).any(|l| lines.iter().any(|o| o.key.mod_id == b.id && c.keys.iter().any(|k| k.label == l.key.label || k.label == o.key.label) && overlap(&l.combo, &o.combo)));
                    if share && !key.iter().any(|c| both(c)) { wrong.push(format!("{game}: {} and {} only get the check on {}", a.name, b.name, c.label)); }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong[..wrong.len().min(30)].join("\n"));
}

/// The owner's Chenyu Vale Xianyun has "_" on one toggle, beside "[", "]" and "=" on the others (2026-12-27).
#[test]
fn the_key_somebody_meant() {
    for (written, key) in [("_", "VK_OEM_MINUS"), ("+", "VK_OEM_PLUS"), ("{", "VK_OEM_4"), ("?", "VK_OEM_2"), ("!", "1"), ("ALT+1", "alt 1"), ("Ctrl + J", "ctrl J"), ("ctrl++", "ctrl VK_OEM_PLUS"),
        ("num 1", "VK_NUMPAD1"), ("NUM5", "VK_NUMPAD5"), ("num_3", "VK_NUMPAD3"), ("shift+num 2", "shift VK_NUMPAD2"), ("VK_[", "VK_OEM_4"), ("CONTROL+K", "ctrl K")] {
        assert!(!readable(written), "{written} is read already");
        assert_eq!(meant(written).as_deref(), Some(key), "{written}");
        assert!(readable(key));
    }
    for vague in ["the big one", "a+b", "alt+", "", "F10+", "ß"] { assert_eq!(meant(vague), None, "{vague}"); }
    assert!(same_press("-", "VK_OEM_MINUS") && !same_press("-", "="));
}

#[test]
fn a_key_the_loader_cant_read_is_changed_in_its_place() {
    let text = "[KeySwap]\r\nkey = ]\r\n$a = 0,1\r\n\r\n[KeySwapBracelet]\r\ncondition = $on == 1\r\nkey = _\r\ntype = cycle\r\n$b = 0,1,2\r\n";
    let mut doc = Doc::from_bytes(text.as_bytes());
    let (_, new) = repair_key(&mut doc, "merged.ini", "KeySwapBracelet", "VK_OEM_MINUS").unwrap();
    let out = String::from_utf8(doc.to_bytes()).unwrap();
    assert_eq!(new, "-");
    assert!(out.contains("\r\nkey = VK_OEM_MINUS\r\ntype = cycle") && out.contains("[KeySwap]\r\nkey = ]\r\n"), "{out}");
}
