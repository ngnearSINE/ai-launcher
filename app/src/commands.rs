//! Commands the UI invokes. Each one goes through `Core` so saving, broadcasting and tray
//! updates happen in one place.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use launcher_core::adapters::webapp::{preset_install, webapp_install, PRESETS};
use launcher_core::catalog;
use launcher_core::{new_id, Group, Installation, Instance, Settings};
use serde_json::Value;
use tauri::{AppHandle, Manager, State};

use crate::core::Core;
use crate::snapshot::{self, Snapshot};

type Res<T> = Result<T, String>;
type C<'a> = State<'a, Arc<Core>>;

/// Runs a command's work off the window thread. A plain (synchronous) command holds that thread,
/// so starting a program, moving a folder to the recycle bin or reading the disk there freezes
/// every window until it is done.
async fn off_main<T: Send + 'static>(core: C<'_>, f: impl FnOnce(&Arc<Core>) -> Res<T> + Send + 'static) -> Res<T> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || f(&core)).await.map_err(|e| e.to_string())?
}

pub fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        get_state,
        launch,
        focus,
        close_windows,
        quit,
        restart,
        create_instance,
        update_instance,
        duplicate_instance,
        delete_instance,
        reorder_instances,
        create_group,
        rename_group,
        delete_group,
        add_installation,
        add_webapp,
        update_installation,
        remove_installation,
        rescan,
        update_settings,
        reset_settings,
        refresh_usage,
        cli_usage_account,
        open_profile,
        open_config_dir,
        create_shortcut,
        profile_size,
        instance_stats,
        export_catalog,
        import_catalog,
        show_window,
        hide_window,
        launch_best_claude,
        quit_app,
        app_icons,
        check_update,
        install_update,
        add_installed_web_app,
        fit_float,
        float_undock,
        float_resize,
        float_grab,
    ]
}

/// Pulls the floating strip out of the taskbar (`drag`: it follows the held mouse button).
#[tauri::command]
async fn float_undock(app: AppHandle, core: State<'_, Arc<Core>>) -> Res<()> {
    #[cfg(windows)]
    {
        let (app2, core2) = (app.clone(), core.inner().clone());
        let _ = app.run_on_main_thread(move || crate::dock::undock(&app2, &core2));
    }
    #[cfg(not(windows))]
    let _ = (app, core);
    Ok(())
}

/// The strip's handle was pressed: it moves with the mouse. Floating, Windows' own move loop
/// (with the magnet); in the taskbar, along it (or out of it).
#[tauri::command]
async fn float_grab(app: AppHandle, core: State<'_, Arc<Core>>) -> Res<()> {
    let Some(w) = app.get_webview_window("float") else { return Ok(()) };
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() {
        let hwnd = h.0 as isize;
        if launcher_platform::win::dock::is_docked(hwnd) {
            crate::dock::dock_drag(&app, core.inner());
        } else {
            let _ = app.run_on_main_thread(move || {
                launcher_platform::win::magnet::begin_move(hwnd);
            });
        }
    }
    #[cfg(not(windows))]
    {
        let _ = core;
        let _ = w.start_dragging();
    }
    Ok(())
}

/// Starts resizing the floating strip from the cursor (`dir`: `North` … `SouthEast`).
#[tauri::command]
async fn float_resize(app: AppHandle, core: State<'_, Arc<Core>>, dir: String) -> Res<()> {
    let Some(w) = app.get_webview_window("float") else { return Ok(()) };
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() {
        let hwnd = h.0 as isize;
        // In the taskbar the window's sizing loop does not work: the launcher follows the mouse.
        if launcher_platform::win::dock::is_docked(hwnd) {
            crate::dock::dock_resize(&app, core.inner(), &dir);
            return Ok(());
        }
        let _ = app.run_on_main_thread(move || {
            launcher_platform::win::magnet::begin_resize(hwnd, &dir);
        });
    }
    #[cfg(not(windows))]
    {
        use tauri_runtime::ResizeDirection as D;
        let d = match dir.as_str() {
            "North" => D::North,
            "NorthEast" => D::NorthEast,
            "NorthWest" => D::NorthWest,
            "South" => D::South,
            "SouthEast" => D::SouthEast,
            "SouthWest" => D::SouthWest,
            "West" => D::West,
            _ => D::East,
        };
        let _ = core;
        let _ = AsRef::<tauri::Webview<_>>::as_ref(&w).window().start_resize_dragging(d);
    }
    Ok(())
}

