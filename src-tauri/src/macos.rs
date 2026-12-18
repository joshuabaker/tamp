//! Native macOS pieces Tauri doesn't provide: the open panel that accepts
//! files and folders, moving to the Trash, package detection and the
//! toolbar layout that places the traffic lights, alert sheets, and Select
//! All for text fields.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSApplication, NSColor, NSControlStateValueOn, NSFont,
    NSFontAttributeName, NSForegroundColorAttributeName, NSMenu, NSMenuItem, NSModalResponse,
    NSModalResponseOK, NSOpenPanel, NSTitlebarSeparatorStyle, NSToolbar, NSWindow,
    NSWindowToolbarStyle, NSWorkspace,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSDictionary, NSFileManager, NSMutableAttributedString, NSPoint,
    NSSize, NSString, NSURL,
};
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
    // Adding a toolbar makes AppKit grow the window to keep its content
    // height; the page already runs under the title bar, so keep the size
    // set in tauri.conf.json for the whole window. The minimum is set here
    // too (tauri.conf.json only has minWidth): AppKit keeps a window with a
    // toolbar 8pt taller than its minSize, so 412 gives a 420 minimum.
    let frame = ns_window.frame();
    let toolbar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), &NSString::from_str("tamp"));
    ns_window.setToolbar(Some(&toolbar));
    ns_window.setToolbarStyle(NSWindowToolbarStyle::UnifiedCompact);
    ns_window.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
    ns_window.setContentMinSize(NSSize::new(0.0, 0.0));
    ns_window.setMinSize(NSSize::new(MIN_WINDOW, MIN_WINDOW - TOOLBAR_SLACK));
    ns_window.setFrame_display(frame, true);
}

/// The smallest a window can be, both ways.
const MIN_WINDOW: f64 = 420.0;
/// How much taller than its minSize AppKit keeps a window with a toolbar
/// (measured on macOS 26).
const TOOLBAR_SLACK: f64 = 8.0;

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

define_class!(
    /// Remembers which item of a pop-up menu was chosen (its tag).
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TampMenuChoice"]
    #[ivars = Cell<isize>]
    struct MenuChoice;

    impl MenuChoice {
        #[unsafe(method(choose:))]
        fn choose(&self, sender: &NSMenuItem) {
            self.ivars().set(sender.tag());
        }
    }
);

impl MenuChoice {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Cell::new(-1));
        unsafe { msg_send![super(this), init] }
    }
}

/// One choice in a pop-up menu: a title and muted help text under it.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct MenuOption {
    pub title: String,
    pub subtitle: Option<String>,
}

/// The title with its help text as a second, smaller, muted line, for macOS
/// before 14.4, whose menu items have no subtitle.
fn two_line_title(title: &str, subtitle: &str) -> Retained<NSAttributedString> {
    let text = NSMutableAttributedString::new();
    let line = |s: &str, font: Retained<NSFont>, color: Retained<NSColor>| {
        let keys: [&objc2_foundation::NSAttributedStringKey; 2] =
            unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
        let values: [&AnyObject; 2] = [&font, &color];
        let attrs = NSDictionary::from_slices(&keys, &values);
        unsafe {
            NSAttributedString::initWithString_attributes(
                NSAttributedString::alloc(),
                &NSString::from_str(s),
                Some(&attrs),
            )
        }
    };
    text.appendAttributedString(&line(
        title,
        NSFont::menuFontOfSize(0.0),
        NSColor::labelColor(),
    ));
    text.appendAttributedString(&line(
        &format!("\n{subtitle}"),
        NSFont::menuFontOfSize(11.0),
        NSColor::secondaryLabelColor(),
    ));
    Retained::into_super(text)
}

/// Shows a native pop-up menu of `options` over a dropdown button, like a
/// macOS pop-up button: the selected option sits over the button, at `x`, `y`
/// (the button's top-left, in the window's points from its top-left), and the
/// menu is at least `width` wide. Returns the chosen option's index. Must
/// run on the main thread; blocks until the menu closes.
pub fn pop_up_menu(
    mtm: MainThreadMarker,
    ns_window: &NSWindow,
    options: &[MenuOption],
    selected: Option<usize>,
    x: f64,
    y: f64,
    width: f64,
) -> Option<usize> {
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    menu.setMinimumWidth(width);
    let choice = MenuChoice::new(mtm);
    let has_subtitles = unsafe {
        let item = NSMenuItem::new(mtm);
        msg_send![&item, respondsToSelector: sel!(setSubtitle:)]
    };
    let mut positioning = None;
    for (i, option) in options.iter().enumerate() {
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str(&option.title),
                Some(sel!(choose:)),
                &NSString::new(),
            )
        };
        unsafe { item.setTarget(Some(&choice)) };
        item.setTag(i as isize);
        if let Some(sub) = option.subtitle.as_deref().filter(|s| !s.is_empty()) {
            if has_subtitles {
                item.setSubtitle(Some(&NSString::from_str(sub)));
            } else {
                item.setAttributedTitle(Some(&two_line_title(&option.title, sub)));
            }
        }
        if selected == Some(i) {
            item.setState(NSControlStateValueOn);
            positioning = Some(item.clone());
        }
        menu.addItem(&item);
    }
    let view = ns_window.contentView()?;
    let height = view.frame().size.height;
    // The content view's origin is at the bottom; the page's is at the top.
    let at =
        ns_window.convertPointToScreen(view.convertPoint_toView(NSPoint::new(x, height - y), None));
    menu.popUpMenuPositioningItem_atLocation_inView(positioning.as_deref(), at, None);
    usize::try_from(choice.ivars().get()).ok()
}
