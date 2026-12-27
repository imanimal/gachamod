//! GameBanana sign-in (docs/gb-account.md). A click on Sign in first looks for a GameBanana session a Firefox-like
//! browser on the PC already has (gacha_core::gb_browser) and keeps it when GameBanana accepts it. Otherwise, when
//! the default browser is Firefox-like, GameBanana's login page opens there and the app watches that browser's cookie
//! files until a session shows up. For any other browser (Chrome and Edge keep their cookies to themselves) it's
//! GameBanana's page in a separate window with its own browser data: each page that window loads asks GameBanana,
//! from inside the page, whether someone is signed in, and once someone is, the window's cookies are read, stored
//! encrypted and the window closes. The page gets no Tauri commands (the capability is bound to the main window
//! only). Owner: ACCOUNT area.
use crate::state::AppState;
use gacha_core::gb_account::{self as acc, AccountState, GbUser};
use gacha_core::gb_browser;
use gacha_core::{Error, Result};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "gb-login";
const USER_KEY: &str = "account.gbUser";
/// Sign-in is on unless Settings, GameBanana account turned it off ("0"). Clicking Sign in turns it back on.
const ON_KEY: &str = "account.gbSignIn";
/// The sign-in window's browser name, sent with the session's requests (gb_account::set_user_agent).
const UA_KEY: &str = "account.gbBrowser";
/// The browser the session came from ("Firefox"), when it wasn't the sign-in window.
const VIA_KEY: &str = "account.gbVia";

fn lock(db: &gacha_core::db::Shared) -> Result<gacha_core::db::Guard<'_>> {
    db.lock().map_err(|_| Error::Invalid("The app's database stopped responding. Restart gachamod".into()))
}
/// Who is signed in now.
fn in_use(st: &AppState) -> Option<u64> { state_of(st).user.map(|u| u.id) }

/// The default browser, when signing in can happen there: a Firefox-like one with a profile.
fn browser_name() -> Option<String> {
    gb_browser::default_browser().filter(|b| !gb_browser::profiles_of(*b).is_empty()).map(|b| b.name.to_string())
}

fn state_of(st: &AppState) -> AccountState {
    let db = st.db.lock().ok();
    let available = db.as_ref().and_then(|d| d.setting(ON_KEY).ok().flatten()).as_deref() != Some("0");
    let has_cookie = st.data_dir.join("gb-session.bin").is_file();
    let user = if has_cookie { db.as_ref().and_then(|d| d.setting_json::<GbUser>(USER_KEY).ok().flatten()) } else { None };
    let via = if user.is_some() { db.as_ref().and_then(|d| d.setting(VIA_KEY).ok().flatten()) } else { None };
    let accounts = db.as_ref().map(|d| acc::kept(d)).unwrap_or_default();
    AccountState { available, user, via, browser: browser_name(), accounts }
}

/// GameBanana doesn't take the session any more: forget it and tell the UI, so Settings shows Sign in. The member stays in the list.
fn drop_session(app: &AppHandle, st: &AppState) {
    if let (Some(u), Ok(d)) = (state_of(st).user, st.db.lock()) { acc::end_kept(&d, &st.data_dir, u.id); }
    acc::forget(&st.data_dir);
    if let Ok(d) = st.db.lock() { let _ = d.clear_setting(USER_KEY); let _ = d.clear_setting(VIA_KEY); }
    let _ = app.emit("gb-account", state_of(st));
}

