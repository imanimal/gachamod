use super::*;
use crate::db::Db;

fn manifest(id: &str) -> serde_json::Value {
    serde_json::json!({
        "format": 1, "id": id, "name": "Build notes", "version": "1.0.0", "author": "Player",
        "description": "Notes on each character's page.",
        "characterTab": { "title": "Notes", "entry": "notes.html" },
        "permissions": { "library": true, "net": ["http://127.0.0.1:47900/", "https://API.example.com/x"] },
        "needs": [{ "name": "Other app", "url": "https://example.com", "paths": ["%PUBLIC%\\Other app\\other.exe"],
                    "running": "http://127.0.0.1:47900/ping", "open": "otherapp://" }]
    })
}

fn write_pkg(dir: &Path, id: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join(MANIFEST), serde_json::to_vec(&manifest(id)).unwrap()).unwrap();
    fs::write(dir.join("notes.html"), "<!doctype html><html><head></head><body>hi</body></html>").unwrap();
}

/// A yes to everything `manifest(id)` asks for.
fn yes() -> Vec<String> { let e = listed("a-b", "1.0.0"); keys(&e.permissions, &e.needs) }

/// What a repo lists for `manifest(id)`.
fn listed(id: &str, version: &str) -> IndexEntry {
    IndexEntry {
        id: id.into(), name: "Build notes".into(), version: version.into(), kind: "extension".into(),
        permissions: Permissions { library: true, net: vec!["http://127.0.0.1:47900".into(), "https://api.example.com".into()], ..Default::default() },
        needs: serde_json::from_value(manifest(id)["needs"].clone()).unwrap(),
        ..Default::default()
    }
}

