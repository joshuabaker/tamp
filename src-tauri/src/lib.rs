pub mod encode;
pub mod error;
pub mod pipeline;
pub mod probe;
pub mod scan;
pub mod search;
pub mod settings;
pub mod timing;
pub mod tools;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod notify;
#[cfg(target_os = "macos")]
mod queue;
#[cfg(target_os = "macos")]
mod updates;

#[cfg(target_os = "macos")]
pub use app::run;

#[cfg(target_os = "macos")]
mod app {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
    use tauri::{
        AppHandle, Emitter, Manager, RunEvent, State, TitleBarStyle, WebviewUrl,
        WebviewWindowBuilder, WindowEvent,
    };
    use tauri_plugin_opener::OpenerExt;

    use crate::queue::{Queue, Shared, Snapshot};
    use crate::settings::Settings;
    use crate::tools::Tools;
    use crate::updates::{self, Updates};
    use crate::{macos, notify};

    /// The app's one queue. Settings are app-wide and live in it.
    type Q<'a> = State<'a, Arc<Queue>>;

    #[tauri::command]
    fn get_state(queue: Q) -> Snapshot {
        queue.snapshot()
    }

    #[tauri::command]
    fn add_paths(app: AppHandle, queue: Q, paths: Vec<PathBuf>) {
        let queue = Arc::clone(&queue);
        std::thread::spawn(move || queue.add_paths(&app, paths));
    }

    #[tauri::command]
    fn choose_files(app: AppHandle, queue: Q) {
        choose_and_add(&app, Arc::clone(&queue));
    }