/// Keep a session GameBanana accepted: the cookie header encrypted, the member, the browser's name and where it came
/// from (`via`: a browser, or None for the sign-in window). Tells the UI. Never logs the cookie.
fn save_session(app: &AppHandle, data_dir: &Path, db: &gacha_core::db::Shared, user: GbUser, header: &str, ua: &str, via: Option<&str>) -> std::result::Result<(), String> {
    acc::save_cookie(data_dir, header).map_err(|e| e.to_string())?;
    acc::set_user_agent(ua);
    let (available, accounts) = if let Ok(d) = db.lock() {
        let _ = d.set_setting_json(USER_KEY, &user);
        let who = acc::Kept { user: user.clone(), ended: false, via: via.map(String::from), browser: ua.to_string() };
        if let Err(e) = acc::keep(&d, data_dir, who, header) { gacha_core::logs::warn(format!("GameBanana sign-in: couldn't keep the account for switching: {e}")); }
        let _ = if ua.is_empty() { d.clear_setting(UA_KEY) } else { d.set_setting(UA_KEY, ua) };
        let _ = match via { Some(v) => d.set_setting(VIA_KEY, v), None => d.clear_setting(VIA_KEY) };
        (d.setting(ON_KEY).ok().flatten().as_deref() != Some("0"), acc::kept(&d))
    } else { (true, vec![]) };
    let from = via.map(|v| format!(" with {v}'s session")).unwrap_or_default();
    gacha_core::logs::info(format!("Signed in to GameBanana{from}"));
    let _ = app.emit("gb-account", AccountState { available, user: Some(user), via: via.map(String::from), browser: browser_name(), accounts });
    Ok(())
}

fn cookie(app: &AppHandle, st: &AppState) -> Result<String> {
    if let Some(ua) = st.db.lock().ok().and_then(|d| d.setting(UA_KEY).ok().flatten()) { acc::set_user_agent(&ua); }
    acc::load_cookie(&st.data_dir).ok_or_else(|| {
        // a session file this Windows user can't read (copied from another PC or user) is no session either
        if st.data_dir.join("gb-session.bin").is_file() { drop_session(app, st); }
        Error::Invalid(acc::SIGNED_OUT.into())
    })
}

/// After a request: a dead session is forgotten and the UI told, once.
fn check<T>(app: &AppHandle, st: &AppState, r: Result<T>) -> Result<T> {
    if let Err(e) = &r {
        if acc::is_signed_out(e) { drop_session(app, st); }
    }
    r
}

#[tauri::command]
pub async fn gb_account(st: State<'_, AppState>) -> Result<AccountState> {
    let s = state_of(&st);
    // someone who signed in before gachamod kept more than one
    if let Some(u) = s.user.clone().filter(|u| !s.accounts.iter().any(|k| k.user.id == u.id)) {
        if let (Some(header), Ok(d)) = (acc::load_cookie(&st.data_dir), st.db.lock()) {
            let browser = d.setting(UA_KEY).ok().flatten().unwrap_or_default();
            let _ = acc::keep(&d, &st.data_dir, acc::Kept { user: u, ended: false, via: s.via.clone(), browser }, &header);
        }
        return Ok(state_of(&st));
    }
    Ok(s)
}

/// Use another account that is signed in here. At once; whether GameBanana still takes its session is looked at after, and one it
/// doesn't take shows as ended.
#[tauri::command]
pub async fn gb_switch(app: AppHandle, st: State<'_, AppState>, id: u64) -> Result<AccountState> {
    let who = { let d = lock(&st.db)?; acc::kept(&d).into_iter().find(|k| k.user.id == id) }.ok_or_else(|| Error::Invalid(acc::SIGNED_OUT.into()))?;
    let Some(header) = acc::kept_cookie(&st.data_dir, id) else {
        if let Ok(d) = st.db.lock() { acc::end_kept(&d, &st.data_dir, id); }
        return Err(Error::Invalid(acc::SIGNED_OUT.into()));
    };
    stop_wait();
    save_session(&app, &st.data_dir, &st.db, who.user, &header, &who.browser, who.via.as_deref()).map_err(Error::Invalid)?;
    let (app2, http, h) = (app.clone(), st.http.clone(), header.clone());
    tauri::async_runtime::spawn(async move {
        let st = app2.state::<AppState>();
        match acc::whoami(&http, &h).await {
            // a new name or picture
            Ok(Some(u)) if u.id == id && in_use(&st) == Some(id) => { let _ = save_session(&app2, &st.data_dir, &st.db, u, &h, &who.browser, who.via.as_deref()); }
            Ok(None) if in_use(&st) == Some(id) => drop_session(&app2, &st),
            _ => {}
        }
    });
    Ok(state_of(&st))
}

