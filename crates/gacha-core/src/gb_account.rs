//! Signing in to GameBanana (docs/gb-account.md). The user signs in on GameBanana's own page, in their browser when
//! it's built on Firefox (gb_browser) or else in a separate window (src-tauri commands/account.rs); this keeps the
//! session cookie that browser or window ends up with, encrypted for the Windows
//! user (DPAPI), and makes the few calls a click asks for: follow or unfollow a creator, like, subscribe to or thank a
//! mod, and list who the member follows. The cookie never leaves this module except in requests to gamebanana.com, and the UI only ever gets
//! `{ id, name, avatar }`. Owner: ACCOUNT area.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

const API11: &str = "https://gamebanana.com/apiv11";
const API13: &str = "https://gamebanana.com/apiv13";
pub const LOGIN_URL: &str = "https://gamebanana.com/members/account/login";
/// What a request says when GameBanana no longer accepts the session.
pub const SIGNED_OUT: &str = "You're signed out of GameBanana. Sign in again in Settings, GameBanana account";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GbUser { pub id: u64, pub name: String, pub avatar: Option<String> }

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountState {
    /// False while sign-in is turned off (it starts off).
    pub available: bool,
    pub user: Option<GbUser>,
    /// The browser whose session the app uses ("Firefox"), when it came from one (gb_browser).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// The default browser, when signing in can happen there (a Firefox-like one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    /// Everyone who is signed in here, the one in use among them.
    #[serde(default)]
    pub accounts: Vec<Kept>,
}

pub fn is_signed_out(e: &Error) -> bool { matches!(e, Error::Invalid(m) if m == SIGNED_OUT) }

// ── the stored cookie ──

/// The sign-in window's browser name. Requests with the session send it too, since GameBanana and Cloudflare may
/// tie the session to the browser that signed in.
static BROWSER: RwLock<String> = RwLock::new(String::new());

pub fn set_user_agent(ua: &str) {
    if let Ok(mut b) = BROWSER.write() { *b = ua.trim().to_string(); }
}

fn session_file(data_dir: &Path) -> PathBuf { data_dir.join("gb-session.bin") }
/// The login window's own browser data (its cookies stay out of the app's window).
pub fn login_data_dir(data_dir: &Path) -> PathBuf { data_dir.join("gb-login") }

pub fn save_cookie(data_dir: &Path, header: &str) -> Result<()> {
    let sealed = dpapi::protect(header.as_bytes())?;
    crate::dpapi::write_private(&session_file(data_dir), &sealed)
}

pub fn load_cookie(data_dir: &Path) -> Option<String> {
    let sealed = std::fs::read(session_file(data_dir)).ok()?;
    String::from_utf8(dpapi::unprotect(&sealed).ok()?).ok().filter(|s| !s.is_empty())
}

/// Forget the session: the stored cookie and the login window's data. The server session ends on its own.
pub fn forget(data_dir: &Path) {
    let _ = std::fs::remove_file(session_file(data_dir));
    let _ = std::fs::remove_dir_all(login_data_dir(data_dir));
}

// ── several accounts ──

/// A member who signed in here. Their session stays, sealed like the one in use, so changing to them needs no sign-in. The window gets
/// the name, the picture and `ended`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    #[serde(flatten)]
    pub user: GbUser,
    /// GameBanana doesn't take the session any more: they have to sign in again.
    #[serde(default)]
    pub ended: bool,
    /// The browser it came from, and the browser name its requests carry (`set_user_agent`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub browser: String,
}
/// Who they are; the sessions are files.
pub const KEPT_KEY: &str = "account.gbAccounts";
pub const KEPT_DIR: &str = "gb-accounts";
fn kept_file(data_dir: &Path, id: u64) -> PathBuf { data_dir.join(KEPT_DIR).join(format!("{id}.bin")) }

pub fn kept(db: &crate::db::Db) -> Vec<Kept> { db.setting_json(KEPT_KEY).ok().flatten().unwrap_or_default() }

