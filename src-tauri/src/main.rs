#![windows_subsystem = "windows"]

mod packed;

use installer_core::engine::{Engine, Event, Job, State as RunState};
use installer_core::settings::{self, Settings};
use installer_core::limit::{self, Wait};
use installer_core::{depots, engine, language, place, records, report, sys, tool, updates, Fail};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::DialogExt;

const TITLE: &str = "Kronos Installer";
const WIDTH: f64 = 980.0;
const HEIGHT: f64 = 847.0;

struct App {
    home: PathBuf,
    settings: Arc<Mutex<Settings>>,
    engine: Engine,
}

impl App {
    fn keep(&self, f: impl FnOnce(&mut Settings)) {
        let mut s = self.settings.lock().unwrap();
        f(&mut s);
        let _ = settings::save(&self.home, &s);
    }
    fn root(&self) -> Option<PathBuf> {
        let r = self.settings.lock().unwrap().root.clone();
        (!r.is_empty()).then(|| PathBuf::from(r))
    }
}

fn forget_place(s: &mut Settings) {
    s.root.clear();
    s.used = false;
    s.game_lang.clear();
}

fn describe(app: &App) -> Value {
    if !app.engine.state().running && app.settings.lock().unwrap().used && app.root().is_some_and(|r| place::deleted(&r)) {
        app.keep(forget_place);
    }
    let s = app.settings.lock().unwrap().clone();
    let root = app.root();
    let dir = root.as_deref().map(place::current).unwrap_or_default();
    let game = root.as_deref().map(place::shown).unwrap_or_default();
    let done = records::finished(&dir);
    let state = app.engine.state();
    let item = |id: &str| {
        let i = depots::find(id).unwrap();
        let ids: Vec<Value> = depots::with_japan(i).iter().map(|(d, m)| json!([d, m.to_string(), depots::region(*d)])).collect();
        json!({ "id": id, "installed": records::item_done(&dir, &done, i.depots), "depots": ids })
    };
    let modes: Vec<Value> = depots::MODE_BUTTONS.iter().map(|id| item(id)).collect();
    let langs: Vec<Value> = depots::LANGS.iter().map(|l| item(l.id)).collect();
    let any = modes.iter().any(|m| m["installed"] == true);
    let exe = game.join("cod25-cod.exe").is_file();
    json!({
        "root": s.root,
        "dir": game.display().to_string(),
        "moveTo": root.as_deref().filter(|r| place::old(r).is_some()).map(|r| place::game(&place::base(r)).display().to_string()),
        "user": s.user,
        "method": s.method,
        "lang": s.lang,
        "picks": s.picks,
        "noticeRead": s.notice_read,
        "wait": s.wait.as_ref().map(|w| json!({ "left": w.left(limit::now()), "resume": w.resume, "picks": w.picks })),
        "modes": modes,
        "langs": langs,
        "gameLang": match language::read(&game) {
            language::Forced::Missing => language::ENGLISH.to_string(),
            language::Forced::Known(id) => id.to_string(),
            language::Forced::Other(_) => "other".to_string(),
        },
        "ready": any && exe,
        "noExe": any && !exe,
        "tool": tool::VERSION,
        "repo": updates::repo_of(updates::GITHUB_REPO),
        "state": state,
        "lines": app.engine.lines(),
    })
}

#[tauri::command]
async fn info(h: AppHandle) -> Value {
    tauri::async_runtime::spawn_blocking(move || describe(&h.state::<App>())).await.unwrap_or_default()
}

#[tauri::command]
fn set_lang(app: State<'_, App>, lang: String) {
    app.keep(|s| s.lang = lang);
}

#[tauri::command]
fn notice_read(app: State<'_, App>) {
    app.keep(|s| s.notice_read = true);
}

#[tauri::command]
async fn pick_folder(h: AppHandle, title: String) -> Result<bool, Fail> {
    if h.state::<App>().engine.state().running {
        return Err(Fail::new("already_running"));
    }
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let mut d = h.dialog().file().set_title(title);
        if let Some(w) = h.get_webview_window("main") {
            d = d.set_parent(&w);
        }
        let app = h.state::<App>();
        if let Some(r) = app.root().filter(|r| r.is_dir()) {
            d = d.set_directory(r);
        }
        let Some(p) = d.blocking_pick_folder().and_then(|f| f.into_path().ok()) else { return Ok(false) };
        let root = place::root_of(&p);
        place::check(&root)?;
        app.keep(|s| {
            let new = root.display().to_string();
            if s.root != new {
                s.game_lang.clear();
            }
            s.root = new;
            s.used = false;
        });
        Ok(true)
    });
    picked.await.unwrap_or(Ok(false))
}