    #[tauri::command]
    async fn remove_items(app: AppHandle, queue: Q<'_>, ids: Vec<u64>) -> Result<bool, ()> {
        let queue = Arc::clone(&queue);
        let Some(name) = queue.compressing_among(&ids) else {
            queue.remove(&app, &ids, false);
            return Ok(true);
        };
        // A video that's compressing is only removed once the person says
        // to stop it.
        let Some(main) = app.get_webview_window("main") else {
            return Ok(false);
        };
        let (tx, rx) = std::sync::mpsc::channel();
        macos::alert(
            &main,
            format!("Stop compressing \u{201c}{name}\u{201d}?"),
            "It\u{2019}s still compressing. Removing it stops it and deletes the unfinished file."
                .into(),
            vec!["Stop and Remove".into(), "Cancel".into()],
            None,
            move |button, _| {
                let _ = tx.send(button == 0);
            },
        );
        // The sheet answers on the main thread; wait off it. No answer (the
        // sheet couldn't show) counts as Cancel.
        let stop = tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(false))
            .await
            .unwrap_or(false);
        if stop {
            queue.remove(&app, &ids, true);
        }
        Ok(stop)
    }

    #[tauri::command]
    fn move_item(app: AppHandle, queue: Q, id: u64, before: Option<u64>) {
        queue.move_item(&app, id, before);
    }

    #[tauri::command]
    fn retry_item(app: AppHandle, queue: Q, id: u64) {
        queue.retry(&app, id);
        queue.start_if_automatic(&app);
    }

    #[tauri::command]
    fn cancel_item(app: AppHandle, queue: Q, id: u64) {
        queue.cancel(&app, id);
    }

    #[tauri::command]
    fn requeue_item(app: AppHandle, queue: Q, id: u64) {
        queue.requeue(&app, id);
    }

    #[tauri::command]
    fn redo_item(app: AppHandle, queue: Q, id: u64) {
        queue.redo(&app, id);
        queue.start_if_automatic(&app);
    }

    #[tauri::command]
    fn clean_up(app: AppHandle, queue: Q) {
        queue.clean_up(&app);
    }

    #[tauri::command]
    fn start_queue(app: AppHandle, queue: Q) {
        queue.start(&app);
    }

    #[tauri::command]
    fn pause_queue(app: AppHandle, queue: Q) {
        queue.pause(&app);
    }

    #[tauri::command]
    fn resume_queue(app: AppHandle, queue: Q) {
        queue.resume(&app);
    }

    #[tauri::command]
    fn set_settings(app: AppHandle, queue: Q, settings: Settings) {
        queue.set_settings(&app, settings);
    }

    #[tauri::command]
    fn reset_settings(app: AppHandle, queue: Q) {
        let allowed = notify::permission() == notify::Permission::Allowed;
        queue.set_settings(&app, Settings::defaults(allowed));
    }

    /// Opens Tamp's page in System Settings > Notifications.
    #[tauri::command]
    fn open_notification_settings(app: AppHandle) {
        let _ = app.opener().open_url(
            "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=com.joshuabaker.tamp",
            None::<&str>,
        );
    }

    #[tauri::command]
    fn open_settings(app: AppHandle) {
        show_settings(&app);
    }

    /// Opens the video (the new file once it's done) in its default app.
    #[tauri::command]
    fn open_item(app: AppHandle, queue: Q, id: u64) -> Result<(), String> {
        let path = queue.playable_path(id).ok_or("No such item.")?;
        app.opener()
            .open_path(path.to_string_lossy(), None::<&str>)
            .map_err(|e| e.to_string())
    }

    /// Opens these videos in their default apps: the originals, or the
    /// compressed files of those that are done.
    #[tauri::command]
    fn open_items(app: AppHandle, queue: Q, ids: Vec<u64>, compressed: bool) {
        for path in queue.paths(&ids, compressed) {
            let _ = app.opener().open_path(path.to_string_lossy(), None::<&str>);
        }
    }

    /// Shows these videos in Finder: the originals, or the compressed files
    /// of those that are done.
    #[tauri::command]
    fn reveal_items(app: AppHandle, queue: Q, ids: Vec<u64>, compressed: bool) {
        let paths = queue.paths(&ids, compressed);
        let _ = macos::on_main(&app, move |_| macos::reveal(&paths));
    }

    /// A Settings dropdown's menu, as a native pop-up menu over its button.
    /// Returns the chosen option's index, or nothing when it's dismissed.
    #[tauri::command]
    async fn choose_option(
        window: tauri::WebviewWindow,
        options: Vec<macos::MenuOption>,
        selected: Option<usize>,
        x: f64,
        y: f64,
        width: f64,
    ) -> Option<usize> {
        let app = window.app_handle().clone();
        macos::on_main(&app, move |mtm| {
            let ptr = window.ns_window().ok()?;
            // SAFETY: Tauri's NSWindow pointer, used on the main thread.
            let ns_window: &objc2_app_kit::NSWindow = unsafe { &*(ptr as *const _) };
            macos::pop_up_menu(mtm, ns_window, &options, selected, x, y, width)
        })
        .flatten()
    }

    fn choose_and_add(app: &AppHandle, queue: Arc<Queue>) {
        // Not while "Include subfolders?" is waiting for an answer.
        if queue.asking() {
            return;
        }
        let handle = app.clone();
        std::thread::spawn(move || {
            let paths = macos::on_main(&handle, macos::choose_files).unwrap_or_default();
            if !paths.is_empty() {
                queue.add_paths(&handle, paths);
            }
        });
    }

    /// The one Settings window, opened by ⌘, or the gear.
    /// Builds the Settings window, hidden, while the main window loads. Its
    /// page renders in the background, so showing it later is instant.
    fn create_settings(app: &AppHandle) {
        let built = WebviewWindowBuilder::new(
            app,
            "settings",
            WebviewUrl::App("index.html?window=settings".into()),
        )
        .title("Tamp Settings")
        .inner_size(600.0, 690.0)
        .min_inner_size(420.0, 420.0)
        .title_bar_style(TitleBarStyle::Overlay)
        .hidden_title(true)
        .minimizable(false)
        .zoom_hotkeys_enabled(true)
        .visible(false)
        .build();
        if let Ok(window) = built {
            macos::use_toolbar_layout(&window);
        }
    }

    /// Shows Settings 64 points down and right of the main window's top-left.
    fn show_settings(app: &AppHandle) {
        if app.get_webview_window("settings").is_none() {
            create_settings(app);
        }
        let Some(window) = app.get_webview_window("settings") else {
            return;
        };
        if !window.is_visible().unwrap_or(false)
            && let Some(main) = app.get_webview_window("main")
            && let (Ok(position), Ok(scale)) = (main.outer_position(), main.scale_factor())
        {
            let position = position.to_logical::<f64>(scale);
            let _ = window.set_position(tauri::LogicalPosition::new(
                position.x + 64.0,
                position.y + 64.0,
            ));
        }
        let _ = window.show();
        let _ = window.set_focus();
    }

    /// Windows start hidden and the page shows them once it has painted. In
    /// case that never happens, show them after a second anyway.
    fn show_soon(window: tauri::WebviewWindow) {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if !window.is_visible().unwrap_or(true) {
                let _ = window.show();
            }
        });
    }

    /// Videos opened with Tamp before the queue exists, added once it does.
    #[derive(Default)]
    struct OpenedEarly(Mutex<Vec<PathBuf>>);

    /// Edit > Select All: in Settings it does what Select All normally does
    /// (selects a field's text); anywhere else it selects every video.
    fn select_all(app: &AppHandle) {
        let settings = app.get_webview_window("settings");
        if settings.is_some_and(|w| w.is_focused().unwrap_or(false)) {
            macos::on_main(app, macos::select_all);
        } else {
            let _ = app.emit_to("main", "select-all", ());
        }
    }

    fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
        let sep = || PredefinedMenuItem::separator(app);
        let app_menu = Submenu::with_items(
            app,
            "Tamp",
            true,
            &[
                &PredefinedMenuItem::about(app, Some("About Tamp"), None)?,
                &sep()?,
                &MenuItem::with_id(app, "settings", "Settings…", true, Some("CmdOrCtrl+,"))?,
                &sep()?,
                &PredefinedMenuItem::services(app, None)?,
                &sep()?,
                &PredefinedMenuItem::hide(app, Some("Hide Tamp"))?,
                &PredefinedMenuItem::hide_others(app, None)?,
                &PredefinedMenuItem::show_all(app, None)?,
                &sep()?,
                &PredefinedMenuItem::quit(app, Some("Quit Tamp"))?,
            ],
        )?;
        let file = Submenu::with_items(
            app,
            "File",
            true,
            &[
                &MenuItem::with_id(app, "add", "Add videos…", true, Some("CmdOrCtrl+O"))?,
                // Enabled by the queue once there's something to clear.
                &MenuItem::with_id(
                    app,
                    "clean-up",
                    "Clean up",
                    false,
                    Some("CmdOrCtrl+Shift+Backspace"),
                )?,
                &sep()?,
                &PredefinedMenuItem::close_window(app, None)?,
            ],
        )?;
        let edit = Submenu::with_items(
            app,
            "Edit",
            true,
            &[
                &PredefinedMenuItem::undo(app, None)?,
                &PredefinedMenuItem::redo(app, None)?,
                &sep()?,
                &PredefinedMenuItem::cut(app, None)?,
                &PredefinedMenuItem::copy(app, None)?,
                &PredefinedMenuItem::paste(app, None)?,
                // Selects every video in the main window, and the text in a
                // Settings field.
                &MenuItem::with_id(app, "select-all", "Select All", true, Some("CmdOrCtrl+A"))?,
            ],
        )?;
        let window = Submenu::with_items(
            app,
            "Window",
            true,
            &[
                &PredefinedMenuItem::minimize(app, None)?,
                &PredefinedMenuItem::maximize(app, Some("Zoom"))?,
            ],
        )?;
        // Only builds with the updater key can update, so only they offer it.
        if updates::configured(app) {
            app_menu.insert(
                &MenuItem::with_id(
                    app,
                    "check-updates",
                    "Check for updates…",
                    true,
                    None::<&str>,
                )?,
                1,
            )?;
        }
        Menu::with_items(app, &[&app_menu, &file, &edit, &window])
    }

    pub fn run() {
        let app = tauri::Builder::default()
            .plugin(tauri_plugin_opener::init())
            .plugin(tauri_plugin_drag::init())
            .plugin(tauri_plugin_notification::init())
            .plugin(tauri_plugin_updater::Builder::new().build())
            .manage(OpenedEarly::default())
            .menu(menu)
            .on_menu_event(|app, event| match event.id().as_ref() {
                "settings" => show_settings(app),
                "add" => choose_and_add(app, Arc::clone(&app.state::<Arc<Queue>>())),
                "clean-up" => app.state::<Arc<Queue>>().clean_up(app),
                "select-all" => select_all(app),
                "check-updates" => {
                    if let Some(main) = app.get_webview_window("main") {
                        let _ = main.set_focus();
                    }
                    updates::check(app, true);
                }
                _ => {}
            })
            .setup(|app| {
                let config = app.path().app_config_dir()?;
                let cache = app.path().app_cache_dir()?;
                let _ = std::fs::remove_dir_all(cache.join("work"));
                let _ = std::fs::remove_dir_all(cache.join("thumbnails"));
                let settings_file = config.join("settings.json");
                let shared = Arc::new(Shared {
                    tools: Tools::locate().map_err(|e| e.to_string()),
                    encode: Mutex::new(()),
                    rates: Mutex::new(None),
                    settings_file: settings_file.clone(),
                    cache_dir: cache,
                    log_file: app.path().app_log_dir()?.join("failures.log"),
                });
                let first_launch = !settings_file.exists();
                let queue = Queue::new("main", Settings::load(&settings_file), shared);
                app.manage(Arc::new(queue));
                // Videos opened with Tamp while it was launching.
                let early = std::mem::take(&mut *app.state::<OpenedEarly>().0.lock().unwrap());
                if !early.is_empty() {
                    let queue = Arc::clone(&app.state::<Arc<Queue>>());
                    let handle = app.handle().clone();
                    std::thread::spawn(move || queue.add_paths(&handle, early));
                }
                if let Some(main) = app.get_webview_window("main") {
                    macos::use_toolbar_layout(&main);
                    show_soon(main);
                }
                create_settings(app.handle());
                app.manage(Updates::default());
                updates::start_daily_checks(app.handle(), |app| {
                    app.state::<Arc<Queue>>().settings().check_updates
                });
                // Read the notification permission without asking. On first
                // launch, "Notify when done" starts on only if it's allowed.
                let handle = app.handle().clone();
                notify::refresh(move |permission| {
                    let queue = handle.state::<Arc<Queue>>();
                    if first_launch && permission == notify::Permission::Allowed {
                        queue.set_settings(&handle, Settings::defaults(true));
                    } else {
                        queue.emit(&handle);
                    }
                });
                Ok(())
            })
            .on_window_event(|window, event| match event {
                // Settings hides rather than closes, so it reopens instantly.
                WindowEvent::CloseRequested { api, .. } if window.label() == "settings" => {
                    api.prevent_close();
                    let _ = window.hide();
                }
                // Closing the main window quits, Settings included.
                WindowEvent::Destroyed if window.label() == "main" => {
                    window.app_handle().exit(0);
                }
                // Entering or leaving full screen resizes the window.
                WindowEvent::Resized(_) => macos::sync_toolbar_with_full_screen(window),
                // Notifications may have been switched on or off in System
                // Settings while Tamp was in the background.
                WindowEvent::Focused(true) => {
                    let app = window.app_handle().clone();
                    notify::refresh(move |_| app.state::<Arc<Queue>>().emit(&app));
                }
                _ => {}
            })
            .invoke_handler(tauri::generate_handler![
                get_state,
                add_paths,
                choose_files,
                remove_items,
                move_item,
                retry_item,
                redo_item,
                cancel_item,
                requeue_item,
                clean_up,
                start_queue,
                pause_queue,
                resume_queue,
                set_settings,
                reset_settings,
                open_settings,
                open_notification_settings,
                open_item,
                open_items,
                reveal_items,
                choose_option,
            ])
            .build(tauri::generate_context!())
            .expect("error while building tauri application");

        app.run(|app, event| match event {
            RunEvent::Exit => app.state::<Arc<Queue>>().shutdown(),
            // Videos and folders dropped on the Dock icon or opened with Tamp
            // from Finder: added like a drop on the window.
            RunEvent::Opened { urls } => {
                let paths: Vec<PathBuf> = urls
                    .iter()
                    .filter_map(|url| url.to_file_path().ok())
                    .collect();
                if paths.is_empty() {
                    return;
                }
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.unminimize();
                    let _ = main.set_focus();
                }
                // Opening videos with Tamp while it isn't running delivers
                // them before setup has made the queue: keep them until then.
                let Some(queue) = app.try_state::<Arc<Queue>>() else {
                    app.state::<OpenedEarly>().0.lock().unwrap().extend(paths);
                    return;
                };
                let queue = Arc::clone(&queue);
                let handle = app.clone();
                std::thread::spawn(move || queue.add_paths(&handle, paths));
            }
            _ => {}
        });
    }
}