/// Keep this member's session beside the others, in place of an older one of theirs.
pub fn keep(db: &crate::db::Db, data_dir: &Path, who: Kept, header: &str) -> Result<()> {
    std::fs::create_dir_all(data_dir.join(KEPT_DIR))?;
    crate::dpapi::write_private(&kept_file(data_dir, who.user.id), &dpapi::protect(header.as_bytes())?)?;
    let mut all = kept(db);
    match all.iter_mut().find(|k| k.user.id == who.user.id) { Some(k) => *k = who, None => all.push(who) }
    db.set_setting_json(KEPT_KEY, &all)
}
/// Their session, to use again. None when it ended or can't be read by this Windows user.
pub fn kept_cookie(data_dir: &Path, id: u64) -> Option<String> {
    String::from_utf8(dpapi::unprotect(&std::fs::read(kept_file(data_dir, id)).ok()?).ok()?).ok().filter(|s| !s.is_empty())
}
/// GameBanana turned the session away: it goes, and they stay in the list to sign in again.
pub fn end_kept(db: &crate::db::Db, data_dir: &Path, id: u64) {
    let _ = std::fs::remove_file(kept_file(data_dir, id));
    let mut all = kept(db);
    if let Some(k) = all.iter_mut().find(|k| k.user.id == id) { k.ended = true; let _ = db.set_setting_json(KEPT_KEY, &all); }
}
/// Signed out: nothing of them stays.
pub fn drop_kept(db: &crate::db::Db, data_dir: &Path, id: u64) {
    let _ = std::fs::remove_file(kept_file(data_dir, id));
    let mut all = kept(db);
    all.retain(|k| k.user.id != id);
    let _ = if all.is_empty() { db.clear_setting(KEPT_KEY) } else { db.set_setting_json(KEPT_KEY, &all) };
}

/// A folder for the sign-in window where nobody is signed in yet, for one more account. The ones of earlier windows go; one that is
/// still held goes the next time.
pub fn fresh_login_dir(data_dir: &Path) -> PathBuf {
    let home = login_data_dir(data_dir);
    for e in std::fs::read_dir(&home).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("another-")) { let _ = std::fs::remove_dir_all(e.path()); }
    home.join(format!("another-{}", crate::db::now()))
}