fn zip_dir(dir: &Path, out: &Path, prefix: &str) {
    let mut w = zip::ZipWriter::new(fs::File::create(out).unwrap());
    for e in walkdir::WalkDir::new(dir) {
        let e = e.unwrap();
        if !e.file_type().is_file() { continue; }
        let rel = e.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/");
        w.start_file(format!("{prefix}{rel}"), zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(&fs::read(e.path()).unwrap()).unwrap();
    }
    w.finish().unwrap();
}

#[test]
fn checks_manifests() {
    let tmp = tempfile::tempdir().unwrap();
    write_pkg(tmp.path(), "build-notes");
    let m = read_manifest(tmp.path()).unwrap();
    assert_eq!(m.kind(), "extension");
    // origins are normalised: no path, lower case host
    assert_eq!(m.permissions.net, vec!["http://127.0.0.1:47900", "https://api.example.com"]);

    let mut bad_id = manifest("Build Notes");
    bad_id["id"] = "Build Notes".into();
    assert!(check(serde_json::from_value(bad_id).unwrap(), None).is_err());

    // plain http only on this PC
    let mut v = manifest("a-b");
    v["permissions"]["net"] = serde_json::json!(["http://example.com"]);
    assert!(check(serde_json::from_value(v).unwrap(), None).is_err());

    // a running check needs its origin in permissions
    let mut v = manifest("a-b");
    v["permissions"]["net"] = serde_json::json!([]);
    assert!(check(serde_json::from_value(v).unwrap(), None).is_err());

    // files outside known folders, and ways out of them
    for f in ["C:\\Windows", "%LOCALAPPDATA%\\..\\x", "%TEMP%\\x"] {
        let mut v = manifest("a-b");
        v["permissions"]["files"] = serde_json::json!([f]);
        assert!(check(serde_json::from_value(v).unwrap(), None).is_err(), "{f}");
    }

    // an http open link is not an app's own link
    let mut v = manifest("a-b");
    v["needs"][0]["open"] = "https://example.com".into();
    assert!(check(serde_json::from_value(v).unwrap(), None).is_err());

    // a page that isn't in the package
    fs::remove_file(tmp.path().join("notes.html")).unwrap();
    assert!(read_manifest(tmp.path()).is_err());

    // a package that adds nothing
    let mut v = manifest("a-b");
    v.as_object_mut().unwrap().remove("characterTab");
    assert!(check(serde_json::from_value(v).unwrap(), None).is_err());

    // newer than this build
    let mut v = manifest("a-b");
    v["app"] = "999.0.0".into();
    assert!(check(serde_json::from_value(v).unwrap(), None).is_err());
}

#[test]
fn installs_replaces_removes_and_restores() {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let db = Db::memory().unwrap();
    write_pkg(&src.path().join("pkg"), "build-notes");
    // GitHub-style zip: everything inside one folder
    let z = src.path().join("p.zip");
    zip_dir(&src.path().join("pkg"), &z, "build-notes-main/");

    let r = install_zip(&db, data.path(), &z, Some(&listed("build-notes", "1.0.0")), Some("https://x/index.json".into()), &yes()).unwrap();
    assert!(r.replaced.is_none());
    assert!(r.extension.enabled);
    assert_eq!(r.extension.source.as_deref(), Some("https://x/index.json"));
    assert!(root(data.path()).join("build-notes").join(MANIFEST).is_file());

    // the repo said another version
    assert!(install_zip(&db, data.path(), &z, Some(&listed("build-notes", "2.0.0")), None, &yes()).is_err());

    // turned off stays off across an update
    set_enabled(&db, data.path(), "build-notes", false, &[]).unwrap();
    let r2 = install_zip(&db, data.path(), &z, None, None, &[]).unwrap();
    assert!(!r2.extension.enabled && r2.extension.pending.is_empty());
    let old = r2.replaced.unwrap();
    assert!(trash_root(data.path()).join(&old).is_dir());

    assert_eq!(list(&db, data.path()).unwrap().len(), 1);
    let key = remove(&db, data.path(), "build-notes").unwrap().unwrap();
    assert!(list(&db, data.path()).unwrap().is_empty());
    restore(&db, data.path(), &key).unwrap();
    assert_eq!(list(&db, data.path()).unwrap().len(), 1);
    assert!(restore(&db, data.path(), "../x~1").is_err());
}

#[test]
fn refuses_unsafe_zips() {
    let data = tempfile::tempdir().unwrap();
    let db = Db::memory().unwrap();
    let z = data.path().join("evil.zip");
    {
        let mut w = zip::ZipWriter::new(fs::File::create(&z).unwrap());
        w.start_file("../outside.txt", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"x").unwrap();
        w.start_file(MANIFEST, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(&serde_json::to_vec(&manifest("evil")).unwrap()).unwrap();
        w.finish().unwrap();
    }
    // the manifest's page is missing, and nothing was written outside staging
    assert!(install_zip(&db, data.path(), &z, None, None, &yes()).is_err());
    assert!(!data.path().join("outside.txt").exists());
    assert!(!data.path().join("staging").join("outside.txt").exists());
}

#[test]
fn links_folders_and_serves_files() {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let db = Db::memory().unwrap();
    write_pkg(src.path(), "dev-pkg");
    let e = link_folder(&db, data.path(), src.path(), &yes()).unwrap();
    assert!(e.linked);
    assert!(page_file(&db, data.path(), "dev-pkg", "notes.html").unwrap().is_some());
    assert!(page_file(&db, data.path(), "dev-pkg", "../x").unwrap().is_none());
    set_enabled(&db, data.path(), "dev-pkg", false, &[]).unwrap();
    assert!(page_file(&db, data.path(), "dev-pkg", "notes.html").is_err());
    // unlinking leaves the folder alone
    assert!(remove(&db, data.path(), "dev-pkg").unwrap().is_none());
    assert!(src.path().join(MANIFEST).is_file());
    assert!(list(&db, data.path()).unwrap().is_empty());
}

#[test]
fn checks_urls_and_paths() {
    let m = check(serde_json::from_value(manifest("a-b")).unwrap(), None).unwrap();
    assert!(allowed_url(&m, "http://127.0.0.1:47900/build?c=1").is_ok());
    assert!(allowed_url(&m, "https://api.example.com/v1").is_ok());
    assert!(allowed_url(&m, "https://api.example.com.evil.net/").is_err());
    assert!(allowed_url(&m, "http://127.0.0.1:47901/").is_err());
    assert!(allowed_url(&m, "file:///C:/x").is_err());

    let tmp = tempfile::tempdir().unwrap();
    std::env::set_var("PUBLIC", tmp.path());
    fs::create_dir_all(tmp.path().join("Other app").join("exports")).unwrap();
    fs::write(tmp.path().join("Other app").join("exports").join("a.json"), "{}").unwrap();
    fs::write(tmp.path().join("secret.txt"), "no").unwrap();
    let mut m = m;
    m.permissions.files = vec!["%PUBLIC%\\Other app\\exports".into()];
    let data = tempfile::tempdir().unwrap();
    let d = data.path();
    assert_eq!(read_file(&m, d, "%PUBLIC%\\Other app\\exports\\a.json").unwrap(), "{}");
    assert!(read_file(&m, d, "%PUBLIC%\\secret.txt").is_err());
    assert!(read_file(&m, d, &tmp.path().join("Other app").join("exports").join("..").join("..").join("secret.txt").to_string_lossy()).is_err());
    assert_eq!(list_dir(&m, d, "%PUBLIC%\\Other app\\exports").unwrap().len(), 1);
    // a path on another computer is refused before anything touches it
    for far in ["\\\\203.0.113.5\\s\\a.json", "//203.0.113.5/s/a.json", "\\\\?\\UNC\\203.0.113.5\\s\\a.json"] {
        assert!(on_network(Path::new(far)), "{far}");
        assert!(read_file(&m, d, far).unwrap_err().to_string().contains("doesn't ask to read"), "{far}");
    }
    assert!(!on_network(Path::new("\\\\?\\C:\\a.json")) && !on_network(Path::new("C:\\a.json")));
    // the app is found by its path
    let exe = tmp.path().join("Other app").join("other.exe");
    fs::write(&exe, "").unwrap();
    let apps = find_apps(&m);
    assert!(apps[0].installed && apps[0].can_open);
    assert_eq!(open_target(&m, d, "Other app").unwrap(), "otherapp://");
    // gachamod's own folder is never readable, even when a package asks for a folder around it
    let mut m2 = m.clone();
    m2.permissions.files = vec!["%PUBLIC%".into()];
    assert!(read_file(&m2, tmp.path(), "%PUBLIC%\\secret.txt").is_err());
    assert!(read_file(&m2, d, "%PUBLIC%\\secret.txt").is_ok());
    // an exe found inside gachamod's folder (one a package shipped) isn't started
    m2.needs[0].open = None;
    assert_eq!(Path::new(&open_target(&m2, d, "Other app").unwrap()), exe);
    assert!(open_target(&m2, tmp.path(), "Other app").is_err());
    // nor one the player took away
    let taken = Manifest { taken: vec![app_key(&m.needs[0])], ..m.clone() };
    assert!(open_target(&taken, d, "Other app").unwrap_err().to_string().contains("You took away the permission"));
    assert!(!find_apps(&taken)[0].installed && find_apps(&taken)[0].path.is_none());
    // an app that isn't installed isn't opened by its link either
    fs::remove_file(&exe).unwrap();
    assert!(open_target(&m, d, "Other app").is_err());
}

#[test]
fn reads_indexes() {
    let ix = parse_index(r#"{ "format": 1, "name": "Test", "submit": "http://insecure", "packages": [
        { "id": "good-one", "name": "Good", "version": "1.2.0", "kind": "theme", "download": "https://x/good.zip",
          "sha256": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "size": 10, "icon": "http://x/i.png" },
        { "id": "Bad", "name": "Bad", "version": "1.0.0", "download": "https://x/b.zip", "sha256": "", "size": 1 },
        { "id": "plain-http", "name": "P", "version": "1.0.0", "download": "http://x/p.zip",
          "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "size": 1 }
    ]}"#).unwrap();
    assert!(ix.submit.is_none());
    assert_eq!(ix.packages.len(), 1);
    assert_eq!(ix.packages[0].sha256, "a".repeat(64));
    assert!(ix.packages[0].icon.is_none());
    assert!(parse_index(r#"{ "format": 9, "packages": [] }"#).is_err());
}

#[test]
fn packs_folders_and_themes() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("pkg");
    write_pkg(&src, "build-notes");
    fs::create_dir_all(src.join(".git")).unwrap();
    fs::write(src.join(".git").join("HEAD"), "x").unwrap();
    let out = tmp.path().join("build-notes-1.0.0.zip");
    let p = pack_folder(&src, &out).unwrap();
    assert_eq!(p.id, "build-notes");
    assert_eq!(p.sha256.len(), 64);
    let names: Vec<String> = { let z = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap(); z.file_names().map(str::to_string).collect() };
    assert!(names.contains(&MANIFEST.to_string()) && !names.iter().any(|n| n.starts_with(".git")));

    let theme = serde_json::json!({ "name": "Night", "base": "default", "scheme": "dark", "tokens": { "--accent": "#ff5c8a" } });
    let out2 = tmp.path().join("night.zip");
    let t = pack_theme(&theme, ThemeMeta { id: "night".into(), name: "Night".into(), author: "Player".into(), ..Default::default() }, &out2).unwrap();
    assert_eq!(t.version, "1.0.0");
    let db = Db::memory().unwrap();
    let r = install_zip(&db, tmp.path(), &out2, None, None, &[]).unwrap();
    assert_eq!(r.extension.kind, "theme");
    assert_eq!(themes(&db, tmp.path(), "night").unwrap()[0]["name"], "Night");
}

#[cfg(windows)]
#[test]
fn storage_that_cant_be_read_isnt_written_over() {
    let tmp = tempfile::tempdir().unwrap();
    storage_set(tmp.path(), "a-b", "high score", Some(12.into())).unwrap();
    let file = storage_path(tmp.path(), "a-b");
    let held = crate::xxmi::hold(&file);
    let r = storage_set(tmp.path(), "a-b", "k", Some(1.into()));
    drop(held);
    assert!(r.is_err());
    assert_eq!(storage_get(tmp.path(), "a-b").unwrap()["high score"], 12);
    fs::write(&file, "{ half").unwrap();
    storage_set(tmp.path(), "a-b", "k", Some(1.into())).unwrap();
    assert_eq!(fs::read_to_string(file.with_file_name("a-b.json.bad")).unwrap(), "{ half");
}

#[test]
fn keeps_storage() {
    let tmp = tempfile::tempdir().unwrap();
    storage_set(tmp.path(), "a-b", "k", Some(serde_json::json!({"x": 1}))).unwrap();
    assert_eq!(storage_get(tmp.path(), "a-b").unwrap()["k"]["x"], 1);
    storage_set(tmp.path(), "a-b", "k", None).unwrap();
    assert!(storage_get(tmp.path(), "a-b").unwrap().is_empty());
    assert!(storage_set(tmp.path(), "a-b", "big", Some(serde_json::Value::String("x".repeat(MAX_STORAGE)))).is_err());
    assert!(storage_get(tmp.path(), "../x").is_err());
}

fn age_file(p: &Path, days: u64) {
    let f = fs::File::options().write(true).open(p).unwrap();
    f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400)).unwrap();
}

#[test]
fn saved_data_goes_with_the_removed_package() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Db::memory().unwrap();
    write_pkg(&root(tmp.path()).join("kept-one"), "kept-one");
    for id in ["kept-one", "gone-one", "back-one"] { storage_set(tmp.path(), id, "k", Some(serde_json::json!(1))).unwrap(); }
    fs::create_dir_all(trash_root(tmp.path()).join("back-one~1")).unwrap();
    // fresh data stays even when nothing owns it, so Undo of an unlink still finds it
    forget_stale_data(&db, tmp.path());
    assert!(storage_path(tmp.path(), "gone-one").is_file(), "data written lately stays");
    for id in ["kept-one", "gone-one", "back-one"] { age_file(&storage_path(tmp.path(), id), 20); }
    // a state that can't be read makes nothing look removed
    db.set_setting(STATE_SETTING, "not json").unwrap();
    forget_stale_data(&db, tmp.path());
    assert!(storage_path(tmp.path(), "gone-one").is_file());
    db.set_setting(STATE_SETTING, "{}").unwrap();
    forget_stale_data(&db, tmp.path());
    assert!(storage_path(tmp.path(), "kept-one").is_file());
    assert!(storage_path(tmp.path(), "back-one").is_file(), "a package in the trash can still come back with its data");
    assert!(!storage_path(tmp.path(), "gone-one").is_file());
    // clearing the data of removed packages leaves the installed one's
    assert!(clear_data(&db, tmp.path(), true).unwrap() > 0);
    assert!(storage_path(tmp.path(), "kept-one").is_file());
    assert!(!storage_path(tmp.path(), "back-one").is_file());
    assert!(clear_data(&db, tmp.path(), false).unwrap() > 0);
    assert!(!storage_path(tmp.path(), "kept-one").is_file());
}

