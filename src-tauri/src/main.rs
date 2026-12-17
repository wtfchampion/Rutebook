#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

// ───────────── Data model ─────────────

#[derive(Serialize, Deserialize, Clone, Default)]
struct WidgetGeom {
    x: Option<f64>,
    y: Option<f64>,
    w: Option<f64>,
    h: Option<f64>,
}

/// Older versions stored items as plain strings; accept both formats.
#[derive(Deserialize)]
#[serde(untagged)]
enum ItemRepr {
    Plain(String),
    Full {
        #[serde(default)]
        text: String,
        #[serde(default)]
        done: bool,
        #[serde(default = "d_kind")]
        kind: String,
        #[serde(default)]
        file: String,
        #[serde(default)]
        dur: f64,
    },
}

/// One row of a note: a line of text, an inline image or an inline voice message.
/// `kind` is "text" | "image" | "audio"; `file` is the media file name for image/audio rows.
#[derive(Serialize, Deserialize, Clone)]
#[serde(from = "ItemRepr")]
struct Item {
    text: String,
    done: bool,
    kind: String,
    file: String,
    dur: f64,
}

impl From<ItemRepr> for Item {
    fn from(r: ItemRepr) -> Self {
        match r {
            ItemRepr::Plain(text) => Item {
                text,
                done: false,
                kind: d_kind(),
                file: String::new(),
                dur: 0.0,
            },
            ItemRepr::Full {
                text,
                done,
                kind,
                file,
                dur,
            } => Item {
                text,
                done,
                kind,
                file,
                dur,
            },
        }
    }
}

fn d_kind() -> String {
    "text".into()
}
fn d_color() -> String {
    "#fff3a3".into()
}
fn d_style() -> String {
    "bullet".into()
}
fn d_opacity() -> f64 {
    0.94
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    title: String,
    items: Vec<Item>,
    pinned: bool,
    #[serde(default = "d_color")]
    color: String,
    #[serde(default = "d_style")]
    style: String, // "bullet" | "check" | "number"
    #[serde(default)]
    images: Vec<String>,
    #[serde(default)]
    favorite: bool,
    #[serde(default = "d_opacity")]
    opacity: f64,
    #[serde(default)]
    on_top: bool,
    #[serde(default)]
    created: i64,
    #[serde(default)]
    updated: i64,
    #[serde(default)]
    widget: WidgetGeom,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Settings {
    #[serde(default = "d_theme")]
    widget_theme: String,
}

fn d_theme() -> String {
    "classic".into()
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            widget_theme: d_theme(),
        }
    }
}

struct AppState {
    notes: Mutex<Vec<Note>>,
    settings: Mutex<Settings>,
    /// Folder that holds everything: Documents\Rutebook
    root: PathBuf,
    file: PathBuf,
    settings_file: PathBuf,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Writes to a temp file first, so a crash can never leave a half-written notes file.
fn write_atomic(path: &Path, data: &str) {
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, data).is_ok() {
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::write(path, data);
            let _ = fs::remove_file(&tmp);
        }
    }
}

fn persist(state: &AppState) {
    if let Ok(notes) = state.notes.lock() {
        if let Ok(json) = serde_json::to_string_pretty(&*notes) {
            write_atomic(&state.file, &json);
        }
    };
}

fn persist_settings(state: &AppState) {
    if let Ok(s) = state.settings.lock() {
        if let Ok(json) = serde_json::to_string_pretty(&*s) {
            write_atomic(&state.settings_file, &json);
        }
    };
}

/// Old versions kept images in a separate gallery list; turn them into inline image rows.
fn migrate_note(n: &mut Note) -> bool {
    if n.images.is_empty() {
        return false;
    }
    for name in n.images.drain(..) {
        n.items.push(Item {
            text: String::new(),
            done: false,
            kind: "image".into(),
            file: name,
            dur: 0.0,
        });
    }
    true
}

fn copy_dir(src: &Path, dst: &Path) {
    if let Ok(rd) = fs::read_dir(src) {
        let _ = fs::create_dir_all(dst);
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() {
                let _ = fs::copy(&p, dst.join(e.file_name()));
            }
        }
    }
}