/// A Cookie header from the login window's cookies for gamebanana.com: every one of them, since which ones matter
/// isn't known (Cloudflare's may).
pub fn cookie_header<'a>(cookies: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    cookies.into_iter()
        .filter(|(n, v)| !n.is_empty() && !n.contains([';', '=', '\r', '\n']) && !v.contains([';', '\r', '\n']))
        .map(|(n, v)| format!("{n}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

// ── requests ──

async fn send(http: &reqwest::Client, cookie: &str, method: reqwest::Method, url: &str) -> Result<Value> {
    send_with(http, cookie, method, url, None).await
}

/// `send` with a JSON body (writes without one send `{}`).
async fn send_with(http: &reqwest::Client, cookie: &str, method: reqwest::Method, url: &str, body: Option<&Value>) -> Result<Value> {
    if !url.starts_with("https://gamebanana.com/") { return Err(Error::Invalid("Not a GameBanana address".into())); }
    let mut req = http.request(method.clone(), url).header("Cookie", cookie).header("Accept", "application/json")
        .timeout(std::time::Duration::from_secs(20));
    let browser = BROWSER.read().map(|b| b.clone()).unwrap_or_default();
    if !browser.is_empty() { req = req.header(reqwest::header::USER_AGENT, browser); }
    if method != reqwest::Method::GET {
        req = req.header("Content-Type", "application/json").body(body.map_or_else(|| "{}".to_string(), Value::to_string));
    }
    let r = req.send().await.map_err(|e| Error::unreachable("GameBanana", e.without_url()))?;
    let status = r.status().as_u16();
    let text = r.text().await.unwrap_or_default();
    let body: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let code = body.get("_sErrorCode").and_then(Value::as_str).unwrap_or_default();
    if status == 401 || code == "LOGIN_REQUIRED" { return Err(Error::Invalid(SIGNED_OUT.into())); }
    if !(200..300).contains(&status) || !code.is_empty() {
        if let Some(msg) = body.get("_sErrorMessage").and_then(Value::as_str).filter(|m| !m.is_empty()) {
            return Err(Error::Http { status, message: msg.to_string() });
        }
        return Err(match status {
            404 | 410 => Error::Invalid("GameBanana doesn't have that anymore".into()),
            429 | 500..=599 => Error::Http { status, message: "Try again in a minute".into() },
            _ => Error::Http { status, message: "It didn't go through. Try it on GameBanana's site".into() },
        });
    }
    Ok(body)
}

fn user_from(id: u64, page: &Value) -> GbUser {
    let s = |k: &str| page.get(k).and_then(Value::as_str).filter(|v| !v.is_empty()).map(String::from);
    GbUser { id, name: s("_sName").unwrap_or_else(|| format!("Member {id}")), avatar: s("_sHdAvatarUrl").or_else(|| s("_sAvatarUrl")) }
}

/// Who the cookie signs in as, or None when GameBanana answers that it doesn't. GameBanana's own pages read the member
/// from `apiv13/Member/UiConfig` (`_bIsLoggedIn`, `_idMemberRow`, `_sAvatarUrl`); `apiv11/Member/Session` only says
/// whether someone is signed in, so it is the fallback. A request that fails (offline, turned away) is an error, not
/// None.
pub async fn whoami(http: &reqwest::Client, cookie: &str) -> Result<Option<GbUser>> {
    let session = move || async move {
        match send(http, cookie, reqwest::Method::GET, &format!("{API11}/Member/Session")).await {
            Err(e) if is_signed_out(&e) => Ok(None),
            r => r.map(Some),
        }
    };
    let ui = match send(http, cookie, reqwest::Method::GET, &format!("{API13}/Member/UiConfig")).await {
        Ok(v) => v,
        Err(e) if is_signed_out(&e) => return Ok(None),
        Err(_) => match session().await? { Some(v) => v, None => return Ok(None) },
    };
    if ui.get("_bIsLoggedIn").and_then(Value::as_bool) == Some(false) { return Ok(None); }
    let id = ["_idMemberRow", "_idRow"].iter().find_map(|k| ui.get(*k).and_then(id_of))
        .or_else(|| ui.get("_aMember").and_then(|m| m.get("_idRow")).and_then(id_of));
    let Some(id) = id else {
        // signed in, but the answer doesn't say who: ask the session the other way before giving up
        let Some(s) = session().await? else { return Ok(None) };
        let Some(id) = s.get("_idMemberRow").and_then(id_of) else { return Ok(None) };
        let page = send(http, cookie, reqwest::Method::GET, &format!("{API11}/Member/{id}/ProfilePage")).await.unwrap_or(Value::Null);
        return Ok(Some(user_from(id, &page)));
    };
    let page = send(http, cookie, reqwest::Method::GET, &format!("{API11}/Member/{id}/ProfilePage")).await.unwrap_or(Value::Null);
    let mut user = user_from(id, &page);
    if user.avatar.is_none() { user.avatar = ui.get("_sAvatarUrl").and_then(Value::as_str).filter(|v| !v.is_empty()).map(String::from); }
    if user.name.starts_with("Member ") {
        if let Some(n) = ["_sName", "_sUsername"].iter().find_map(|k| ui.get(*k).and_then(Value::as_str).filter(|v| !v.is_empty())) { user.name = n.to_string(); }
    }
    Ok(Some(user))
}

/// A member id as GameBanana writes it: a number, or a number in a string.
fn id_of(v: &Value) -> Option<u64> { v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).filter(|&n| n > 0) }

// ── content settings ──

/// The content ratings that make a mod one for adults, with what GameBanana does with each for guests. Members pick
/// show, warn or hide for every rating; the others (alcohol, blood, violence...) don't decide the app's setting.
const ADULT_RATINGS: [(&str, &str); 7] = [
    ("sa", "warn"), // Skimpy Attire
    ("st", "warn"), // Sexual Themes
    ("sc", "warn"), // Sexual Content
    ("lp", "warn"), // Lewd Angles & Poses
    ("pn", "hide"), // Partial Nudity
    ("nu", "hide"), // Full Nudity
    ("ft", "hide"), // Fetishistic
];

/// What the member's GameBanana content settings say about mods for adults, in the app's words.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdultPref {
    /// "show" when every adult rating is shown there, "hide" when every one is hidden, "blur" for anything else.
    pub mode: String,
    /// The member never changed GameBanana's defaults for these ratings, so they say nothing about what they want.
    pub untouched: bool,
    /// What the member does with each rating there ("sa": "warn"), every rating GameBanana sent, so the app can set
    /// them one by one (src/lib/adult.ts).
    pub ratings: std::collections::BTreeMap<String, String>,
}

/// The app's setting from `_aContentRatingBehaviors` (`{ "sa": "warn", "nu": "hide", ... }`). None when it names none
/// of the adult ratings.
pub fn adult_pref(behaviors: &Value) -> Option<AdultPref> {
    let got: Vec<&str> = ADULT_RATINGS.iter().filter_map(|(code, _)| behaviors.get(code).and_then(Value::as_str)).collect();
    if got.is_empty() { return None; }
    let mode = if got.iter().all(|b| *b == "show") { "show" } else if got.iter().all(|b| *b == "hide") { "hide" } else { "blur" };
    let untouched = ADULT_RATINGS.iter().all(|(code, d)| behaviors.get(code).and_then(Value::as_str) == Some(*d));
    let ratings = behaviors.as_object().map(|o| o.iter().filter_map(|(k, v)| {
        let b = v.as_str().filter(|b| matches!(*b, "show" | "warn" | "hide"))?;
        (k.len() <= 4 && k.chars().all(|c| c.is_ascii_lowercase())).then(|| (k.clone(), b.to_string()))
    }).collect()).unwrap_or_default();
    Some(AdultPref { mode: mode.into(), untouched, ratings })
}

