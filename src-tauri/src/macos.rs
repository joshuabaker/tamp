//! Native macOS pieces Tauri doesn't provide: the open panel that accepts
//! files and folders, moving to the Trash, package detection and the
//! toolbar layout that places the traffic lights, alert sheets, and Select
//! All for text fields.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSApplication, NSControlStateValueOn, NSModalResponse,
    NSModalResponseOK, NSOpenPanel, NSTitlebarSeparatorStyle, NSToolbar, NSWindow,
    NSWindowToolbarStyle, NSWorkspace,
};
use objc2_foundation::{NSArray, NSFileManager, NSString, NSURL};
use tauri::{AppHandle, Runtime};

use crate::error::{Error, Result};

/// Runs `f` on the main thread and waits for its result. Runs it inline when
/// already on the main thread.
pub fn on_main<R: Runtime, T: Send + 'static>(
    app: &AppHandle<R>,
    f: impl FnOnce(MainThreadMarker) -> T + Send + 'static,
) -> Option<T> {
    if let Some(mtm) = MainThreadMarker::new() {
        return Some(f(mtm));
    }
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        let mtm = MainThreadMarker::new().expect("on the main thread");
        let _ = tx.send(f(mtm));
    })
    .ok()?;
    rx.recv().ok()
}

/// Sends Select All to whatever has keyboard focus, as Edit > Select All
/// normally does: in a text field it selects the text.
pub fn select_all(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: `selectAll:` is a standard responder action, and a nil target
    // and sender send it along the responder chain.
    unsafe {
        app.sendAction_to_from(objc2::sel!(selectAll:), None, None);
    }
}

/// Shows an open panel that accepts videos and folders.
pub fn choose_files(mtm: MainThreadMarker) -> Vec<PathBuf> {
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(true);
    panel.setAllowsMultipleSelection(true);
    panel.setTitle(Some(&NSString::from_str("Add videos")));
    panel.setPrompt(Some(&NSString::from_str("Add")));
    panel.setMessage(Some(&NSString::from_str(
        "Choose MP4, MOV or M4V videos, or folders that contain them.",
    )));
    if panel.runModal() != NSModalResponseOK {
        return Vec::new();
    }
    panel
        .URLs()
        .iter()
        .filter_map(|url| url_path(&url))
        .collect()
}

fn url_path(url: &Retained<NSURL>) -> Option<PathBuf> {
    url.path().map(|p| PathBuf::from(p.to_string()))
}

/// Moves `path` to the Trash.
pub fn trash(path: &Path) -> Result<()> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|e| Error::Trash(e.localizedDescription().to_string()))
}

/// Tells Finder a file has appeared or changed, so an open window shows it.
/// Finder can miss a hidden in-progress file being renamed to its final name.
pub fn note_changed(path: &Path) {
    let workspace = NSWorkspace::sharedWorkspace();
    workspace.noteFileSystemChanged_(&NSString::from_str(&path.to_string_lossy()));
    if let Some(folder) = path.parent() {
        workspace.noteFileSystemChanged_(&NSString::from_str(&folder.to_string_lossy()));
    }
}

/// Opens Finder with these files selected (one window per folder).
pub fn reveal(paths: &[PathBuf]) {
    let urls: Vec<Retained<NSURL>> = paths
        .iter()
        .map(|p| NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy())))
        .collect();
    if urls.is_empty() {
        return;
    }
    NSWorkspace::sharedWorkspace()
        .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&urls));
}

/// Whether macOS treats `path` as a package (Photos library, app, …).
pub fn is_package(path: &Path) -> bool {
    NSWorkspace::sharedWorkspace().isFilePackageAtPath(&NSString::from_str(&path.to_string_lossy()))
}

/// Gives the window an empty unified-compact toolbar, so macOS places the
/// traffic lights where it does for a window with a toolbar: lower and
/// further in than a plain title bar. Must run on the main thread.
pub fn use_toolbar_layout<R: Runtime>(window: &tauri::WebviewWindow<R>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Ok(ptr) = window.ns_window() else {
        return;
    };
    // SAFETY: Tauri returns the window's live NSWindow, used here on the
    // main thread while the window exists.
    let ns_window: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
    let toolbar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), &NSString::from_str("tamp"));
    ns_window.setToolbar(Some(&toolbar));
    ns_window.setToolbarStyle(NSWindowToolbarStyle::UnifiedCompact);
    ns_window.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
}

/// In full screen macOS keeps a window's toolbar showing across the top,
/// covering the title Tamp draws there. Hide the toolbar in full screen and
/// bring it back afterwards. Call when the window resizes.
pub fn sync_toolbar_with_full_screen<R: Runtime>(window: &tauri::Window<R>) {
    if MainThreadMarker::new().is_none() {
        return;
    }
    let Ok(ptr) = window.ns_window() else {
        return;
    };
    // SAFETY: as in use_toolbar_layout.
    let ns_window: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
    let full_screen = window.is_fullscreen().unwrap_or(false);
    if let Some(toolbar) = ns_window.toolbar()
        && toolbar.isVisible() == full_screen
    {
        toolbar.setVisible(!full_screen);
    }
}

/// Shows a standard macOS alert as a sheet on `window`, then calls `done`
/// with the index of the button chosen (0 is the first, default button) and
/// whether the optional checkbox was ticked. A button titled "Cancel" also
/// answers Escape. Does nothing if the window already has a sheet.
pub fn alert<R: Runtime>(
    window: &tauri::WebviewWindow<R>,
    title: String,
    info: String,
    buttons: Vec<String>,
    checkbox: Option<String>,
    done: impl FnOnce(usize, bool) + Send + 'static,
) {
    let window = window.clone();
    let _ = window.clone().run_on_main_thread(move || {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Ok(ptr) = window.ns_window() else {
            return;
        };
        // SAFETY: Tauri gives the window's NSWindow, alive while `window` is.
        let ns_window: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
        if ns_window.attachedSheet().is_some() {
            return;
        }
        let _ = window.unminimize();
        let _ = window.show();
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(&title));
        alert.setInformativeText(&NSString::from_str(&info));
        for button in &buttons {
            alert.addButtonWithTitle(&NSString::from_str(button));
        }
        let check = checkbox.and_then(|label| {
            alert.setShowsSuppressionButton(true);
            let button = alert.suppressionButton()?;
            button.setTitle(&NSString::from_str(&label));
            Some(button)
        });
        let done = std::sync::Mutex::new(Some(done));
        let handler = block2::RcBlock::new(move |response: NSModalResponse| {
            let index = (response - NSAlertFirstButtonReturn).max(0) as usize;
            let checked = check
                .as_ref()
                .is_some_and(|b| b.state() == NSControlStateValueOn);
            if let Some(done) = done.lock().unwrap().take() {
                done(index, checked);
            }
        });
        alert.beginSheetModalForWindow_completionHandler(ns_window, Some(&handler));
    });
}