/// The floating strip's shape at 100 % (logical px); the launcher sizes the window from it.
#[tauri::command]
async fn fit_float(app: AppHandle, core: State<'_, Arc<Core>>, layout: crate::windows::FloatLayout) -> Res<()> {
    if let Some(w) = app.get_webview_window("float") {
        crate::windows::set_float_layout(&w, core.inner(), layout);
    }
    Ok(())
}

/// Adds an installed browser web app (from the Start menu) with its default instance.
#[tauri::command]
fn add_installed_web_app(core: C, app_id: String) -> Res<String> {
    let p = core.web_apps.lock().iter().find(|p| p.app_id == app_id).cloned().ok_or("not-a-file")?;
    core.mutate(true, |d| {
        let browsers: Vec<Installation> = d.installations.iter().filter(|i| i.adapter == "chromium").cloned().collect();
        let install = launcher_core::adapters::webapp::pwa_install(&p, &browsers, &core.env);
        let id = install.id.clone();
        d.dismissed.retain(|x| x != &id);
        if !d.installations.iter().any(|i| i.id == id) {
            let alias = install.name.clone();
            d.installations.push(install);
            catalog::create_instance(d, &core.registry, &core.env, &id, &alias, None, true)?;
        }
        Ok(id)
    })
}

#[tauri::command]
async fn check_update(core: State<'_, Arc<Core>>) -> Res<()> {
    let core = core.inner().clone();
    // A manual check clears a previous error or "latest" so it runs again.
    {
        let mut s = core.update.lock();
        if matches!(*s, crate::updater::UpdateState::Error { .. } | crate::updater::UpdateState::Latest { .. }) {
            *s = crate::updater::UpdateState::Idle;
        }
    }
    crate::updater::check(&core).await;
    Ok(())
}

#[tauri::command]
async fn install_update(core: State<'_, Arc<Core>>) -> Res<bool> {
    Ok(crate::updater::install(core.inner()).await)
}

#[tauri::command]
async fn app_icons(core: State<'_, Arc<Core>>) -> Res<std::collections::HashMap<String, String>> {
    let core = core.inner().clone();
    Ok(tauri::async_runtime::spawn_blocking(move || crate::icons::app_icons(&core)).await.unwrap_or_default())
}

#[tauri::command]
fn get_state(core: C) -> Snapshot {
    snapshot::build(&core)
}

#[tauri::command]
async fn launch(core: C<'_>, id: String) -> Res<()> {
    off_main(core, move |core| core.launch(&id)).await
}

#[tauri::command]
async fn focus(core: C<'_>, id: String) -> Res<bool> {
    off_main(core, move |core| Ok(core.focus(&id))).await
}

#[tauri::command]
async fn close_windows(core: C<'_>, id: String) -> Res<bool> {
    off_main(core, move |core| Ok(core.close_windows(&id))).await
}

#[tauri::command]
async fn quit(core: C<'_>, id: String) -> Res<usize> {
    off_main(core, move |core| Ok(core.quit(&id))).await
}

#[tauri::command]
async fn restart(core: C<'_>, id: String) -> Res<()> {
    off_main(core, move |core| core.restart(&id)).await
}

#[tauri::command]
fn create_instance(core: C, installation_id: String, alias: String, color: Option<String>, group_id: Option<String>, use_default: Option<bool>) -> Res<String> {
    let inst = core.mutate(true, |d| {
        let mut inst = catalog::create_instance(d, &core.registry, &core.env, &installation_id, &alias, color, use_default.unwrap_or(false))?;
        inst.group_id = group_id.filter(|g| d.groups.iter().any(|x| &x.id == g));
        if let Some(slot) = d.instances.iter_mut().find(|i| i.id == inst.id) {
            *slot = inst.clone();
        }
        Ok(inst)
    })?;
    if let Some(dir) = inst.profile.dir() {
        let _ = std::fs::create_dir_all(dir);
    }
    Ok(inst.id)
}

/// Fields the UI may change on an instance.
const INSTANCE_FIELDS: &[&str] = &["alias", "color", "glyph", "groupId", "note", "launch", "advanced", "favorite"];