/// Read the member's content settings (read only). None when GameBanana answers as if nobody is signed in, or the
/// answer has no content settings.
pub async fn content_settings(http: &reqwest::Client, cookie: &str) -> Result<Option<AdultPref>> {
    let ui = send(http, cookie, reqwest::Method::GET, &format!("{API13}/Member/UiConfig")).await?;
    if ui.get("_bIsLoggedIn").and_then(Value::as_bool) != Some(true) { return Ok(None); }
    Ok(ui.get("_aContentRatingBehaviors").and_then(adult_pref))
}

/// Follow (subscribe to) a creator, or stop.
pub async fn follow(http: &reqwest::Client, cookie: &str, member: u64, on: bool) -> Result<()> {
    subscribe(http, cookie, "Member", member, on, "GameBanana didn't say which follow to remove. Unfollow on the creator's page").await
}

/// Subscribe to a mod on GameBanana, or stop. gachamod watches subscribed mods itself (src/lib/subscriptions.ts).
pub async fn subscribe_mod(http: &reqwest::Client, cookie: &str, mod_id: u64, on: bool) -> Result<()> {
    subscribe(http, cookie, "Mod", mod_id, on, "GameBanana didn't say which subscription to remove. Unsubscribe on the mod's page").await
}

/// Subscribe to a member or a mod, or stop. The page says whether the member already is, and the row to delete.
/// Mod pages are read from apiv13, as GameBanana's own page does; member pages from apiv11, as follow always has.
async fn subscribe(http: &reqwest::Client, cookie: &str, model: &str, id: u64, on: bool, no_row: &str) -> Result<()> {
    let api = if model == "Member" { API11 } else { API13 };
    let page = send(http, cookie, reqwest::Method::GET, &format!("{api}/{model}/{id}/ProfilePage")).await?;
    let subscribed = page.get("_bAccessorIsSubscribed").and_then(Value::as_bool).unwrap_or(false);
    if subscribed == on { return Ok(()); }
    if on {
        send(http, cookie, reqwest::Method::POST, &format!("{API13}/{model}/{id}/Subscription/Add")).await?;
    } else {
        let Some(row) = page.get("_idAccessorSubscriptionRow").and_then(id_of) else { return Err(Error::Invalid(no_row.into())) };
        send(http, cookie, reqwest::Method::DELETE, &format!("{API13}/Subscription/{row}")).await?;
    }
    Ok(())
}

/// Like a mod, or take the like back.
pub async fn like(http: &reqwest::Client, cookie: &str, mod_id: u64, on: bool) -> Result<()> {
    let method = if on { reqwest::Method::POST } else { reqwest::Method::DELETE };
    send(http, cookie, method, &format!("{API13}/Mod/{mod_id}/Like")).await.map(|_| ())
}

/// What the signed-in member has done on a mod, and what thanking it would cost. Anything GameBanana leaves out is
/// None, and the app keeps what it remembers.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModMe {
    pub liked: Option<bool>,
    pub subscribed: Option<bool>,
    pub thanked: Option<bool>,
    /// The member made it. GameBanana's page offers no like, subscribe or thanks then.
    pub own: Option<bool>,
    /// The member's GameBanana points.
    pub points: Option<u64>,
    /// The member's first thanks of the day costs no points.
    pub free_thank: Option<bool>,
}

/// Read only: the mod's page and the member's UiConfig, as the member sees them.
pub async fn mod_me(http: &reqwest::Client, cookie: &str, mod_id: u64) -> Result<ModMe> {
    let (page_url, ui_url) = (format!("{API13}/Mod/{mod_id}/ProfilePage"), format!("{API13}/Member/UiConfig"));
    let (page, ui) = tokio::join!(
        send(http, cookie, reqwest::Method::GET, &page_url),
        send(http, cookie, reqwest::Method::GET, &ui_url),
    );
    let page = page?;
    let ui = ui.unwrap_or(Value::Null);
    Ok(mod_me_from(&page, if ui.get("_bIsLoggedIn").and_then(Value::as_bool) == Some(true) { &ui } else { &Value::Null }))
}