/// Sign one account out here, whether or not it is the one in use.
#[tauri::command]
pub async fn gb_forget_account(app: AppHandle, st: State<'_, AppState>, id: u64) -> Result<AccountState> {
    if in_use(&st) == Some(id) { return gb_sign_out(app, st).await; }
    { let d = lock(&st.db)?; acc::drop_kept(&d, &st.data_dir, id); }
    let s = state_of(&st);
    let _ = app.emit("gb-account", s.clone());
    Ok(s)
}

/// Asked inside the sign-in page, so it goes with that window's own cookies and browser: is someone signed in, and
/// who. Synchronous, since a script's promise doesn't come back through eval on Windows.
const CHECK_JS: &str = r#"(function () {
  try {
    var x = new XMLHttpRequest();
    x.open("GET", "/apiv13/Member/UiConfig", false);
    x.setRequestHeader("Accept", "application/json");
    x.send();
    var j = JSON.parse(x.responseText);
    var m = j._aMember || {};
    return JSON.stringify({ signedIn: !!j._bIsLoggedIn, id: Number(j._idMemberRow || j._idRow || m._idRow || 0) || 0,
      name: j._sName || j._sUsername || m._sName || "", avatar: j._sAvatarUrl || m._sAvatarUrl || "", ua: navigator.userAgent });
  } catch (e) { return JSON.stringify({ error: String(e) }); }
})()"#;

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct PageCheck { signed_in: bool, id: u64, name: String, avatar: String, ua: String, error: Option<String> }

/// What the page said. eval hands back the script's value as JSON: here a JSON string that holds JSON.
fn page_check(raw: &str) -> PageCheck {
    let inner: String = serde_json::from_str(raw).unwrap_or_else(|_| raw.to_string());
    serde_json::from_str(&inner).unwrap_or_default()
}

/// Run the check in the window and wait for its answer. None when the page didn't answer in time.
fn ask_page(w: &tauri::WebviewWindow) -> Option<PageCheck> {
    let (tx, rx) = std::sync::mpsc::channel();
    if w.eval_with_callback(CHECK_JS, move |raw| { let _ = tx.send(page_check(&raw)); }).is_err() { return None; }
    rx.recv_timeout(Duration::from_secs(25)).ok()
}

/// The window's gamebanana.com cookies as one Cookie header. Tauri reads them on the main thread, so this waits from
/// another thread and gives up after a while instead of hanging the sign-in.
fn read_cookies(w: &tauri::WebviewWindow) -> std::result::Result<String, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let w = w.clone();
    std::thread::spawn(move || {
        let r = w.cookies().map(|jar| {
            let ours: Vec<(String, String)> = jar.iter()
                .filter(|c| c.domain().map(|d| d.trim_start_matches('.').ends_with("gamebanana.com")).unwrap_or(true))
                .map(|c| (c.name().to_string(), c.value().to_string()))
                .collect();
            acc::cookie_header(ours.iter().map(|(n, v)| (n.as_str(), v.as_str())))
        });
        let _ = tx.send(r);
    });
    match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(h)) if !h.is_empty() => Ok(h),
        // these follow "Couldn't finish signing in to GameBanana." in a toast (lib/account.ts)
        Ok(Ok(_)) => Err("The sign-in window had no GameBanana session to keep".into()),
        Ok(Err(e)) => {
            gacha_core::logs::warn(format!("GameBanana sign-in: couldn't read the window's cookies: {e}"));
            Err("gachamod couldn't read the sign-in window's session".into())
        }
        Err(_) => Err("Reading the sign-in window's session took too long".into()),
    }
}

/// Everything the sign-in window needs to finish.
#[derive(Clone)]
struct Login { data_dir: PathBuf, db: gacha_core::db::Shared, http: reqwest::Client, done: Arc<AtomicBool>, app: AppHandle }