fn merge_fields(target: &mut Value, patch: &Value, allowed: &[&str]) {
    if let (Some(t), Some(p)) = (target.as_object_mut(), patch.as_object()) {
        for (k, v) in p {
            if allowed.contains(&k.as_str()) {
                t.insert(k.clone(), v.clone());
            }
        }
    }
}

#[tauri::command]
fn update_instance(core: C, id: String, patch: Value) -> Res<()> {
    core.mutate(true, |d| {
        let slot = d.instances.iter_mut().find(|i| i.id == id).ok_or("instance-missing")?;
        let mut v = serde_json::to_value(&*slot).map_err(|e| e.to_string())?;
        merge_fields(&mut v, &patch, INSTANCE_FIELDS);
        let mut next: Instance = serde_json::from_value(v).map_err(|e| e.to_string())?;
        if next.alias.trim().is_empty() {
            next.alias = slot.alias.clone();
        }
        *slot = next;
        Ok(())
    })?;
    #[cfg(windows)]
    crate::taskbar::invalidate();
    Ok(())
}

#[tauri::command]
fn duplicate_instance(core: C, id: String) -> Res<String> {
    core.mutate(true, |d| catalog::duplicate_instance(d, &core.registry, &core.env, &id).map(|i| i.id))
}

/// Removes an instance. With `delete_data`, its own profile folders go to the recycle bin
/// (or are deleted when the user turned the recycle bin off). The app's default folder is never
/// touched.
#[tauri::command]
async fn delete_instance(core: C<'_>, id: String, delete_data: bool) -> Res<Vec<String>> {
    off_main(core, move |core| delete(core, &id, delete_data)).await
}

fn delete(core: &Core, id: &str, delete_data: bool) -> Res<Vec<String>> {
    let inst = core.instance(id).ok_or("instance-missing")?;
    if core.run_info(id).is_some() && delete_data {
        return Err("instance-running".into());
    }
    let paths: Vec<PathBuf> = {
        let store = core.store.lock();
        catalog::instance_data_paths(&store.data, &core.registry, &core.env, &inst)
    };
    let trash = core.settings().delete_moves_to_trash;
    let mut removed = Vec::new();
    if delete_data {
        for p in &paths {
            let r = if trash { trash::delete(p).map_err(|e| e.to_string()) } else { std::fs::remove_dir_all(p).map_err(|e| e.to_string()) };
            r.map_err(|e| format!("delete {}: {e}", p.display()))?;
            removed.push(p.display().to_string());
        }
    }
    core.mutate(true, |d| {
        d.instances.retain(|i| i.id != id);
        if !delete_data {
            catalog::forget_profile(d, &core.env, &inst);
        }
        Ok(())
    })?;
    let _ = std::fs::remove_file(crate::shortcuts::start_menu_path(core, &inst));
    Ok(removed)
}

#[tauri::command]
fn reorder_instances(core: C, ids: Vec<String>) -> Res<()> {
    core.mutate(true, |d| {
        for (n, id) in ids.iter().enumerate() {
            if let Some(i) = d.instances.iter_mut().find(|i| &i.id == id) {
                i.order = n as i64;
            }
        }
        Ok(())
    })
}

#[tauri::command]
fn create_group(core: C, name: String) -> Res<String> {
    core.mutate(true, |d| {
        let g = Group { id: new_id(), name: name.trim().to_string(), order: d.groups.len() as i64 };
        let id = g.id.clone();
        d.groups.push(g);
        Ok(id)
    })
}

#[tauri::command]
fn rename_group(core: C, id: String, name: String) -> Res<()> {
    core.mutate(true, |d| {
        let g = d.groups.iter_mut().find(|g| g.id == id).ok_or("group-missing")?;
        g.name = name.trim().to_string();
        Ok(())
    })
}

#[tauri::command]
fn delete_group(core: C, id: String) -> Res<()> {
    core.mutate(true, |d| {
        d.groups.retain(|g| g.id != id);
        for i in d.instances.iter_mut().filter(|i| i.group_id.as_deref() == Some(&id)) {
            i.group_id = None;
        }
        Ok(())
    })
}