fn mod_me_from(page: &Value, ui: &Value) -> ModMe {
    let flag = |v: &Value, k: &str| v.get(k).and_then(Value::as_bool);
    let points = ui.get("_aPointDetails").and_then(|p| p.get("_nPoints"))
        .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())));
    ModMe {
        liked: flag(page, "_bAccessorHasLiked"),
        subscribed: flag(page, "_bAccessorIsSubscribed"),
        thanked: flag(page, "_bAccessorHasThanked"),
        own: flag(page, "_bAccessorIsSubmitter"),
        points,
        free_thank: flag(ui, "_bHasFreeThank"),
    }
}

/// The most points one thanks can give.
pub const THANK_MAX: u32 = 1000;

/// Thank a mod's creator with `points` of the member's points (GameBanana's page sends 10 unless the member picks
/// more; the free thanks of the day sends 10 too and GameBanana pays them). Thanking again gives more. It can't be
/// taken back.
pub async fn thank(http: &reqwest::Client, cookie: &str, mod_id: u64, points: u32) -> Result<()> {
    if points > THANK_MAX { return Err(Error::Invalid(format!("A thanks gives at most {THANK_MAX} points"))); }
    let body = serde_json::json!({ "_nPointsToDonate": points });
    send_with(http, cookie, reqwest::Method::POST, &format!("{API13}/Mod/{mod_id}/Thank/Add"), Some(&body)).await.map(|_| ())
}

/// The member's subscriptions of one kind (`Member` for creators, `Content` for mods and other submissions), 15 a
/// page, up to 20 pages. Read only. Each item is the record's `_aSubscription`.
async fn subscriptions(http: &reqwest::Client, cookie: &str, member: u64, kind: &str) -> Result<Vec<Value>> {
    let mut out: Vec<Value> = Vec::new();
    for page in 1..=20 {
        let url = format!("{API11}/Member/{member}/Subscriptions?_nPage={page}&_sModelName={kind}");
        let body = send(http, cookie, reqwest::Method::GET, &url).await?;
        let recs = body.get("_aRecords").and_then(Value::as_array).cloned().unwrap_or_default();
        out.extend(recs.iter().filter_map(|r| r.get("_aSubscription").cloned()));
        let done = body.get("_aMetadata").and_then(|m| m.get("_bIsComplete")).and_then(Value::as_bool).unwrap_or(recs.len() < 15);
        if done || recs.is_empty() { break; }
    }
    Ok(out)
}

/// The creators the member follows (read only, for "Import who I follow").
pub async fn following(http: &reqwest::Client, cookie: &str, member: u64) -> Result<Vec<GbUser>> {
    let mut out: Vec<GbUser> = Vec::new();
    for s in subscriptions(http, cookie, member, "Member").await? {
        let Some(id) = s.get("_idRow").and_then(id_of) else { continue };
        if !out.iter().any(|u| u.id == id) { out.push(user_from(id, &s)); }
    }
    Ok(out)
}

/// A mod the member subscribes to on GameBanana.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubscribedMod {
    pub id: u64,
    pub name: String,
    /// GameBanana's game id.
    pub game: Option<u64>,
    /// The mod's last update (unix s).
    pub updated: u64,
}

fn subscribed_mod_from(s: &Value) -> Option<SubscribedMod> {
    if s.get("_sModelName").and_then(Value::as_str) != Some("Mod") { return None; }
    let id = s.get("_idRow").and_then(id_of)?;
    let name = s.get("_sName").and_then(Value::as_str).filter(|v| !v.is_empty())?.to_string();
    let ts = |k: &str| s.get(k).and_then(Value::as_u64);
    Some(SubscribedMod {
        id, name,
        game: s.get("_aGame").and_then(|g| g.get("_idRow")).and_then(id_of),
        updated: ts("_tsDateUpdated").or_else(|| ts("_tsDateModified")).or_else(|| ts("_tsDateAdded")).unwrap_or(0),
    })
}

/// The mods the member subscribes to (read only, brought into gachamod's own list at sign-in).
pub async fn subscribed_mods(http: &reqwest::Client, cookie: &str, member: u64) -> Result<Vec<SubscribedMod>> {
    let mut out: Vec<SubscribedMod> = Vec::new();
    for s in subscriptions(http, cookie, member, "Content").await? {
        if let Some(m) = subscribed_mod_from(&s) { if !out.iter().any(|x| x.id == m.id) { out.push(m); } }
    }
    Ok(out)
}