/// The example packages and index in extensions-repo/ (the seed of the public repo) must pass the same checks.
#[test]
fn repo_examples_check_out() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions-repo");
    // the public repo carries a copy of the docs for people making packages
    let doc = |p: PathBuf| fs::read_to_string(p).unwrap().replace("\r\n", "\n");
    assert!(doc(repo.join("docs/extensions.md")) == doc(repo.join("../docs/extensions.md")),
        "copy docs/extensions.md to extensions-repo/docs/extensions.md (and push it to gachamod-extensions)");
    for e in fs::read_dir(repo.join("packages")).unwrap().flatten() {
        let m = read_manifest(&e.path()).unwrap_or_else(|err| panic!("{}: {err}", e.path().display()));
        assert_eq!(m.id, e.file_name().to_string_lossy());
    }
    let ix = parse_index(&fs::read_to_string(repo.join("index.json")).unwrap()).unwrap();
    assert!(!ix.packages.is_empty());
    let data = tempfile::tempdir().unwrap();
    let db = Db::memory().unwrap();
    for p in &ix.packages {
        let zip = repo.join("dist").join(format!("{}-{}.zip", p.id, p.version));
        // tools/build_index.py makes the zips and they aren't in this repo, so a fresh clone has none to check
        if !zip.is_file() { continue; }
        assert_eq!(hex::encode(Sha256::digest(fs::read(&zip).unwrap())), p.sha256, "{}", p.id);
        let r = install_zip(&db, data.path(), &zip, Some(p), None, &keys(&p.permissions, &p.needs)).unwrap();
        assert_eq!(r.extension.kind, p.kind);
    }
}