/// Registers an executable the user picked. Returns the installation id and creates a first
/// instance for it.
#[tauri::command]
fn add_installation(core: C, path: String, name: Option<String>) -> Res<String> {
    let exe = PathBuf::from(path.trim().trim_matches('"'));
    if !exe.is_file() && std::fs::symlink_metadata(&exe).is_err() {
        return Err("not-a-file".into());
    }
    let mut install: Installation = core.registry.recognize(&exe, &core.env).ok_or("unrecognized")?;
    if let Some(n) = name.filter(|n| !n.trim().is_empty()) {
        install.name = n.trim().to_string();
    }
    let id = install.id.clone();
    core.mutate(true, |d| {
        // Picked by hand although it is already listed: show it again instead of listing it twice.
        d.dismissed.retain(|x| x != &id);
        if let Some(known) = d.installations.iter_mut().find(|i| i.id == id) {
            known.hidden = false;
            known.present = true;
            if d.instances.iter().any(|i| i.installation_id == id) {
                return Ok(());
            }
        } else {
            d.installations.push(install.clone());
        }
        let alias = install.name.clone();
        catalog::create_instance(d, &core.registry, &core.env, &id, &alias, None, true)?;
        Ok(())
    })?;
    Ok(id)
}

/// Adds a web app from a preset id, or a custom `{name, url}` served by a browser installation.
#[tauri::command]
fn add_webapp(core: C, preset: Option<String>, name: Option<String>, url: Option<String>, browser: Option<String>) -> Res<String> {
    core.mutate(true, |d| {
        let browser = match &browser {
            Some(b) => d.installations.iter().find(|i| &i.id == b && i.adapter == "chromium"),
            None => d.installations.iter().find(|i| i.adapter == "chromium" && i.present),
        }
        .cloned()
        .ok_or("browser-missing")?;
        let install = match preset.as_deref().and_then(|p| PRESETS.iter().find(|x| x.id == p)) {
            Some(p) => {
                let mut i = preset_install(p, &browser);
                if d.installations.iter().any(|x| x.id == i.id) {
                    i.id = format!("webapp:{}", new_id());
                }
                i
            }
            None => {
                let url = url.clone().filter(|u| u.starts_with("https://") || u.starts_with("http://")).ok_or("url-invalid")?;
                let name = name.clone().filter(|n| !n.trim().is_empty()).ok_or("name-missing")?;
                let mut i = webapp_install(&format!("webapp:{}", new_id()), name.trim(), &url, "web", launcher_core::DEFAULT_BRAND_COLOR, &browser);
                i.source = launcher_core::InstallSource::Manual;
                i
            }
        };
        d.dismissed.retain(|x| x != &install.id);
        let id = install.id.clone();
        let alias = install.name.clone();
        d.installations.push(install);
        catalog::create_instance(d, &core.registry, &core.env, &id, &alias, None, false)?;
        Ok(id)
    })
}

const INSTALL_FIELDS: &[&str] = &["name", "hidden", "options"];

#[tauri::command]
fn update_installation(core: C, id: String, patch: Value) -> Res<()> {
    core.mutate(true, |d| {
        let slot = d.installations.iter_mut().find(|i| i.id == id).ok_or("installation-missing")?;
        let mut v = serde_json::to_value(&*slot).map_err(|e| e.to_string())?;
        // Options merge key by key so the UI can flip one flag without resending the rest.
        if let Some(opts) = patch.get("options").and_then(Value::as_object) {
            if let Some(cur) = v.get_mut("options").and_then(Value::as_object_mut) {
                for (k, val) in opts {
                    cur.insert(k.clone(), val.clone());
                }
            }
        }
        let mut rest = patch.clone();
        if let Some(o) = rest.as_object_mut() {
            o.remove("options");
        }
        merge_fields(&mut v, &rest, INSTALL_FIELDS);
        *slot = serde_json::from_value(v).map_err(|e| e.to_string())?;
        Ok(())
    })
}

/// Removes an app from the launcher (and its instances when `with_instances`). Detected apps are
/// remembered as dismissed so a rescan does not bring them back.
#[tauri::command]
fn remove_installation(core: C, id: String, with_instances: bool) -> Res<()> {
    let gone: Vec<Instance> = core.store.lock().data.instances.iter().filter(|i| i.installation_id == id).cloned().collect();
    let shortcuts: Vec<PathBuf> = gone.iter().map(|i| crate::shortcuts::start_menu_path(&core, i)).collect();
    core.mutate(true, |d| {
        let has = d.instances.iter().any(|i| i.installation_id == id);
        if has && !with_instances {
            return Err("has-instances".into());
        }
        d.instances.retain(|i| i.installation_id != id);
        if let Some(i) = d.installations.iter().find(|i| i.id == id) {
            if i.source == launcher_core::InstallSource::Detected && !d.dismissed.contains(&id) {
                d.dismissed.push(id.clone());
            }
        }
        d.installations.retain(|i| i.id != id);
        Ok(())
    })?;
    for link in shortcuts {
        let _ = std::fs::remove_file(link);
    }
    Ok(())
}