impl Login {
    /// Ask the page who is signed in, and if someone is, keep the session. Ok(true) once signed in (the cookie is
    /// stored, the UI told and the window closed), Ok(false) when nobody is signed in there yet. Never logs the cookie.
    fn finish(&self, w: &tauri::WebviewWindow) -> std::result::Result<bool, String> {
        if self.done.load(Ordering::SeqCst) { return Ok(true); }
        let Some(check) = ask_page(w) else { return Err("The GameBanana page didn't answer".into()) };
        if !check.signed_in {
            // a page that isn't GameBanana's own yet (a Cloudflare check) can't answer; the next page will
            if let Some(e) = check.error { gacha_core::logs::info(format!("GameBanana sign-in: the page couldn't check yet ({e})")); }
            return Ok(false);
        }
        if self.done.swap(true, Ordering::SeqCst) { return Ok(true); }
        let r = self.keep(w, check);
        if r.is_err() { self.done.store(false, Ordering::SeqCst); }
        r
    }

    fn keep(&self, w: &tauri::WebviewWindow, check: PageCheck) -> std::result::Result<bool, String> {
        let header = read_cookies(w)?;
        acc::set_user_agent(&check.ua);
        let asked = tauri::async_runtime::block_on(acc::whoami(&self.http, &header));
        let user = if check.id > 0 {
            // the page knows who; GameBanana's API adds the name and picture when it can
            let mut u = asked.ok().flatten().filter(|u| u.id == check.id)
                .unwrap_or(GbUser { id: check.id, name: format!("Member {}", check.id), avatar: None });
            if u.name.starts_with("Member ") && !check.name.is_empty() { u.name = check.name.clone(); }
            if u.avatar.is_none() && !check.avatar.is_empty() { u.avatar = Some(check.avatar.clone()); }
            u
        } else {
            match asked {
                Ok(Some(u)) => u,
                Ok(None) => return Err("GameBanana says you're signed in, but not as whom".into()),
                Err(e) => return Err(e.to_string()),
            }
        };
        save_session(&self.app, &self.data_dir, &self.db, user, &header, &check.ua, None)?;
        let _ = w.destroy();
        Ok(true)
    }
}

// ── signing in through the browser ──

/// A session a Firefox-like browser on the PC already has that GameBanana accepts: the first, in profile order.
async fn browser_session(http: &reqwest::Client, scratch: PathBuf, profiles: Vec<gb_browser::Profile>) -> Option<(gb_browser::Candidate, GbUser)> {
    let found = tauri::async_runtime::spawn_blocking(move || gb_browser::candidates(&profiles, &scratch)).await.ok()?;
    for c in found {
        acc::set_user_agent(c.user_agent.as_deref().unwrap_or_default());
        match acc::whoami(http, &c.header).await {
            Ok(Some(u)) => return Some((c, u)),
            Ok(None) => {}
            Err(e) => gacha_core::logs::warn(format!("GameBanana sign-in: couldn't check {}'s session: {e}", c.browser)),
        }
    }
    None
}

enum Wake { Changed(PathBuf), Stop }

/// The running wait for a sign-in in the browser: its number, and the way to stop it.
static WAIT: Mutex<Option<(u64, mpsc::Sender<Wake>)>> = Mutex::new(None);
static WAITS: AtomicU64 = AtomicU64::new(0);
/// How long the app watches the browser for a sign-in.
const BROWSER_WAIT: Duration = Duration::from_secs(600);

fn waiting() -> bool { WAIT.lock().map(|w| w.is_some()).unwrap_or(false) }

fn stop_wait() {
    let running = WAIT.lock().ok().and_then(|mut w| w.take());
    if let Some((_, tx)) = running { let _ = tx.send(Wake::Stop); }
}

/// End wait `id` if it's still the running one. False when it was stopped or replaced.
fn end_wait(id: u64) -> bool {
    let Ok(mut w) = WAIT.lock() else { return false };
    if w.as_ref().is_some_and(|(i, _)| *i == id) { *w = None; true } else { false }
}