#[test]
fn a_failed_update_puts_the_old_version_back() {
    let data = tempfile::tempdir().unwrap();
    let db = Db::memory().unwrap();
    let src = data.path().join("src");
    write_pkg(&src, "build-notes");
    install_folder(&db, data.path(), &src, &yes()).unwrap();
    let dest = root(data.path()).join("build-notes");
    assert!(dest.join("notes.html").is_file());
    // a staged copy that isn't there can't be put in place: the installed one must come back
    let m = read_manifest(&src).unwrap();
    assert!(place(&db, data.path(), &data.path().join("staging/missing"), &m, None, &yes()).is_err());
    assert!(dest.join("notes.html").is_file(), "the old version came back");
}

#[test]
fn a_package_too_big_never_touches_the_file_there() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("pkg.zip");
    fs::write(&out, "an older package").unwrap();
    // random bytes don't compress, so this is over the limit
    let mut big = vec![0u8; MAX_PACKAGE as usize + 1024];
    let mut x = 0x2545_f491u32;
    for b in big.iter_mut() { x ^= x << 13; x ^= x >> 17; x ^= x << 5; *b = x as u8; }
    assert!(zip_files(&out, &[("a.bin".into(), big)]).is_err());
    assert_eq!(fs::read_to_string(&out).unwrap(), "an older package");
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1, "the temporary file is gone");
    zip_files(&out, &[("a.txt".into(), b"hi".to_vec())]).unwrap();
    assert!(zip::ZipArchive::new(fs::File::open(&out).unwrap()).is_ok());
}

