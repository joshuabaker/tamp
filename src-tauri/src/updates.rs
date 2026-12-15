//! Updates through Tauri's updater: check GitHub Releases for a newer signed
//! build, download it quietly, then ask in a standard macOS alert on the
//! main window to install and relaunch. The front end isn't involved.

use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::macos;

enum State {
    Idle,
    /// Checking, then downloading. `manual` checks answer even when there's
    /// nothing new.
    Busy {
        manual: bool,
    },
    /// Downloaded and verified, waiting for the person. `asked` is false
    /// when an automatic check found it while videos were compressing.
    Ready {
        update: Box<Update>,
        bytes: Vec<u8>,
        asked: bool,
    },
    /// "Install When Done": installs once the queue finishes.
    WaitingForQueue {
        update: Box<Update>,
        bytes: Vec<u8>,
    },
}

pub struct Updates(Mutex<State>);

impl Default for Updates {
    fn default() -> Self {
        Updates(Mutex::new(State::Idle))
    }
}

/// Updates are configured only once the updater's public key is in
/// tauri.conf.json. Without it the menu item is hidden and nothing checks.
pub fn configured<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

fn queue_running<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<std::sync::Arc<crate::queue::Queue>>()
        .snapshot()
        .running
}

fn alert<R: Runtime>(
    app: &AppHandle<R>,
    title: &str,
    info: &str,
    buttons: &[&str],
    done: impl FnOnce(usize) + Send + 'static,
) {
    if let Some(main) = app.get_webview_window("main") {
        macos::alert(
            &main,
            title.into(),
            info.into(),
            buttons.iter().map(|b| b.to_string()).collect(),
            None,
            move |button, _| done(button),
        );
    }
}

/// Looks for a newer version and downloads it. Manual checks also say when
/// there's nothing new or the check failed; automatic ones stay quiet.
pub fn check<R: Runtime>(app: &AppHandle<R>, manual: bool) {
    if !configured(app) {
        return;
    }
    let updates = app.state::<Updates>();
    {
        let mut state = updates.0.lock().unwrap();
        match &mut *state {
            State::Idle => *state = State::Busy { manual },
            State::Busy { manual: m } => {
                *m |= manual;
                return;
            }
            State::Ready { .. } => {
                if manual {
                    drop(state);
                    ask(app);
                }
                return;
            }
            State::WaitingForQueue { update, .. } => {
                if manual {
                    let version = update.version.clone();
                    drop(state);
                    alert(
                        app,
                        &format!("Tamp {version} will install when done"),
                        "It installs and relaunches once the videos in the queue have finished.",
                        &["OK"],
                        |_| {},
                    );
                }
                return;
            }
        }
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = async {
            let update = app.updater()?.check().await?;
            match update {
                Some(update) => {
                    let bytes = update.download(|_, _| {}, || {}).await?;
                    Ok(Some((update, bytes)))
                }
                None => Ok(None),
            }
        }
        .await;
        let updates = app.state::<Updates>();
        let mut state = updates.0.lock().unwrap();
        let manual = matches!(*state, State::Busy { manual: true });
        match result {
            Ok(Some((update, bytes))) => {
                *state = State::Ready {
                    update: Box::new(update),
                    bytes,
                    asked: false,
                };
                drop(state);
                // Automatic checks never interrupt a running queue.
                if manual || !queue_running(&app) {
                    ask(&app);
                }
            }
            // No release published yet counts as nothing new.
            Ok(None) | Err(tauri_plugin_updater::Error::ReleaseNotFound) => {
                *state = State::Idle;
                drop(state);
                if manual {
                    let version = app.package_info().version.to_string();
                    alert(
                        &app,
                        "You’re up to date",
                        &format!("Tamp {version} is the latest version."),
                        &["OK"],
                        |_| {},
                    );
                }
            }
            Err(_) => {
                *state = State::Idle;
                drop(state);
                if manual {
                    alert(
                        &app,
                        "Couldn’t check for updates",
                        "Check your internet connection and try again.",
                        &["OK"],
                        |_| {},
                    );
                }
            }
        }
    });
}

/// Asks to install the downloaded update.
fn ask<R: Runtime>(app: &AppHandle<R>) {
    let (version, notes) = {
        let updates = app.state::<Updates>();
        let mut state = updates.0.lock().unwrap();
        let State::Ready { update, asked, .. } = &mut *state else {
            return;
        };
        *asked = true;
        (
            update.version.clone(),
            update.body.clone().unwrap_or_default(),
        )
    };
    let current = app.package_info().version.to_string();
    let mut info = format!("You have {current}.");
    if !notes.trim().is_empty() {
        info.push_str("\n\n");
        info.push_str(notes.trim());
    }
    let running = queue_running(app);
    let install = if running {
        "Install When Done"
    } else {
        "Install and Relaunch"
    };
    let handle = app.clone();
    alert(
        app,
        &format!("Tamp {version} is ready to install"),
        &info,
        &[install, "Later"],
        move |button| {
            if button == 0 {
                install_now_or_later(&handle);
            }
        },
    );
}

fn install_now_or_later<R: Runtime>(app: &AppHandle<R>) {
    let updates = app.state::<Updates>();
    let mut state = updates.0.lock().unwrap();
    let State::Ready { .. } = &*state else {
        return;
    };
    let State::Ready { update, bytes, .. } = std::mem::replace(&mut *state, State::Idle) else {
        unreachable!()
    };
    if queue_running(app) {
        *state = State::WaitingForQueue { update, bytes };
        return;
    }
    drop(state);
    install(app, *update, bytes);
}

fn install<R: Runtime>(app: &AppHandle<R>, update: Update, bytes: Vec<u8>) {
    match update.install(&bytes) {
        Ok(()) => app.restart(),
        Err(_) => alert(
            app,
            "Couldn’t install the update",
            "Try again later from Tamp > Check for updates….",
            &["OK"],
            |_| {},
        ),
    }
}

/// Called when the queue finishes: installs an update that was waiting for
/// it, or asks about one found while it was running.
pub fn after_queue<R: Runtime>(app: &AppHandle<R>) {
    // A new run may already have started (Start pressed, or a video added
    // with "Start automatically" on); installing would cut it off.
    if queue_running(app) {
        return;
    }
    let updates = app.state::<Updates>();
    let mut state = updates.0.lock().unwrap();
    match &*state {
        State::WaitingForQueue { .. } => {
            let State::WaitingForQueue { update, bytes } =
                std::mem::replace(&mut *state, State::Idle)
            else {
                unreachable!()
            };
            drop(state);
            install(app, *update, bytes);
        }
        State::Ready { asked: false, .. } => {
            drop(state);
            ask(app);
        }
        _ => {}
    }
}

/// Checks a few seconds after launch and then once a day, while "Check for
/// updates" is on.
pub fn start_daily_checks<R: Runtime>(
    app: &AppHandle<R>,
    enabled: impl Fn(&AppHandle<R>) -> bool + Send + 'static,
) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(5));
        loop {
            if enabled(&app) {
                check(&app, false);
            }
            std::thread::sleep(Duration::from_secs(24 * 60 * 60));
        }
    });
}