// ── Remote Install ──
//
// GameBanana's "Remote Install" button queues a file for a member's paired mod manager. Pairing gives the manager a
// member id and a secret key, either from the site's "Enroll & Pair" link (`gachamod://rdl/<member>/<key>`) or from
// `RemoteInstall/Enroll/<alias>` with the session. The manager then reads the queue from
// `apiv11/RemoteInstall/<member>/<key>/<alias>`, which answers null or a list like
// `["gb/Mod/692002/https://gamebanana.com/mmdl/1845548"]`. The key only reads that queue, so it is kept apart from
// the session and stays after sign-out.

/// gachamod's name on GameBanana's side (its `_sModManagerAlias`), set by GameBanana staff at registration.
pub const REMOTE_ALIAS: &str = "Gachamod";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemotePairing { pub member: u64, pub key: String }

fn pairing_file(data_dir: &Path) -> PathBuf { data_dir.join("gb-remote.bin") }

/// The member id and key from a pairing link: `gachamod://rdl/<member>/<key>` (also `gachamod:rdl/...`, percent-encoded
/// or with a trailing slash). None for any other link.
pub fn pairing_from_link(url: &str) -> Option<RemotePairing> {
    let s = url.trim();
    let s = s.get(..9).filter(|p| p.eq_ignore_ascii_case("gachamod:")).map(|_| &s[9..])?;
    let s = s.trim_start_matches('/').replace("%2F", "/").replace("%2f", "/");
    let mut parts = s.split(['/', '?', '#']).filter(|p| !p.is_empty());
    if !parts.next()?.eq_ignore_ascii_case("rdl") { return None; }
    let member = parts.next()?.parse::<u64>().ok().filter(|m| *m > 0)?;
    let key = parts.next()?.to_string();
    if key.is_empty() || key.len() > 200 || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { return None; }
    Some(RemotePairing { member, key })
}

pub fn save_pairing(data_dir: &Path, p: &RemotePairing) -> Result<()> {
    let sealed = dpapi::protect(serde_json::to_string(p)?.as_bytes())?;
    crate::dpapi::write_private(&pairing_file(data_dir), &sealed)
}

pub fn load_pairing(data_dir: &Path) -> Option<RemotePairing> {
    let sealed = std::fs::read(pairing_file(data_dir)).ok()?;
    serde_json::from_slice(&dpapi::unprotect(&sealed).ok()?).ok()
}

pub fn forget_pairing(data_dir: &Path) { let _ = std::fs::remove_file(pairing_file(data_dir)); }

/// Pair with the signed-in member: GameBanana makes (or remakes) the key and hands back the pairing link.
pub async fn enroll(http: &reqwest::Client, cookie: &str) -> Result<RemotePairing> {
    let body = send(http, cookie, reqwest::Method::POST, &format!("{API13}/RemoteInstall/Enroll/{REMOTE_ALIAS}")).await?;
    let link = body.get("_sPairingCommand").and_then(Value::as_str).unwrap_or_default();
    pairing_from_link(link).ok_or_else(|| Error::Invalid("GameBanana didn't send a pairing link. Pair from a mod's download page instead".into()))
}

/// The links waiting in the member's Remote Install queue (each a `gb/<Model>/<id>/<archive URL>` the UI opens like a
/// 1-click link). GameBanana empties the queue as it's read.
pub async fn remote_queue(http: &reqwest::Client, p: &RemotePairing) -> Result<Vec<String>> {
    let url = format!("{API11}/RemoteInstall/{}/{}/{REMOTE_ALIAS}", p.member, p.key);
    let r = http.get(&url).header("Accept", "application/json").timeout(std::time::Duration::from_secs(20)).send().await
        .map_err(|e| Error::unreachable("GameBanana", e.without_url()))?;
    let status = r.status().as_u16();
    let body: Value = serde_json::from_str(&r.text().await.unwrap_or_default()).unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        return Err(Error::Http { status, message: "GameBanana didn't send the Remote Install list".into() });
    }
    Ok(queue_links(&body))
}

fn queue_links(body: &Value) -> Vec<String> {
    body.as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default()
}

// ── DPAPI: data only this Windows user can read back ──