#[tauri::command]
async fn rescan(core: C<'_>) -> Res<()> {
    off_main(core, |core| {
        core.mutate(true, |d| {
            d.dismissed.clear();
            Ok(())
        })?;
        core.sync_catalog();
        Ok(())
    })
    .await
}

/// Names of the settings that differ, as the UI spells them.
fn changed_keys(before: &Settings, now: &Settings) -> Vec<String> {
    let (Ok(Value::Object(before)), Ok(Value::Object(now))) = (serde_json::to_value(before), serde_json::to_value(now)) else {
        return Vec::new();
    };
    now.into_iter().filter(|(k, v)| before.get(k) != Some(v)).map(|(k, _)| k).collect()
}

/// Puts changed settings into effect (`before` = what was in effect). Editing, resetting and
/// importing settings all end here, so none of them can forget a part.
fn apply_settings(app: &AppHandle, core: &Arc<Core>, before: &Settings) {
    let now = core.settings();
    let keys = changed_keys(before, &now);
    let any = |f: &dyn Fn(&str) -> bool| keys.iter().any(|k| f(k));
    if any(&|k| k.contains("otkey")) {
        crate::hotkeys::apply(app, core);
    }
    if any(&|k| k.starts_with("float") && k != "floatPosition") {
        #[cfg(windows)]
        if before.float_docked && !now.float_docked {
            let (app2, core2) = (app.clone(), core.clone());
            let _ = app.run_on_main_thread(move || crate::dock::undock(&app2, &core2));
        }
        crate::windows::sync_float(app, core);
    }
    if before.float_position.is_some() && now.float_position.is_none() && !before.float_docked && !now.float_docked {
        crate::windows::reset_float_position(app);
    }
    if any(&|k| matches!(k, "glass" | "theme" | "backgroundEffect")) {
        crate::windows::apply_appearance(app, core);
    }
    if any(&|k| k == "startWithOs") {
        core.sync_autostart();
    }
    #[cfg(windows)]
    if any(&|k| k.starts_with("taskbar")) {
        crate::taskbar::invalidate();
    }
    // Only these change what is read; the other usage settings are about how it is drawn.
    if any(&|k| matches!(k, "usageEnabled" | "usageRefreshMinutes")) {
        crate::usage::refresh_now(core, None);
    }
}

// Commands that may create windows are async: creating a window from a synchronous command
// deadlocks on Windows (the IPC handler holds the main thread).
#[tauri::command]
async fn update_settings(app: AppHandle, core: State<'_, Arc<Core>>, patch: Value) -> Res<()> {
    let before = core.mutate(true, |d| {
        let before = d.settings.clone();
        let mut v = serde_json::to_value(&before).map_err(|e| e.to_string())?;
        if let (Some(t), Some(p)) = (v.as_object_mut(), patch.as_object()) {
            for (k, val) in p {
                if t.contains_key(k) {
                    t.insert(k.clone(), val.clone());
                }
            }
        }
        d.settings = serde_json::from_value::<Settings>(v).map_err(|e| e.to_string())?;
        Ok(before)
    })?;
    apply_settings(&app, &core, &before);
    Ok(())
}

#[tauri::command]
async fn reset_settings(app: AppHandle, core: State<'_, Arc<Core>>) -> Res<()> {
    let before = core.mutate(true, |d| Ok(std::mem::take(&mut d.settings)))?;
    apply_settings(&app, &core, &before);
    Ok(())
}

/// Reads usage again now. When every source asked for is still rate limited, returns when the
/// first of them is read next instead.
#[tauri::command]
fn refresh_usage(core: C, id: Option<String>) -> Option<chrono::DateTime<chrono::Utc>> {
    crate::usage::refresh_now(&core, id.as_deref())
}