fn launch(app: &App, picks: Vec<String>, user: String, method: String, password: String) -> Result<(), Fail> {
    let Some(root) = app.root() else { return Err(Fail::new("place_other")) };
    let code = method == "code";
    if app.engine.state().running {
        return Err(Fail::new("already_running"));
    }
    if app.settings.lock().unwrap().wait.as_ref().is_some_and(|w| !w.over(limit::now())) {
        return Err(Fail::new("limited"));
    }
    let exe = tool::path(&app.home);
    tool::unpack(&exe, packed::DEPOT_DOWNLOADER)?;
    let mut s = app.settings.lock().unwrap();
    app.engine.start(Job { tool: exe, root, picks: picks.clone(), user: user.clone(), code, password, game_lang: s.game_lang.clone() })?;
    let install = app.engine.state().kind == "install";
    if let Some(l) = language::single_pick(&picks).filter(|_| install) {
        s.game_lang = l.to_string();
    }
    s.user = user.trim().to_string();
    s.method = if code { "code" } else { "phone" }.into();
    s.picks = picks;
    s.used = true;
    if let Some(w) = s.wait.as_mut() {
        w.resume = false;
    }
    let _ = settings::save(&app.home, &s);
    Ok(())
}

#[tauri::command]
async fn start(h: AppHandle, picks: Vec<String>, user: String, method: String, password: String) -> Result<(), Fail> {
    let run = tauri::async_runtime::spawn_blocking(move || launch(&h.state::<App>(), picks, user, method, password));
    run.await.unwrap_or(Err(Fail::new("step_failed")))
}

#[tauri::command]
fn stay_stopped(app: State<'_, App>) {
    app.keep(|s| {
        if let Some(w) = s.wait.as_mut() {
            w.resume = false;
        }
    });
}

fn due(app: &App) -> (bool, Option<Wait>) {
    if app.engine.state().running {
        return (false, None);
    }
    let mut s = app.settings.lock().unwrap();
    let now = limit::now();
    let Some(w) = s.wait.as_mut() else { return (false, None) };
    if w.clock_moved_back(now) {
        w.until = now + w.left(now);
    } else if !w.resume {
        return (false, None);
    } else if !w.over(now) {
        return (true, None);
    } else {
        w.resume = false;
    }
    let ready = w.over(now).then(|| w.clone());
    let _ = settings::save(&app.home, &s);
    (true, ready)
}

fn watch_wait(h: &AppHandle) {
    let mut awake = false;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let app = h.state::<App>();
        let (hold, ready) = due(&app);
        if hold != awake {
            awake = hold;
            sys::stay_awake(awake);
        }
        let Some(w) = ready else { continue };
        if let Err(f) = launch(&app, w.picks, w.user, w.method, String::new()) {
            app.keep(|s| s.wait = None);
            let _ = h.emit("not-resumed", f);
            flash(h);
        }
    }
}

fn flash(h: &AppHandle) {
    if let Some(w) = h.get_webview_window("main") {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Critical));
    }
}

fn call_back(h: &AppHandle, s: &RunState, told: &Mutex<&'static str>) {
    let now = if s.done { "done" } else { s.prompt };
    if std::mem::replace(&mut *told.lock().unwrap(), now) != now && !now.is_empty() {
        flash(h);
    }
}

#[tauri::command]
async fn set_game_lang(h: AppHandle, id: String) -> Result<(), Fail> {
    let run = tauri::async_runtime::spawn_blocking(move || {
        let app = h.state::<App>();
        if app.engine.state().running {
            return Err(Fail::new("already_running"));
        }
        let Some(root) = app.root().filter(|r| place::shown(r).is_dir()) else { return Err(Fail::new("place_other")) };
        if id != language::ENGLISH && !language::installed(&place::current(&root)).contains(&id.as_str()) {
            return Err(Fail::new("language_other"));
        }
        language::set(&place::shown(&root), &id)?;
        app.keep(|s| s.game_lang = id);
        Ok(())
    });
    run.await.unwrap_or(Err(Fail::new("step_failed")))
}

#[tauri::command]
async fn move_old(h: AppHandle) -> Result<(), Fail> {
    let run = tauri::async_runtime::spawn_blocking(move || {
        let app = h.state::<App>();
        if app.engine.state().running {
            return Err(Fail::new("already_running"));
        }
        let root = app.root().ok_or(Fail::new("place_other"))?;
        place::move_old(&root).map(|_| ())
    });
    run.await.unwrap_or(Err(Fail::new("step_failed")))
}

#[tauri::command]
async fn size(h: AppHandle, picks: Vec<String>) -> Option<(u64, bool)> {
    let run = tauri::async_runtime::spawn_blocking(move || {
        let dir = place::current(&h.state::<App>().root()?);
        engine::size_left(&dir, &picks)
    });
    run.await.ok().flatten()
}

#[tauri::command]
fn copy_text(app: State<'_, App>) -> String {
    let root = app.root().unwrap_or_default();
    let hide = report::hide_from(&app.settings.lock().unwrap().user, &[&place::base(&root), &place::current(&root), &root, &app.home]);
    report::build(env!("CARGO_PKG_VERSION"), &app.engine.state(), &app.engine.lines(), &hide)
}

#[tauri::command]
fn newer(tag: String) -> Option<String> {
    updates::newer(&tag, env!("CARGO_PKG_VERSION"))
}