#[cfg(windows)]
mod dpapi {
    use crate::error::{Error, Result};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN};

    fn run(data: &[u8], seal: bool) -> Result<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: the input blob points at `data`, which outlives the call; the output is allocated by the system
        // and freed below with LocalFree after copying it out
        let ok = unsafe {
            if seal {
                CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            } else {
                CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            }
        };
        if ok == 0 || out.pbData.is_null() {
            let text = if seal { "Windows couldn't encrypt the GameBanana session, so you'll need to sign in again" }
                else { "Windows couldn't decrypt the GameBanana session, so you'll need to sign in again" };
            return Err(Error::Invalid(text.into()));
        }
        // SAFETY: on success the system set pbData to cbData readable bytes
        let bytes = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
        unsafe { LocalFree(out.pbData as _) };
        Ok(bytes)
    }
    pub fn protect(data: &[u8]) -> Result<Vec<u8>> { run(data, true) }
    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>> { run(data, false) }
}

// Linux: the bytes as they are, in a file only this user can read (crate::dpapi::write_private)
#[cfg(not(windows))]
mod dpapi {
    use crate::error::Result;
    pub fn protect(data: &[u8]) -> Result<Vec<u8>> { Ok(data.to_vec()) }
    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>> { Ok(data.to_vec()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_members_stay_signed_in() {
        let (t, db) = (tempfile::tempdir().unwrap(), crate::db::Db::memory().unwrap());
        let who = |id: u64, name: &str| Kept { user: GbUser { id, name: name.into(), avatar: None }, browser: "Firefox/1".into(), ..Default::default() };
        keep(&db, t.path(), who(1, "Ann"), "sess=ann").unwrap();
        keep(&db, t.path(), who(2, "Ben"), "sess=ben").unwrap();
        // the same one again: a newer session in the same place
        keep(&db, t.path(), who(1, "Anna"), "sess=ann2").unwrap();
        assert_eq!(kept(&db).iter().map(|k| k.user.name.as_str()).collect::<Vec<_>>(), ["Anna", "Ben"]);
        assert_eq!((kept_cookie(t.path(), 1).as_deref(), kept_cookie(t.path(), 2).as_deref()), (Some("sess=ann2"), Some("sess=ben")));
        // no session lies there readable, nor in the settings
        let raw = std::fs::read(t.path().join("gb-accounts/2.bin")).unwrap();
        assert!(!cfg!(windows) || !String::from_utf8_lossy(&raw).contains("ben"));
        assert!(!db.setting(KEPT_KEY).unwrap().unwrap().contains("sess="));
        // one that GameBanana turned away stays in the list without a session, until they sign in again
        end_kept(&db, t.path(), 2);
        assert!(kept(&db)[1].ended && kept_cookie(t.path(), 2).is_none());
        keep(&db, t.path(), who(2, "Ben"), "sess=ben2").unwrap();
        assert!(!kept(&db)[1].ended);
        drop_kept(&db, t.path(), 1);
        drop_kept(&db, t.path(), 2);
        assert!(kept(&db).is_empty() && db.setting(KEPT_KEY).unwrap().is_none());
        assert_eq!(std::fs::read_dir(t.path().join("gb-accounts")).unwrap().count(), 0);
    }

    #[test]
    fn pairing_links_give_the_member_and_key() {
        let want = Some(RemotePairing { member: 1234567, key: "a1B2c3_d-4".into() });
        assert_eq!(pairing_from_link("gachamod://rdl/1234567/a1B2c3_d-4"), want);
        assert_eq!(pairing_from_link("GACHAMOD://RDL/1234567/a1B2c3_d-4/"), want);
        assert_eq!(pairing_from_link("gachamod:rdl/1234567/a1B2c3_d-4"), want);
        assert_eq!(pairing_from_link("gachamod:rdl%2F1234567%2Fa1B2c3_d-4"), want);
        assert_eq!(pairing_from_link("gachamod://rdl/1234567/a1B2c3_d-4?x=1"), want);
        assert_eq!(pairing_from_link("gachamod://rdl/0/abc"), None);
        assert_eq!(pairing_from_link("gachamod://rdl/12/"), None);
        assert_eq!(pairing_from_link("gachamod://rdl/12/a%20b"), None);
        assert_eq!(pairing_from_link("deltamod://rdl/12/abc"), None);
        assert_eq!(pairing_from_link("gachamod:https://gamebanana.com/mmdl/1,Mod,2"), None);
    }

    #[test]
    fn the_queue_reads_null_or_a_list_of_links() {
        assert!(queue_links(&Value::Null).is_empty());
        let v = serde_json::json!(["gb/Mod/692002/https://gamebanana.com/mmdl/1845548", "", 5, " gb/Tool/1/https://gamebanana.com/mmdl/2 "]);
        assert_eq!(queue_links(&v), vec!["gb/Mod/692002/https://gamebanana.com/mmdl/1845548", "gb/Tool/1/https://gamebanana.com/mmdl/2"]);
    }

    #[test]
    fn the_header_keeps_every_cookie_and_drops_broken_ones() {
        let h = cookie_header([("sess", "abc"), ("cf_clearance", "x.y-z"), ("bad;name", "1"), ("", "2"), ("ok", "a\r\nb")]);
        assert_eq!(h, "sess=abc; cf_clearance=x.y-z");
    }

    #[test]
    fn mod_me_reads_the_accessor_flags_and_points() {
        let page = serde_json::json!({ "_bAccessorHasLiked": true, "_bAccessorIsSubscribed": false, "_nLikeCount": 6 });
        let ui = serde_json::json!({ "_bIsLoggedIn": true, "_bHasFreeThank": true, "_aPointDetails": { "_nPoints": "1520" } });
        assert_eq!(mod_me_from(&page, &ui), ModMe { liked: Some(true), subscribed: Some(false), thanked: None, own: None, points: Some(1520), free_thank: Some(true) });
        assert_eq!(mod_me_from(&Value::Null, &Value::Null), ModMe::default());
    }

    #[test]
    fn subscribed_mods_keep_mods_only() {
        // as Member/{id}/Subscriptions?_sModelName=Content sends them (Nov 2026)
        let m = serde_json::json!({ "_idRow": 332884, "_sModelName": "Mod", "_sName": "Kapi", "_tsDateModified": 1777988269,
            "_tsDateUpdated": 1793551213, "_aGame": { "_idRow": 8694, "_sName": "Friday Night Funkin'" } });
        assert_eq!(subscribed_mod_from(&m), Some(SubscribedMod { id: 332884, name: "Kapi".into(), game: Some(8694), updated: 1793551213 }));
        let wip = serde_json::json!({ "_idRow": 5, "_sModelName": "Wip", "_sName": "x" });
        assert_eq!(subscribed_mod_from(&wip), None);
        let no_update = serde_json::json!({ "_idRow": "7", "_sModelName": "Mod", "_sName": "y", "_tsDateAdded": 10 });
        assert_eq!(subscribed_mod_from(&no_update).map(|m| (m.id, m.game, m.updated)), Some((7, None, 10)));
    }

    #[test]
    fn content_settings_map_to_hide_blur_or_show() {
        let pref = |v: Value| adult_pref(&v).map(|p| (p.mode, p.untouched));
        // GameBanana's guest defaults, as UiConfig sends them (Nov 2026)
        let defaults = serde_json::json!({ "cp": "show", "st": "warn", "sc": "warn", "bg": "show", "au": "show", "tu": "show",
            "du": "show", "ps": "show", "sa": "warn", "lp": "warn", "pn": "hide", "nu": "hide", "iv": "hide", "ft": "hide", "rp": "hide" });
        assert_eq!(pref(defaults.clone()), Some(("blur".into(), true)));
        let mut all_shown = defaults.clone();
        for (c, _) in ADULT_RATINGS { all_shown[c] = "show".into(); }
        // violence stays hidden and that doesn't matter here
        assert_eq!(pref(all_shown), Some(("show".into(), false)));
        let mut all_hidden = defaults.clone();
        for (c, _) in ADULT_RATINGS { all_hidden[c] = "hide".into(); }
        assert_eq!(pref(all_hidden), Some(("hide".into(), false)));
        let mut mixed = defaults;
        mixed["sa"] = "show".into();
        assert_eq!(pref(mixed), Some(("blur".into(), false)));
        assert_eq!(pref(serde_json::json!({ "bg": "hide" })), None);
        assert_eq!(pref(Value::Null), None);
        let each = adult_pref(&serde_json::json!({ "sa": "show", "nu": "hide", "bg": "warn", "x y": "show", "pn": 3 })).unwrap();
        assert_eq!(each.ratings.into_iter().collect::<Vec<_>>(),
            vec![("bg".to_string(), "warn".to_string()), ("nu".into(), "hide".into()), ("sa".into(), "show".into())]);
    }

    #[cfg(windows)]
    #[test]
    fn the_session_file_round_trips_and_is_not_plain_text() {
        let dir = std::env::temp_dir().join(format!("gachamod-gb-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        save_cookie(&dir, "sess=secret123").unwrap();
        let raw = std::fs::read(session_file(&dir)).unwrap();
        assert!(!raw.windows(9).any(|w| w == b"secret123"));
        assert_eq!(load_cookie(&dir).as_deref(), Some("sess=secret123"));
        forget(&dir);
        assert_eq!(load_cookie(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
