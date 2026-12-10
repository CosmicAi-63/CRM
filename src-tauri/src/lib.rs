//! Simple CRM: Tauri app glue (commands and the menu bar).
//! Storage and export logic lives in `store.rs`.

mod store;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use store::{Contact, Store};
use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Manager, State, Theme};

struct AppState(Mutex<Store>);

fn lock<'a>(state: &'a State<AppState>) -> Result<std::sync::MutexGuard<'a, Store>, String> {
    state.0.lock().map_err(|_| "The app is busy. Please try again.".to_string())
}

#[tauri::command]
fn load_contacts(state: State<AppState>) -> Result<Value, String> {
    let mut store = lock(&state)?;
    let contacts = store.load()?;
    Ok(json!({ "contacts": contacts, "file": store.data_file() }))
}

#[tauri::command]
fn save_contacts(state: State<AppState>, contacts: Vec<Contact>) -> Result<(), String> {
    lock(&state)?.save(contacts)
}

#[tauri::command]
fn default_export_path(app: AppHandle, format: String, date: String) -> Result<String, String> {
    let ext = if format == "xlsx" { "xlsx" } else { "csv" };
    let safe_date: String = date.chars().filter(|c| c.is_ascii_digit() || *c == '-').take(10).collect();
    let dir = app.path().download_dir().or_else(|_| app.path().home_dir()).map_err(|e| e.to_string())?;
    Ok(dir.join(format!("{safe_date}-contacts.{ext}")).to_string_lossy().into_owned())
}

#[tauri::command]
fn export_contacts(state: State<AppState>, format: String, path: String) -> Result<Value, String> {
    let count = lock(&state)?.export(&format, &PathBuf::from(&path))?;
    Ok(json!({ "file": path, "count": count }))
}

#[tauri::command]
fn reveal(state: State<AppState>, path: Option<String>) -> Result<(), String> {
    let target = match path {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => lock(&state)?.data_file(),
    };
    tauri_plugin_opener::reveal_item_in_dir(target).map_err(|e| e.to_string())
}

fn apply_theme(app: &AppHandle, theme: &str) {
    let t = match theme {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    };
    for w in app.webview_windows().values() {
        let _ = w.set_theme(t);
    }
}

#[tauri::command]
fn get_theme(state: State<AppState>) -> Result<String, String> {
    Ok(lock(&state)?.theme())
}

#[tauri::command]
fn set_theme(app: AppHandle, state: State<AppState>, theme: String) -> Result<String, String> {
    let saved = lock(&state)?.set_theme(&theme)?;
    apply_theme(&app, &saved);
    Ok(saved)
}

fn data_dir(app: &AppHandle) -> PathBuf {
    if let Ok(dir) = std::env::var("SIMPLE_CRM_DATA_DIR") {
        return PathBuf::from(dir);
    }
    app.path()
        .document_dir()
        .or_else(|_| app.path().home_dir())
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("Simple CRM")
}

fn build_menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let item = |id: &str, label: &str, accel: Option<&str>| {
        let b = MenuItemBuilder::with_id(id, label);
        match accel {
            Some(a) => b.accelerator(a).build(app),
            None => b.build(app),
        }
    };

    let app_menu = SubmenuBuilder::new(app, "Simple CRM")
        .item(&PredefinedMenuItem::about(app, Some("About Simple CRM"), None)?)
        .item(&item("check-updates", "Check for Updates…", None)?)
        .separator()
        .item(&PredefinedMenuItem::hide(app, None)?)
        .item(&PredefinedMenuItem::hide_others(app, None)?)
        .item(&PredefinedMenuItem::show_all(app, None)?)
        .separator()
        .item(&PredefinedMenuItem::quit(app, None)?)
        .build()?;

    let file_menu = SubmenuBuilder::new(app, "File")
        .item(&item("new", "New Contact", Some("CmdOrCtrl+N"))?)
        .item(&item("find", "Find", Some("CmdOrCtrl+F"))?)
        .separator()
        .item(&item("export-xlsx", "Export to Excel…", Some("CmdOrCtrl+E"))?)
        .item(&item("export-csv", "Export to CSV…", Some("CmdOrCtrl+Shift+E"))?)
        .separator()
        .item(&item("show-data", "Show Data File", None)?)
        .separator()
        .item(&PredefinedMenuItem::close_window(app, None)?)
        .build()?;

    // The Edit menu makes copy, paste, and undo work in text fields on macOS.
    let edit_menu = SubmenuBuilder::new(app, "Edit")
        .item(&PredefinedMenuItem::undo(app, None)?)
        .item(&PredefinedMenuItem::redo(app, None)?)
        .separator()
        .item(&PredefinedMenuItem::cut(app, None)?)
        .item(&PredefinedMenuItem::copy(app, None)?)
        .item(&PredefinedMenuItem::paste(app, None)?)
        .item(&PredefinedMenuItem::select_all(app, None)?)
        .build()?;

    let window_menu = SubmenuBuilder::new(app, "Window")
        .item(&PredefinedMenuItem::minimize(app, None)?)
        .item(&PredefinedMenuItem::maximize(app, None)?)
        .item(&PredefinedMenuItem::fullscreen(app, None)?)
        .build()?;

    MenuBuilder::new(app).items(&[&app_menu, &file_menu, &edit_menu, &window_menu]).build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let store = Store::new(data_dir(&handle));
            let theme = store.theme();
            app.manage(AppState(Mutex::new(store)));
            app.set_menu(build_menu(&handle)?)?;
            apply_theme(&handle, &theme);
            Ok(())
        })
        .on_menu_event(|app, event| {
            let id = event.id().0.as_str();
            if id == "show-data" {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(store) = state.0.lock() {
                        let _ = tauri_plugin_opener::reveal_item_in_dir(store.data_file());
                    }
                }
                return;
            }
            let _ = app.emit("menu", id.to_string());
        })
        .invoke_handler(tauri::generate_handler![
            load_contacts,
            save_contacts,
            default_export_path,
            export_contacts,
            reveal,
            get_theme,
            set_theme
        ])
        .run(tauri::generate_context!())
        .expect("error while running Simple CRM");
}