fn update_geom(app: &AppHandle, id: &str, f: impl FnOnce(&mut WidgetGeom)) {
    let state = app.state::<AppState>();
    if let Ok(mut notes) = state.notes.lock() {
        if let Some(n) = notes.iter_mut().find(|n| n.id == id) {
            f(&mut n.widget);
        }
    };
}

// ───────────── Desktop widgets ─────────────

fn open_widget(app: &AppHandle, note: &Note) -> tauri::Result<()> {
    let label = format!("widget-{}", note.id);
    if app.get_webview_window(&label).is_some() {
        return Ok(());
    }
    let g = &note.widget;
    let mut builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("widget.html".into()))
        .title(&note.title)
        .inner_size(g.w.unwrap_or(290.0), g.h.unwrap_or(360.0))
        .min_inner_size(180.0, 130.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(true)
        .skip_taskbar(true)
        .always_on_top(note.on_top)
        .always_on_bottom(!note.on_top);
    if let (Some(x), Some(y)) = (g.x, g.y) {
        builder = builder.position(x, y);
    }
    let win = builder.build()?;

    // Remember position / size (stored as logical units so DPI scaling stays consistent).
    let app2 = app.clone();
    let id = note.id.clone();
    let w2 = win.clone();
    win.on_window_event(move |e| {
        let sf = w2.scale_factor().unwrap_or(1.0);
        match e {
            WindowEvent::Moved(p) => {
                let l = p.to_logical::<f64>(sf);
                if l.x > -10000.0 {
                    update_geom(&app2, &id, |g| {
                        g.x = Some(l.x);
                        g.y = Some(l.y);
                    });
                }
            }
            WindowEvent::Resized(s) => {
                let l = s.to_logical::<f64>(sf);
                if l.width > 50.0 {
                    update_geom(&app2, &id, |g| {
                        g.w = Some(l.width);
                        g.h = Some(l.height);
                    });
                }
            }
            _ => {}
        }
    });
    Ok(())
}

fn apply_layer(app: &AppHandle, n: &Note) {
    if let Some(w) = app.get_webview_window(&format!("widget-{}", n.id)) {
        let _ = w.set_always_on_top(n.on_top);
        let _ = w.set_always_on_bottom(!n.on_top);
    }
}