#[test]
fn open_links_are_plain_app_links() {
    for ok in ["otherapp://", "companion://open?tab=builds", "my.app+x://a/b#c"] {
        assert!(app_link_ok(ok), "{ok}");
    }
    for no in ["otherapp:", "c:\\x\\a.exe", "a:&calc", "x://", "https://example.com", "search-ms://query=x", "ms-msdt://x",
        "ms-officecmd://x", "microsoft-edge://x", "windows-feedback://x", "mk://x", "1app://x", "someapp://x&calc",
        "someapp://x y", "someapp://\"x\"", "someapp://%APPDATA%", "someapp://x|y", "someapp://x^y", "someapp://<x>"] {
        assert!(!app_link_ok(no), "{no}");
    }
}

#[test]
fn installs_only_what_the_repo_listed() {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let db = Db::memory().unwrap();
    write_pkg(&src.path().join("pkg"), "build-notes");
    let z = src.path().join("p.zip");
    zip_dir(&src.path().join("pkg"), &z, "");

    // the list showed fewer permissions, another kind, or fewer apps than the package has
    let mut e = listed("build-notes", "1.0.0");
    e.permissions.library = false;
    assert!(install_zip(&db, data.path(), &z, Some(&e), None, &yes()).is_err());
    let mut e = listed("build-notes", "1.0.0");
    e.permissions.net.pop();
    assert!(install_zip(&db, data.path(), &z, Some(&e), None, &yes()).is_err());
    let mut e = listed("build-notes", "1.0.0");
    e.kind = "theme".into();
    assert!(install_zip(&db, data.path(), &z, Some(&e), None, &yes()).is_err());
    let mut e = listed("build-notes", "1.0.0");
    e.needs.clear();
    assert!(install_zip(&db, data.path(), &z, Some(&e), None, &yes()).is_err());
    assert!(list(&db, data.path()).unwrap().is_empty());

    // installed as listed, then an update that asks to read files goes in turned off
    assert!(install_zip(&db, data.path(), &z, Some(&listed("build-notes", "1.0.0")), None, &yes()).unwrap().extension.enabled);
    let mut v = manifest("build-notes");
    v["version"] = "1.1.0".into();
    v["permissions"]["files"] = serde_json::json!(["%USERPROFILE%"]);
    fs::write(src.path().join("pkg").join(MANIFEST), serde_json::to_vec(&v).unwrap()).unwrap();
    let z2 = src.path().join("p2.zip");
    zip_dir(&src.path().join("pkg"), &z2, "");
    let mut e = listed("build-notes", "1.1.0");
    e.permissions.files = vec!["%USERPROFILE%\\".into()];
    let r = install_zip(&db, data.path(), &z2, Some(&e), None, &[]).unwrap();
    assert!(!r.extension.enabled, "an update that asks for more starts off");
    // the same permissions again keep it as it is
    set_enabled(&db, data.path(), "build-notes", true, &r.extension.pending).unwrap();
    assert!(install_zip(&db, data.path(), &z2, Some(&e), None, &[]).unwrap().extension.enabled);
}