/// Watch the browser's cookie files until GameBanana accepts a session from them, then keep it. Each new cookie set
/// is checked once. Ten minutes without a sign-in ends the wait with "gb-login-closed". False when the browser's
/// folders can't be watched.
fn wait_in_browser(app: AppHandle, st: &AppState, browser: &'static str, profiles: Vec<gb_browser::Profile>) -> bool {
    let (tx, rx) = mpsc::channel::<Wake>();
    let fs_tx = tx.clone();
    let Some(watcher) = gb_browser::watch(&profiles, move |p| { let _ = fs_tx.send(Wake::Changed(p)); }) else { return false };
    stop_wait();
    let id = WAITS.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut w) = WAIT.lock() { *w = Some((id, tx)); }
    let (data_dir, db, http) = (st.data_dir.clone(), st.db.clone(), st.http.clone());
    std::thread::spawn(move || {
        let _watcher = watcher;
        let scratch = data_dir.join("gb-read");
        let end = Instant::now() + BROWSER_WAIT;
        let mut tried: HashSet<String> = HashSet::new();
        loop {
            let first = match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(Wake::Changed(p)) => p,
                Ok(Wake::Stop) => return,
                Err(_) => break,
            };
            // the browser writes a few files at once: gather them until it's quiet for a moment
            let mut changed = vec![first];
            let gather_until = Instant::now() + Duration::from_secs(3);
            while Instant::now() < gather_until {
                match rx.recv_timeout(Duration::from_millis(600)) {
                    Ok(Wake::Changed(p)) => changed.push(p),
                    Ok(Wake::Stop) => return,
                    Err(_) => break,
                }
            }
            let touched: Vec<gb_browser::Profile> = profiles.iter().filter(|p| changed.iter().any(|c| c.starts_with(&p.dir))).cloned().collect();
            for c in gb_browser::candidates(&touched, &scratch) {
                if !tried.insert(c.header.clone()) { continue; }
                let ua = c.user_agent.clone().unwrap_or_default();
                acc::set_user_agent(&ua);
                let user = match tauri::async_runtime::block_on(acc::whoami(&http, &c.header)) {
                    Ok(Some(u)) => u,
                    Ok(None) => continue,
                    Err(e) => {
                        // offline or turned away: the next change asks again
                        gacha_core::logs::warn(format!("GameBanana sign-in: couldn't check {browser}'s session: {e}"));
                        tried.remove(&c.header);
                        continue;
                    }
                };
                if !end_wait(id) { return; }
                if let Err(e) = save_session(&app, &data_dir, &db, user, &c.header, &ua, Some(c.browser)) {
                    gacha_core::logs::warn(format!("GameBanana sign-in: {e}"));
                    let _ = app.emit("gb-login-closed", Some(e));
                }
                come_back(&app);
                return;
            }
        }
        if end_wait(id) {
            gacha_core::logs::info(format!("GameBanana sign-in: no sign-in came from {browser} in ten minutes"));
            let _ = app.emit("gb-login-closed", None::<String>);
        }
    });
    true
}

/// After a sign-in in the browser, gachamod comes back in front of it. Windows can refuse focus to an app in the
/// background: then the window still goes on top of the browser (without focus), and its taskbar button flashes
/// until it's picked.
fn come_back(app: &AppHandle) {
    crate::background::show(app);
    let Some(w) = app.get_webview_window("main") else { return };
    // focus lands a moment after the call
    for _ in 0..5 {
        std::thread::sleep(Duration::from_millis(120));
        if w.is_focused().unwrap_or(false) { return; }
    }
    let _ = w.set_always_on_top(true);
    let _ = w.set_always_on_top(false);
    let _ = w.request_user_attention(Some(tauri::UserAttentionType::Critical));
    gacha_core::logs::info("GameBanana sign-in: Windows kept the browser in front, so the taskbar button flashes");
}

/// Bring the sign-in window forward when it is open. False when it isn't.
fn focus_open(app: &AppHandle) -> bool {
    let Some(w) = app.get_webview_window(LABEL) else { return false };
    let _ = w.unminimize();
    let _ = w.set_focus();
    true
}

/// How a click on Sign in went.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInRoute {
    /// "done" (a browser's session signed in at once), "browser" (GameBanana's page opened in the default browser, and
    /// the app waits for its cookies) or "window" (the sign-in window).
    route: &'static str,
    browser: Option<&'static str>,
}