#[tauri::command]
fn open_github(release: bool) {
    if let Some(repo) = updates::repo_of(updates::GITHUB_REPO) {
        let page = if release { "/releases/latest" } else { "" };
        sys::open(format!("https://github.com/{repo}{page}").as_ref());
    }
}

#[tauri::command]
fn answer(app: State<'_, App>, text: String) -> Result<(), Fail> {
    app.engine.answer(&text)
}

#[tauri::command]
fn stop(app: State<'_, App>) {
    app.engine.stop();
}

#[tauri::command]
fn open_folder(app: State<'_, App>) {
    if let Some(r) = app.root().filter(|r| r.is_dir()) {
        sys::open(r.as_os_str());
    }
}

#[tauri::command]
async fn open_licenses(h: AppHandle) -> Result<(), Fail> {
    let run = tauri::async_runtime::spawn_blocking(move || packed::notices(&h.state::<App>().home));
    let dir = run.await.map_err(|e| e.to_string()).and_then(|r| r.map_err(|e| e.to_string()));
    let dir = dir.map_err(|e| Fail::with("other_error", &[&e]))?;
    sys::open(dir.as_os_str());
    Ok(())
}

#[tauri::command]
fn open_depot(depot: u32) {
    if let Some(page) = depots::page(depot) {
        sys::open(page.as_ref());
    }
}

#[tauri::command]
async fn quit(h: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let engine = h.state::<App>().engine.clone();
        engine.stop();
        let until = Instant::now() + Duration::from_secs(8);
        while engine.state().running && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        h.exit(0);
    })
    .await;
}

fn main() {
    if !sys::first_copy(TITLE) {
        return;
    }
    let home = settings::home();
    if let Err(e) = packed::loader(&home) {
        sys::message(TITLE, &format!("Kronos Installer couldn't put its files in {}.\n\nYour antivirus may have blocked it.\n\n{e}", home.display()));
        return;
    }
    if tauri::webview_version().is_err() {
        sys::message(TITLE, "This PC doesn't have Microsoft Edge WebView2, which draws this app's window.\n\nInstall the WebView2 Runtime from microsoft.com, then open Kronos Installer again.");
        return;
    }
    let mut last = settings::load(&home);
    if !last.root.is_empty() && place::deleted(std::path::Path::new(&last.root)) {
        forget_place(&mut last);
        let _ = settings::save(&home, &last);
    }
    if let Some(w) = last.wait.as_mut().filter(|w| w.over(limit::now())) {
        w.resume = false;
        let _ = settings::save(&home, &last);
    }
    let saved = Arc::new(Mutex::new(last));
    let web = home.join("webview");
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let h = app.handle().clone();
            let (keep, at) = (saved.clone(), home.clone());
            let told = Mutex::new("");
            let engine = Engine::new(Arc::new(move |e| match e {
                Event::Line(l) => {
                    let _ = h.emit("line", l);
                }
                Event::State(s) => {
                    finished(&s, &keep, &at);
                    call_back(&h, &s, &told);
                    let _ = h.emit("state", s);
                }
            }));
            app.manage(App { home, settings: saved, engine });
            let waiting = app.handle().clone();
            std::thread::spawn(move || watch_wait(&waiting));
            let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title(TITLE)
                .inner_size(WIDTH, HEIGHT)
                .min_inner_size(700.0, 520.0)
                .decorations(false)
                .shadow(true)
                .visible(false)
                .background_color(tauri::window::Color(7, 7, 7, 255))
                .data_directory(web)
                .additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI")
                .center()
                .build()?;
            if let Ok(Some(m)) = w.current_monitor() {
                let area = m.work_area().size.to_logical::<f64>(m.scale_factor());
                if area.width < WIDTH || area.height < HEIGHT {
                    let _ = w.set_size(tauri::LogicalSize::new(WIDTH.min(area.width), HEIGHT.min(area.height)));
                    let _ = w.center();
                }
            }
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(5));
                if !w.is_visible().unwrap_or(true) {
                    let _ = w.show();
                }
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                if w.state::<App>().engine.state().running {
                    api.prevent_close();
                    let _ = w.emit("ask-close", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![info, set_lang, set_game_lang, move_old, notice_read, pick_folder, start, answer, stop, open_folder, open_licenses, open_depot, quit, stay_stopped, size, copy_text, newer, open_github])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        sys::message(TITLE, &format!("Kronos Installer couldn't open its window.\n\n{e}"));
    }
}

fn finished(s: &RunState, keep: &Mutex<Settings>, home: &std::path::Path) {
    if !s.done {
        return;
    }
    let mut k = keep.lock().unwrap();
    let limited = s.end.as_ref().is_some_and(|f| f.code == "too_many_tries");
    k.wait = limited.then(|| Wait::after(k.wait.as_ref(), &k.picks, &k.user, &k.method, limit::now()));
    if s.ok {
        k.picks.clear();
    }
    let _ = settings::save(home, &k);
}