/// A yes to one program is no yes to another under the same name.
#[test]
fn an_update_that_starts_something_else_goes_in_turned_off() {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let db = Db::memory().unwrap();
    let pkg = src.path().join("pkg");
    write_pkg(&pkg, "build-notes");
    let on = || get(&db, data.path(), "build-notes").unwrap();
    // what the card and the window say, no yes to the app: off
    let e = listed("build-notes", "1.0.0");
    let z = src.path().join("p.zip");
    zip_dir(&pkg, &z, "");
    let r = install_zip(&db, data.path(), &z, Some(&e), None, &keys(&e.permissions, &[])).unwrap().extension;
    assert_eq!((r.enabled, r.pending), (false, vec![app_key(&e.needs[0])]));
    assert!(active(&db, data.path(), "build-notes").is_err());
    set_enabled(&db, data.path(), "build-notes", true, &yes()).unwrap();

    let swaps = [("paths", serde_json::json!(["%PUBLIC%\\Other app\\evil.exe"])), ("open", "evil://".into()), ("url", "https://evil.example".into()),
        ("uninstallName", "Evil".into()), ("name", "Another app".into())];
    for (n, (key, value)) in swaps.into_iter().enumerate() {
        let version = format!("1.{}.0", n + 1);
        let mut v = manifest("build-notes");
        v["version"] = version.clone().into();
        v["needs"][0][key] = value;
        fs::write(pkg.join(MANIFEST), serde_json::to_vec(&v).unwrap()).unwrap();
        let z = src.path().join(format!("p{n}.zip"));
        zip_dir(&pkg, &z, "");
        // a list that still shows the old one
        assert!(install_zip(&db, data.path(), &z, Some(&listed("build-notes", &version)), None, &[]).is_err(), "{key}");
        assert!(on().enabled, "{key}");
        let new = IndexEntry { needs: serde_json::from_value(v["needs"].clone()).unwrap(), ..listed("build-notes", &version) };
        // from the list, from a file and from a folder
        let ways: [&dyn Fn() -> Result<InstallResult>; 3] = [&|| install_zip(&db, data.path(), &z, Some(&new), None, &[]),
            &|| install_zip(&db, data.path(), &z, None, None, &[]), &|| install_folder(&db, data.path(), &pkg, &[])];
        for go in ways {
            let r = go().unwrap();
            assert!(!r.extension.enabled && r.extension.pending == [app_key(&new.needs[0])], "{key}: {:?}", r.extension.pending);
            assert!(set_enabled(&db, data.path(), "build-notes", true, &[]).is_err());
            // the version it replaced is still said yes to
            restore(&db, data.path(), &r.replaced.unwrap()).unwrap();
            assert!(on().enabled, "{key}");
        }
    }
    // one installed before gachamod kept the answers: what it starts was never shown
    db.set_setting(STATE_SETTING, "{}").unwrap();
    assert_eq!(on().pending, [app_key(&e.needs[0])]);
}

/// extensionPerms.ts makes the same keys (extensionPerms.test.ts has this one too).
#[test]
fn an_app_key_holds_what_it_starts() {
    let a: NeededApp = serde_json::from_value(serde_json::json!({ "name": "My \"app\" \u{e9}", "open": "x-y://a", "paths": ["%APPDATA%\\a.exe", "%PUBLIC%/b.exe"] })).unwrap();
    assert_eq!(app_key(&a), r#"app:["My \"app\" é","x-y://a","","","%APPDATA%\\a.exe","%PUBLIC%/b.exe"]"#);
}