/// Sign in to GameBanana: with a session a Firefox-like browser already has, else on GameBanana's page in the default
/// browser when it's Firefox-like, else in the sign-in window. `here` goes straight to the window ("Sign in here
/// instead"), and `another` too, with nobody signed in there yet, for one more account beside the one in use. The result arrives as the "gb-account" event, or "gb-login-closed" when the
/// window closes or the browser wait ends without one.
#[tauri::command]
pub async fn gb_sign_in(app: AppHandle, st: State<'_, AppState>, here: Option<bool>, another: Option<bool>) -> Result<SignInRoute> {
    let window = SignInRoute { route: "window", browser: None };
    if here == Some(true) || another == Some(true) {
        stop_wait();
        open_window(&app, &st, another == Some(true))?;
        return Ok(window);
    }
    if focus_open(&app) { return Ok(window); }
    let profiles = gb_browser::profiles();
    if !profiles.is_empty() {
        if let Some((c, user)) = browser_session(&st.http, st.data_dir.join("gb-read"), profiles).await {
            stop_wait();
            save_session(&app, &st.data_dir, &st.db, user, &c.header, c.user_agent.as_deref().unwrap_or_default(), Some(c.browser)).map_err(Error::Invalid)?;
            return Ok(SignInRoute { route: "done", browser: Some(c.browser) });
        }
    }
    if let Some(b) = gb_browser::default_browser() {
        let profiles = gb_browser::profiles_of(b);
        let has = !profiles.is_empty();
        if has && (waiting() || wait_in_browser(app.clone(), &st, b.name, profiles)) {
            match super::common::open_with_shell(acc::LOGIN_URL) {
                Ok(()) => return Ok(SignInRoute { route: "browser", browser: Some(b.name) }),
                Err(e) => { stop_wait(); gacha_core::logs::warn(format!("GameBanana sign-in: couldn't open {}: {e}", b.name)); }
            }
        } else if has {
            gacha_core::logs::warn(format!("GameBanana sign-in: couldn't watch {} for the sign-in", b.name));
        }
    }
    open_window(&app, &st, false)?;
    Ok(window)
}

/// Open GameBanana's login page in the sign-in window. Every GameBanana page the window finishes loading asks, inside
/// the page, whether someone is signed in, and closing the window asks once more, so a sign-in that landed on any
/// page counts.
fn open_window(app: &AppHandle, st: &AppState, another: bool) -> Result<()> {
    if focus_open(app) { return Ok(()); }
    let app = app.clone();
    let url = acc::LOGIN_URL.parse().map_err(|_| Error::Invalid("Bad sign-in address".into()))?;
    let login = Login { data_dir: st.data_dir.clone(), db: st.db.clone(), http: st.http.clone(), done: Arc::new(AtomicBool::new(false)), app: app.clone() };
    let mut builder = crate::browser_flags(WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::External(url)), crate::Flags::of(&app))
        .title("Sign in to GameBanana").background_color(crate::UNDER_THE_PAGE)
        .inner_size(520.0, 760.0)
        .data_directory(if another { acc::fresh_login_dir(&login.data_dir) } else { acc::login_data_dir(&login.data_dir) });
    // a small window that belongs to gachamod's: it stays in front of it and over its middle
    if let Some(main) = app.get_webview_window("main") {
        builder = builder.parent(&main).map_err(|e| Error::Invalid(format!("Couldn't open the sign-in window: {e}")))?;
        if let (Ok(pos), Ok(size), Ok(scale)) = (main.outer_position(), main.outer_size(), main.scale_factor()) {
            let (w, h) = (520.0 * scale, 760.0 * scale);
            let x = pos.x as f64 + (size.width as f64 - w) / 2.0;
            let y = pos.y as f64 + ((size.height as f64 - h) / 2.0).max(0.0);
            builder = builder.position(x / scale, y / scale);
        }
    } else {
        builder = builder.center();
    }
    let on_load = login.clone();
    let built = builder
        .on_page_load(move |w, p| {
            if p.event() == PageLoadEvent::Started { crate::keymenu::off(&w); }
            let host = p.url().host_str().unwrap_or_default().to_ascii_lowercase();
            if p.event() != PageLoadEvent::Finished || !(host == "gamebanana.com" || host.ends_with(".gamebanana.com")) { return; }
            // the login page is checked too: a member already signed in there is done at once
            if on_load.done.load(Ordering::SeqCst) { return; }
            let (w, login) = (w.clone(), on_load.clone());
            // off this callback's thread: the page's answer and the cookies both come back through the main thread
            std::thread::spawn(move || {
                if let Err(e) = login.finish(&w) { gacha_core::logs::warn(format!("GameBanana sign-in: {e}")); }
            });
        })
        .build();
    let window = match built {
        Ok(w) => w,
        // a second click while the first one's window was opening: that window is the one
        Err(_) if focus_open(&app) => return Ok(()),
        Err(e) => return Err(Error::Invalid(format!("Couldn't open the sign-in window: {e}"))),
    };
    // closing the window checks once more (the user may have signed in and closed it from GameBanana's home page),
    // then always closes
    let closing = Arc::new(AtomicBool::new(false));
    let w2 = window.clone();
    window.on_window_event(move |e| match e {
        tauri::WindowEvent::CloseRequested { api, .. } if !login.done.load(Ordering::SeqCst) && !closing.swap(true, Ordering::SeqCst) => {
            api.prevent_close();
            let (w, login) = (w2.clone(), login.clone());
            std::thread::spawn(move || {
                let r = login.finish(&w);
                if !matches!(r, Ok(true)) {
                    let why = match r {
                        Err(e) => { gacha_core::logs::warn(format!("GameBanana sign-in: {e}")); Some(e) }
                        _ => None,
                    };
                    let _ = login.app.emit("gb-login-closed", why);
                    let _ = w.destroy();
                }
            });
        }
        _ => {}
    });
    Ok(())
}