/// Makes the set of open widget windows match the notes, then tells every window.
fn sync_widgets(app: &AppHandle) {
    let notes: Vec<Note> = app.state::<AppState>().notes.lock().unwrap().clone();

    for n in notes.iter().filter(|n| n.pinned) {
        let _ = open_widget(app, n);
    }
    for (label, win) in app.webview_windows() {
        if let Some(id) = label.strip_prefix("widget-") {
            if !notes.iter().any(|n| n.id == id && n.pinned) {
                let _ = win.close();
            }
        }
    }
    let _ = app.emit("notes-changed", &notes);
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

// ───────────── Media (images + voice) ─────────────

fn media_dir(app: &AppHandle, kind: &str) -> Result<PathBuf, String> {
    let sub = match kind {
        "image" => "images",
        "audio" => "voices",
        _ => return Err("Unknown media type".into()),
    };
    let dir = app.state::<AppState>().root.join(sub);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn ext_for(kind: &str, head: &str) -> Option<&'static str> {
    let h = head.to_ascii_lowercase();
    if kind == "image" {
        if h.contains("image/png") {
            Some("png")
        } else if h.contains("image/jpeg") || h.contains("image/jpg") {
            Some("jpg")
        } else if h.contains("image/gif") {
            Some("gif")
        } else if h.contains("image/webp") {
            Some("webp")
        } else {
            None
        }
    } else if h.contains("webm") {
        Some("webm")
    } else if h.contains("ogg") || h.contains("opus") {
        Some("ogg")
    } else if h.contains("mpeg") || h.contains("mp3") {
        Some("mp3")
    } else if h.contains("mp4") || h.contains("m4a") {
        Some("m4a")
    } else if h.contains("wav") {
        Some("wav")
    } else if h.contains("aac") {
        Some("aac")
    } else if h.contains("flac") {
        Some("flac")
    } else {
        None
    }
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 100
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

// ───────────── Commands ─────────────
// Commands that may create/close windows are async: doing that from a sync command can deadlock on Windows.

#[tauri::command]
async fn get_notes(state: State<'_, AppState>) -> Result<Vec<Note>, String> {
    Ok(state.notes.lock().map_err(|e| e.to_string())?.clone())
}

#[tauri::command]
async fn save_notes(
    app: AppHandle,
    state: State<'_, AppState>,
    notes: Vec<Note>,
) -> Result<(), String> {
    let layer_changed: Vec<Note> = {
        let mut guard = state.notes.lock().map_err(|e| e.to_string())?;
        let old = guard.clone();
        let mut notes = notes;
        // Widget geometry lives on the Rust side; never let the UI overwrite it.
        for n in notes.iter_mut() {
            if let Some(o) = old.iter().find(|o| o.id == n.id) {
                n.widget = o.widget.clone();
            }
        }
        let changed = notes
            .iter()
            .filter(|n| old.iter().any(|o| o.id == n.id && o.on_top != n.on_top))
            .cloned()
            .collect();
        *guard = notes;
        changed
    };
    persist(&state);
    sync_widgets(&app);
    for n in &layer_changed {
        apply_layer(&app, n);
    }
    Ok(())
}

#[tauri::command]
async fn set_pinned(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    pinned: bool,
) -> Result<(), String> {
    {
        let mut notes = state.notes.lock().map_err(|e| e.to_string())?;
        if let Some(n) = notes.iter_mut().find(|n| n.id == id) {
            n.pinned = pinned;
            n.updated = now_ms();
        }
    }
    persist(&state);
    sync_widgets(&app);
    Ok(())
}

#[tauri::command]
async fn toggle_item(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    index: usize,
) -> Result<(), String> {
    {
        let mut notes = state.notes.lock().map_err(|e| e.to_string())?;
        if let Some(n) = notes.iter_mut().find(|n| n.id == id) {
            if let Some(it) = n.items.get_mut(index) {
                it.done = !it.done;
            }
            n.updated = now_ms();
        }
    }
    persist(&state);
    sync_widgets(&app);
    Ok(())
}

#[tauri::command]
fn open_note(app: AppHandle, id: String) {
    show_main(&app);
    let _ = app.emit_to("main", "select-note", id);
}

/// Saves an image or a voice file (sent as a data URL) and returns the stored file name.
#[tauri::command]
async fn save_media(
    app: AppHandle,
    kind: String,
    data_url: String,
    stem: String,
) -> Result<String, String> {
    let (head, body) = data_url.split_once(',').ok_or("Invalid data")?;
    let ext = ext_for(&kind, head).ok_or("Unsupported file type")?;
    let stem: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(64)
        .collect();
    if stem.is_empty() {
        return Err("Invalid file name".into());
    }
    let bytes = B64.decode(body).map_err(|e| e.to_string())?;
    let name = format!("{stem}.{ext}");
    fs::write(media_dir(&app, &kind)?.join(&name), bytes).map_err(|e| e.to_string())?;
    Ok(name)
}

/// Returns the raw bytes of a stored file (binary IPC, no base64 round trip).
#[tauri::command]
async fn load_media(
    app: AppHandle,
    kind: String,
    name: String,
) -> Result<tauri::ipc::Response, String> {
    if !safe_name(&name) {
        return Err("Invalid file name".into());
    }
    let bytes = fs::read(media_dir(&app, &kind)?.join(&name)).map_err(|e| e.to_string())?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
async fn delete_media(app: AppHandle, kind: String, name: String) -> Result<(), String> {
    if safe_name(&name) {
        let _ = fs::remove_file(media_dir(&app, &kind)?.join(&name));
    }
    Ok(())
}

/// Copies a stored file under a new name (used when duplicating a note).
#[tauri::command]
async fn copy_media(
    app: AppHandle,
    kind: String,
    name: String,
    stem: String,
) -> Result<String, String> {
    if !safe_name(&name) {
        return Err("Invalid file name".into());
    }
    let stem: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(64)
        .collect();
    if stem.is_empty() {
        return Err("Invalid file name".into());
    }
    let dir = media_dir(&app, &kind)?;
    let src = dir.join(&name);
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin")
        .to_string();
    let new_name = format!("{stem}.{ext}");
    fs::copy(&src, dir.join(&new_name)).map_err(|e| e.to_string())?;
    Ok(new_name)
}

// ───────────── Settings / about / links ─────────────

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
}

#[tauri::command]
async fn set_widget_theme(
    app: AppHandle,
    state: State<'_, AppState>,
    theme: String,
) -> Result<(), String> {
    let ok = !theme.is_empty()
        && theme.len() <= 32
        && theme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return Err("Invalid theme".into());
    }
    let snapshot = {
        let mut s = state.settings.lock().map_err(|e| e.to_string())?;
        s.widget_theme = theme;
        s.clone()
    };
    persist_settings(&state);
    let _ = app.emit("settings-changed", &snapshot);
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: String,
    version: String,
    data_dir: String,
}

#[tauri::command]
fn get_app_info(app: AppHandle, state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        name: "Rutebook".into(),
        version: app.package_info().version.to_string(),
        data_dir: state.root.to_string_lossy().to_string(),
    }
}