/// The sign-in a CLI usage source holds on this computer (`codex`, `grok`, `agy`), read from
/// local files only; None when that CLI is not installed or not signed in.
#[tauri::command]
async fn cli_usage_account(source: String) -> Res<Option<launcher_usage::cli::CliAccount>> {
    use launcher_usage::{agy, codex, grok_cli};
    let kind = launcher_core::UsageKind::from_cli_id(&source).ok_or("unknown-source")?;
    let read = move || match kind {
        launcher_core::UsageKind::CodexCli => codex::account(),
        launcher_core::UsageKind::GrokCli => grok_cli::account(),
        _ => agy::account(),
    };
    Ok(tauri::async_runtime::spawn_blocking(read).await.unwrap_or(None))
}

fn open(app: &AppHandle, path: &Path) -> Res<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_path(path.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_profile(app: AppHandle, core: C, id: String) -> Res<()> {
    let inst = core.instance(&id).ok_or("instance-missing")?;
    let dir = core.profile_dir_of(&inst).ok_or("no-profile")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open(&app, &dir)
}

#[tauri::command]
fn open_config_dir(app: AppHandle, core: C) -> Res<()> {
    std::fs::create_dir_all(&core.config_dir).map_err(|e| e.to_string())?;
    open(&app, &core.config_dir)
}

/// `place`: `desktop` or `startMenu`. The shortcut carries the instance's taskbar ID, so pinning
/// it and the running window share one button.
#[tauri::command]
async fn create_shortcut(core: C<'_>, id: String, place: String) -> Res<String> {
    off_main(core, move |core| crate::shortcuts::create(core, &id, &place).map(|p| p.display().to_string())).await
}

/// Size of the instance's own folders in bytes (default profiles report the app folder).
#[tauri::command]
async fn profile_size(core: State<'_, Arc<Core>>, id: String) -> Res<u64> {
    let inst = core.instance(&id).ok_or("instance-missing")?;
    let dir = core.profile_dir_of(&inst).ok_or("no-profile")?;
    Ok(tauri::async_runtime::spawn_blocking(move || dir_size(&dir)).await.map_err(|e| e.to_string())?)
}

#[derive(serde::Serialize)]
struct InstanceStats {
    memory: u64,
    processes: usize,
}

/// Memory of a running instance (all its processes). Polled by the detail pane only while it
/// shows that instance.
#[tauri::command]
async fn instance_stats(core: State<'_, Arc<Core>>, id: String) -> Res<InstanceStats> {
    let pids = core.run_info(&id).map(|r| r.pids).unwrap_or_default();
    let (memory, processes) = tauri::async_runtime::spawn_blocking(move || launcher_platform::process::memory_of(&pids)).await.map_err(|e| e.to_string())?;
    Ok(InstanceStats { memory, processes })
}

fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

#[tauri::command]
fn export_catalog(core: C, path: String) -> Res<()> {
    let json = serde_json::to_vec_pretty(&core.store.lock().data).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

/// Replaces settings, groups and instance definitions from an exported file. Installations are
/// re-detected on this machine; instances whose app is missing stay listed as unavailable.
#[tauri::command]
async fn import_catalog(app: AppHandle, core: State<'_, Arc<Core>>, path: String) -> Res<()> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let incoming: launcher_core::store::StoreFile = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let mut settings = incoming.settings;
    settings.migrate();
    let before = core.mutate(true, |d| {
        let before = std::mem::replace(&mut d.settings, settings);
        d.groups = incoming.groups;
        for inst in incoming.instances {
            if !d.instances.iter().any(|i| i.id == inst.id) {
                d.instances.push(inst);
            }
        }
        for inst in incoming.installations {
            if !d.installations.iter().any(|i| i.id == inst.id) {
                d.installations.push(inst);
            }
        }
        Ok(before)
    })?;
    apply_settings(&app, &core, &before);
    off_main(core, |core| {
        core.sync_catalog();
        Ok(())
    })
    .await
}

#[tauri::command]
async fn show_window(app: AppHandle, label: String) {
    match label.as_str() {
        "quick" => crate::windows::show_quick(&app, None),
        _ => crate::windows::show_main(&app),
    }
}

#[tauri::command]
fn hide_window(app: AppHandle, label: String) {
    crate::windows::hide(&app, &label);
}

#[tauri::command]
async fn launch_best_claude(core: C<'_>) -> Res<String> {
    off_main(core, |core| core.launch_best_claude()).await
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}