#[tauri::command]
pub async fn gb_sign_out(app: AppHandle, st: State<'_, AppState>) -> Result<AccountState> {
    if let Some(w) = app.get_webview_window(LABEL) { let _ = w.destroy(); }
    stop_wait();
    if let (Some(u), Ok(d)) = (state_of(&st).user, st.db.lock()) { acc::drop_kept(&d, &st.data_dir, u.id); }
    acc::forget(&st.data_dir);
    if let Ok(d) = st.db.lock() { let _ = d.clear_setting(USER_KEY); let _ = d.clear_setting(UA_KEY); let _ = d.clear_setting(VIA_KEY); }
    acc::set_user_agent("");
    let s = state_of(&st);
    let _ = app.emit("gb-account", s.clone());
    Ok(s)
}

/// Follow a creator on GameBanana, or stop. One request per click.
#[tauri::command]
pub async fn gb_follow(app: AppHandle, st: State<'_, AppState>, member: u64, on: bool) -> Result<()> {
    let c = cookie(&app, &st)?;
    let r = acc::follow(&st.http, &c, member, on).await;
    check(&app, &st, r)
}

#[tauri::command]
pub async fn gb_like(app: AppHandle, st: State<'_, AppState>, mod_id: u64, on: bool) -> Result<()> {
    let c = cookie(&app, &st)?;
    let r = acc::like(&st.http, &c, mod_id, on).await;
    check(&app, &st, r)
}

/// Subscribe to a mod on GameBanana, or stop. One request per click.
#[tauri::command]
pub async fn gb_subscribe(app: AppHandle, st: State<'_, AppState>, mod_id: u64, on: bool) -> Result<()> {
    let c = cookie(&app, &st)?;
    let r = acc::subscribe_mod(&st.http, &c, mod_id, on).await;
    check(&app, &st, r)
}

/// Give a mod's creator a thanks with `points` of the member's points. One request per click, never repeated.
#[tauri::command]
pub async fn gb_thank(app: AppHandle, st: State<'_, AppState>, mod_id: u64, points: u32) -> Result<()> {
    let c = cookie(&app, &st)?;
    let r = acc::thank(&st.http, &c, mod_id, points).await;
    check(&app, &st, r)
}