const ALLOWED_URLS: [&str; 2] = ["https://github.com/wtfchampion", "https://t.me/Champ_Studio"];

#[cfg(target_os = "windows")]
fn open_external(target: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", target])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn open_external(target: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn open_external(target: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Only the creator's own links can be opened from the UI.
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !ALLOWED_URLS.contains(&url.as_str()) {
        return Err("URL not allowed".into());
    }
    open_external(&url)
}

#[tauri::command]
fn open_data_dir(state: State<'_, AppState>) -> Result<(), String> {
    open_external(&state.root.to_string_lossy())
}

#[tauri::command]
fn get_autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|e| e.to_string())
}

// ───────────── Entry point ─────────────

fn main() {
    tauri::Builder::default()
        // Must be registered first: a second launch just brings the first window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .invoke_handler(tauri::generate_handler![
            get_notes,
            save_notes,
            set_pinned,
            toggle_item,
            open_note,
            save_media,
            load_media,
            delete_media,
            copy_media,
            get_settings,
            set_widget_theme,
            get_app_info,
            open_url,
            open_data_dir,
            get_autostart,
            set_autostart
        ])
        .setup(|app| {
            // Everything lives in Documents\Rutebook (falls back to the app-data folder if Documents is unavailable).
            let root = app
                .path()
                .document_dir()
                .map(|d| d.join("Rutebook"))
                .or_else(|_| app.path().app_data_dir())?;
            fs::create_dir_all(root.join("images"))?;
            fs::create_dir_all(root.join("voices"))?;
            let file = root.join("notes.json");
            let settings_file = root.join("settings.json");

            // One-time import from the pre-1.0 location (%APPDATA%\com.notewidgets.app); the old copy is left untouched.
            if !file.exists() {
                if let Ok(old) = app.path().data_dir().map(|d| d.join("com.notewidgets.app")) {
                    if old.join("notes.json").exists() {
                        let _ = fs::copy(old.join("notes.json"), &file);
                        copy_dir(&old.join("images"), &root.join("images"));
                    }
                }
            }

            let mut notes: Vec<Note> = match fs::read_to_string(&file) {
                Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| {
                    // Unreadable file: keep a copy instead of silently overwriting it.
                    let _ = fs::copy(&file, root.join("notes.broken.json"));
                    Vec::new()
                }),
                Err(_) => Vec::new(),
            };
            let migrated = notes.iter_mut().fold(false, |acc, n| migrate_note(n) || acc);
            let settings: Settings = fs::read_to_string(&settings_file)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();

            app.manage(AppState {
                notes: Mutex::new(notes),
                settings: Mutex::new(settings),
                root,
                file,
                settings_file,
            });
            if migrated {
                persist(&app.state::<AppState>());
            }

            if let Some(main) = app.get_webview_window("main") {
                // Closing the main window only hides it; widgets stay on the desktop.
                let m = main.clone();
                main.on_window_event(move |e| {
                    if let WindowEvent::CloseRequested { api, .. } = e {
                        api.prevent_close();
                        let _ = m.hide();
                    }
                });
                // Launched by "Start with Windows": stay in the tray.
                if std::env::args().any(|a| a == "--hidden") {
                    let _ = main.hide();
                }
            }

            let show = MenuItem::with_id(app, "show", "Open Rutebook", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Rutebook")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "show" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = ev
                    {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            sync_widgets(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building app")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                persist(&*app.state::<AppState>());
            }
        });
}