/// Whether the member liked, subscribed to or thanked a mod, and their points. Read only.
#[tauri::command]
pub async fn gb_mod_me(app: AppHandle, st: State<'_, AppState>, mod_id: u64) -> Result<acc::ModMe> {
    let c = cookie(&app, &st)?;
    let r = acc::mod_me(&st.http, &c, mod_id).await;
    check(&app, &st, r)
}

/// What the member's GameBanana content settings say about mods for adults. Read only.
#[tauri::command]
pub async fn gb_content_settings(app: AppHandle, st: State<'_, AppState>) -> Result<Option<acc::AdultPref>> {
    let c = cookie(&app, &st)?;
    let r = acc::content_settings(&st.http, &c).await;
    check(&app, &st, r)
}

/// The mods the signed-in member subscribes to on GameBanana. Read only.
#[tauri::command]
pub async fn gb_subscribed_mods(app: AppHandle, st: State<'_, AppState>) -> Result<Vec<acc::SubscribedMod>> {
    let c = cookie(&app, &st)?;
    let Some(me) = state_of(&st).user else { return Err(Error::Invalid(acc::SIGNED_OUT.into())) };
    let r = acc::subscribed_mods(&st.http, &c, me.id).await;
    check(&app, &st, r)
}

/// The creators the signed-in member follows on GameBanana.
#[tauri::command]
pub async fn gb_following(app: AppHandle, st: State<'_, AppState>) -> Result<Vec<GbUser>> {
    let c = cookie(&app, &st)?;
    let Some(me) = state_of(&st).user else { return Err(Error::Invalid(acc::SIGNED_OUT.into())) };
    let r = acc::following(&st.http, &c, me.id).await;
    check(&app, &st, r)
}

// ── Remote Install (gb_account's Remote Install section) ──

/// Whether gachamod is paired for GameBanana's Remote Install, and with which member id.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteState { pub paired: bool, pub member: Option<u64> }

fn remote_state(st: &AppState) -> RemoteState {
    let p = acc::load_pairing(&st.data_dir);
    RemoteState { paired: p.is_some(), member: p.map(|p| p.member) }
}

#[tauri::command]
pub async fn gb_remote_state(st: State<'_, AppState>) -> Result<RemoteState> { Ok(remote_state(&st)) }

/// Pair from GameBanana's "Enroll & Pair" link (`gachamod://rdl/<member>/<key>`).
#[tauri::command]
pub async fn gb_remote_pair(app: AppHandle, st: State<'_, AppState>, url: String) -> Result<RemoteState> {
    let p = acc::pairing_from_link(&url).ok_or_else(|| Error::Invalid("That isn't a GameBanana pairing link".into()))?;
    acc::save_pairing(&st.data_dir, &p)?;
    let s = remote_state(&st);
    let _ = app.emit("gb-remote", &s);
    Ok(s)
}

/// Pair with the signed-in member in one click: GameBanana makes the key, gachamod keeps it.
#[tauri::command]
pub async fn gb_remote_enroll(app: AppHandle, st: State<'_, AppState>) -> Result<RemoteState> {
    let c = cookie(&app, &st)?;
    let r = acc::enroll(&st.http, &c).await;
    let p = check(&app, &st, r)?;
    acc::save_pairing(&st.data_dir, &p)?;
    let s = remote_state(&st);
    let _ = app.emit("gb-remote", &s);
    Ok(s)
}

/// Stop reading the Remote Install queue and forget the key.
#[tauri::command]
pub async fn gb_remote_unpair(app: AppHandle, st: State<'_, AppState>) -> Result<RemoteState> {
    acc::forget_pairing(&st.data_dir);
    let s = remote_state(&st);
    let _ = app.emit("gb-remote", &s);
    Ok(s)
}

/// The links waiting in the Remote Install queue; empty when not paired.
#[tauri::command]
pub async fn gb_remote_queue(st: State<'_, AppState>) -> Result<Vec<String>> {
    let Some(p) = acc::load_pairing(&st.data_dir) else { return Ok(Vec::new()) };
    acc::remote_queue(&st.http, &p).await
}
