//! The queue: its items, the app-wide settings, and the worker that
//! compresses one file at a time. The main window and the Settings window
//! both mirror the snapshot this module emits.

use serde::Serialize;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::pipeline::{self, Context, Outcome, Rates, Reporter, SkipReason, Stage};
use crate::probe::{self, MediaInfo};
use crate::search::Estimate;
use crate::settings::{FolderHandling, Resolved, Settings};
use crate::timing::{self, PixelRates};
use crate::tools::{Job, Tools};
use crate::{macos, scan};

/// Tools, paths and measurements the queue works with.
pub struct Shared {
    pub tools: Result<Tools, String>,
    /// Held while a file is being compressed.
    pub encode: Mutex<()>,
    /// Speeds measured on this Mac, for "Should take about…".
    pub rates: Mutex<Option<PixelRates>>,
    /// Where the last-used settings are saved for the next launch.
    pub settings_file: PathBuf,
    pub cache_dir: PathBuf,
    /// Full details of failures (the tooltip only shows a plain sentence).
    pub log_file: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Waiting,
    Compressing,
    Done,
    Skipped,
    Failed,
    /// Taken out of the queue by the person; "Add to queue" puts it back.
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: u64,
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub status: Status,
    pub stage: Option<Stage>,
    /// Progress through the current stage, 0–1.
    pub progress: f64,
    /// The current search step and the most there can be.
    pub attempt: Option<(usize, usize)>,
    /// Seconds left while compressing, or the whole job while waiting.
    pub eta_seconds: Option<f64>,
    pub info: Option<MediaInfo>,
    pub thumbnail: Option<PathBuf>,
    pub estimate: Option<Estimate>,
    pub outcome: Option<Outcome>,
    pub notes: Vec<String>,
    pub error: Option<String>,
    /// Done, its original is still there, and the settings have changed since
    /// it ran. Worked out for each snapshot.
    pub can_redo: bool,
    /// The settings it last ran with.
    #[serde(skip)]
    ran_with: Option<Resolved>,
    /// While a Redo waits: the earlier output, which the new file replaces.
    #[serde(skip)]
    redo_of: Option<PathBuf>,
}

impl Item {
    fn new(id: u64, path: PathBuf) -> Item {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Item {
            id,
            path,
            name,
            size,
            status: Status::Waiting,
            stage: None,
            progress: 0.0,
            attempt: None,
            eta_seconds: None,
            info: None,
            thumbnail: None,
            estimate: None,
            outcome: None,
            notes: Vec::new(),
            error: None,
            can_redo: false,
            ran_with: None,
            redo_of: None,
        }
    }
}

/// The "Include subfolders?" question being asked. The alert is native; the
/// window only uses this to ignore drops and keys meanwhile.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderPrompt {
    pub folder: String,
    /// Folders still to ask about, including this one.
    pub remaining: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptChoice {
    IncludeSubfolders,
    ThisFolderOnly,
    Cancel,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Rises with every snapshot. Several threads emit, so they can arrive
    /// out of order; the window ignores any older than the one it shows.
    pub seq: u64,
    pub items: Vec<Item>,
    pub settings: Settings,
    pub running: bool,
    pub paused: bool,
    pub scanning: bool,
    pub prompt: Option<FolderPrompt>,
    /// Why compressing can't work in this build, if it can't.
    pub tools_error: Option<String>,
    /// Whether macOS lets Tamp show notifications.
    pub notifications: crate::notify::Permission,
}

/// Files and folders waiting on the "Include subfolders?" answers.
#[derive(Default)]
struct PendingAdd {
    files: Vec<PathBuf>,
    /// Folders with their answer: true to include subfolders.
    decided: Vec<(PathBuf, bool)>,
    ask: VecDeque<PathBuf>,
}

#[derive(Default)]
struct State {
    items: Vec<Item>,
    next_id: u64,
    running: bool,
    paused: bool,
    scanning: u32,
    worker_active: bool,
    closed: bool,
    caffeinate: Option<Child>,
    pending: Option<PendingAdd>,
    run_done: u32,
    run_saved: u64,
    /// Numbers snapshots; see Snapshot::seq.
    seq: u64,
    /// Videos this run finished one way or another (not cancelled).
    run_finished: u32,
}

pub struct Queue {
    label: String,
    shared: Arc<Shared>,
    state: Mutex<State>,
    settings: Mutex<Settings>,
    wake: Condvar,
    job: Job,
    last_emit: Mutex<Instant>,
    /// The compressing video being cancelled from the menu, if any.
    cancel_id: Mutex<Option<u64>>,
    /// Whether the Add videos… menu item was last set to disabled.
    menu_asking: std::sync::atomic::AtomicBool,
    /// Whether the Clean up menu item was last set to enabled.
    menu_cleanable: std::sync::atomic::AtomicBool,
}

impl Queue {
    pub fn new(label: &str, settings: Settings, shared: Arc<Shared>) -> Self {
        Queue {
            label: label.to_string(),
            shared,
            state: Mutex::new(State {
                next_id: 1,
                ..State::default()
            }),
            settings: Mutex::new(settings),
            wake: Condvar::new(),
            job: Job::default(),
            last_emit: Mutex::new(Instant::now()),
            cancel_id: Mutex::new(None),
            menu_asking: std::sync::atomic::AtomicBool::new(false),
            menu_cleanable: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let rates = *self.shared.rates.lock().unwrap();
        let mut st = self.state.lock().unwrap();
        st.seq += 1;
        let seq = st.seq;
        let mut items = st.items.clone();
        // Waiting items get a whole-job estimate once this Mac's speed is known.
        for item in items.iter_mut().filter(|i| i.status == Status::Waiting) {
            item.eta_seconds = match (rates, &item.info) {
                (Some(r), Some(info)) => Some(timing::total(
                    info.duration,
                    info.fps,
                    r.for_video(info.width, info.height),
                )),
                _ => None,
            };
        }
        let settings = self.settings.lock().unwrap().clone();
        let current = settings.resolve();
        for item in items.iter_mut() {
            item.can_redo = can_redo(item, &current);
        }
        Snapshot {
            seq,
            items,
            settings,
            running: st.running,
            paused: st.paused,
            scanning: st.scanning > 0,
            prompt: st.pending.as_ref().and_then(|p| {
                p.ask.front().map(|f| FolderPrompt {
                    folder: f
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| f.to_string_lossy().into_owned()),
                    remaining: p.ask.len(),
                })
            }),
            tools_error: self.shared.tools.as_ref().err().cloned(),
            notifications: crate::notify::permission(),
        }
    }

    /// True while "Include subfolders?" is waiting for an answer. Nothing
    /// else can be added until then.
    pub fn asking(&self) -> bool {
        self.state.lock().unwrap().pending.is_some()
    }

    pub fn emit<R: Runtime>(&self, app: &AppHandle<R>) {
        *self.last_emit.lock().unwrap() = Instant::now();
        // File > Add videos… is greyed out while the folder question waits.
        // Only touch the menu when that changes, not on every progress tick.
        let asking = self.asking();
        if self
            .menu_asking
            .swap(asking, std::sync::atomic::Ordering::SeqCst)
            != asking
            && let Some(item) = menu_item(app, "add")
        {
            let _ = item.set_enabled(!asking);
        }
        // File > Clean up is enabled only when there's something to clear.
        let cleanable = self.state.lock().unwrap().items.iter().any(|i| {
            matches!(
                i.status,
                Status::Done | Status::Skipped | Status::Failed | Status::Cancelled
            )
        });
        if self
            .menu_cleanable
            .swap(cleanable, std::sync::atomic::Ordering::SeqCst)
            != cleanable
            && let Some(item) = menu_item(app, "clean-up")
        {
            let _ = item.set_enabled(cleanable);
        }
        // To every window: the main window and Settings both show it.
        let _ = app.emit("state", self.snapshot());
    }

    /// Emits at most every 250 ms, for progress updates.
    fn emit_throttled<R: Runtime>(&self, app: &AppHandle<R>) {
        let due = self.last_emit.lock().unwrap().elapsed() > Duration::from_millis(250);
        if due {
            self.emit(app);
        }
    }

    fn with_item(&self, id: u64, f: impl FnOnce(&mut Item)) {
        let mut st = self.state.lock().unwrap();
        if let Some(item) = st.items.iter_mut().find(|i| i.id == id) {
            f(item);
        }
    }

    // Settings

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    /// Changes the app's settings and saves them. Videos already compressing
    /// or done keep the settings they started with.
    pub fn set_settings<R: Runtime>(&self, app: &AppHandle<R>, settings: Settings) {
        let mut settings = settings.clamped();
        if settings.notify && !self.settings().notify {
            use crate::notify::Permission;
            match crate::notify::permission() {
                Permission::Allowed => {}
                // macOS won't ask again; the row explains and links to
                // System Settings, and the switch stays off.
                Permission::Denied => settings.notify = false,
                // First time: show the native prompt. Declining turns it off.
                Permission::NotDetermined | Permission::Unknown => {
                    let app = app.clone();
                    crate::notify::request(move |granted| {
                        let queue = app.state::<Arc<Queue>>();
                        if granted {
                            queue.emit(&app);
                        } else {
                            let mut s = queue.settings();
                            s.notify = false;
                            queue.set_settings(&app, s);
                        }
                    });
                }
            }
        }
        let _ = settings.save(&self.shared.settings_file);
        *self.settings.lock().unwrap() = settings;
        self.emit(app);
        // Switching "Start automatically" on starts anything already waiting.
        app.state::<Arc<Queue>>().start_if_automatic(app);
    }

    // Adding and arranging items

    /// Adds files and folders. Folders with subfolders may need the
    /// "Include subfolders?" answer first; scanning waits for it.
    pub fn add_paths<R: Runtime>(self: &Arc<Self>, app: &AppHandle<R>, paths: Vec<PathBuf>) {
        if self.asking() {
            return;
        }
        let is_package = |p: &Path| macos::is_package(p);
        let handling = self.settings().subfolders;
        let mut add = PendingAdd::default();
        for path in paths {
            if path.is_dir() {
                if scan::is_hidden(&path) || scan::is_bundle(&path, &is_package) {
                    continue;
                }
                match handling {
                    FolderHandling::IncludeSubfolders => add.decided.push((path, true)),
                    FolderHandling::ThisFolderOnly => add.decided.push((path, false)),
                    // Only the top level is listed here, to see whether to ask.
                    FolderHandling::Ask if scan::has_subfolders(&path, &is_package) => {
                        add.ask.push_back(path)
                    }
                    FolderHandling::Ask => add.decided.push((path, false)),
                }
            } else {
                add.files.push(path);
            }
        }

        let ready = {
            let mut st = self.state.lock().unwrap();
            match st.pending.as_mut() {
                Some(pending) => {
                    pending.files.append(&mut add.files);
                    pending.decided.append(&mut add.decided);
                    pending.ask.append(&mut add.ask);
                    None
                }
                None if add.ask.is_empty() => Some(add),
                None => {
                    st.pending = Some(add);
                    None
                }
            }
        };
        match ready {
            Some(add) => self.scan_and_add(app, add),
            None => {
                self.emit(app);
                self.ask_about_folder(app);
            }
        }
    }

    /// Asks "Include subfolders?" about the next folder, in a standard macOS
    /// alert on the main window.
    fn ask_about_folder<R: Runtime>(self: &Arc<Self>, app: &AppHandle<R>) {
        let Some(prompt) = self.snapshot().prompt else {
            return;
        };
        let Some(main) = app.get_webview_window("main") else {
            return;
        };
        let checkbox =
            (prompt.remaining > 1).then(|| format!("Apply to all {} folders", prompt.remaining));
        let queue = Arc::clone(self);
        let handle = app.clone();
        macos::alert(
            &main,
            "Include subfolders?".into(),
            format!(
                "\u{201c}{}\u{201d} has folders inside it. Add the videos in those as well?",
                prompt.folder
            ),
            vec![
                "Include Subfolders".into(),
                "This Folder Only".into(),
                "Cancel".into(),
            ],
            checkbox,
            move |button, all| {
                let choice = match button {
                    0 => PromptChoice::IncludeSubfolders,
                    1 => PromptChoice::ThisFolderOnly,
                    _ => PromptChoice::Cancel,
                };
                queue.answer_prompt(&handle, choice, all);
            },
        );
    }

    /// Records the answer to the "Include subfolders?" prompt.
    pub fn answer_prompt<R: Runtime>(
        self: &Arc<Self>,
        app: &AppHandle<R>,
        choice: PromptChoice,
        apply_to_all: bool,
    ) {
        let ready = {
            let mut st = self.state.lock().unwrap();
            let Some(pending) = st.pending.as_mut() else {
                return;
            };
            let count = if apply_to_all { pending.ask.len() } else { 1 };
            for _ in 0..count {
                let Some(folder) = pending.ask.pop_front() else {
                    break;
                };
                match choice {
                    PromptChoice::IncludeSubfolders => pending.decided.push((folder, true)),
                    PromptChoice::ThisFolderOnly => pending.decided.push((folder, false)),
                    PromptChoice::Cancel => {}
                }
            }
            if pending.ask.is_empty() {
                st.pending.take()
            } else {
                None
            }
        };
        match ready {
            Some(add) => {
                let queue = Arc::clone(self);
                let app = app.clone();
                std::thread::spawn(move || queue.scan_and_add(&app, add));
            }
            None => {
                self.emit(app);
                self.ask_about_folder(app);
            }
        }
    }

    fn scan_and_add<R: Runtime>(self: &Arc<Self>, app: &AppHandle<R>, add: PendingAdd) {
        let is_package = |p: &Path| macos::is_package(p);
        let mut existing: HashSet<PathBuf> = self
            .state
            .lock()
            .unwrap()
            .items
            .iter()
            .map(|i| i.path.clone())
            .collect();
        let mut found = Vec::new();
        for path in add.files {
            if scan::is_candidate(&path) && existing.insert(path.clone()) {
                found.push(path);
            }
        }
        if !add.decided.is_empty() {
            self.state.lock().unwrap().scanning += 1;
            self.emit(app);
            for (folder, recursive) in add.decided {
                for v in scan::scan_folder(&folder, recursive, &existing, &is_package) {
                    existing.insert(v.clone());
                    found.push(v);
                }
            }
            self.state.lock().unwrap().scanning -= 1;
        }

        let resolved = self.settings().resolve();
        let new_ids: Vec<u64> = {
            let mut st = self.state.lock().unwrap();
            found
                .into_iter()
                .map(|path| {
                    let id = st.next_id;
                    st.next_id += 1;
                    let mut item = Item::new(id, path);
                    skip_if_output_exists(&mut item, &resolved);
                    st.items.push(item);
                    id
                })
                .collect()
        };
        self.emit(app);
        self.start_if_automatic(app);
        if !new_ids.is_empty() {
            self.wake.notify_all();
            let queue = Arc::clone(self);
            let app = app.clone();
            std::thread::spawn(move || queue.analyse(&app, new_ids));
        }
    }

    /// Reads format details and makes thumbnails for newly added items.
    fn analyse<R: Runtime>(&self, app: &AppHandle<R>, ids: Vec<u64>) {
        let Ok(tools) = &self.shared.tools else {
            return;
        };
        for id in ids {
            let path = {
                let st = self.state.lock().unwrap();
                // Still wanted when the video has already started: the run
                // reads the format details itself, but no thumbnail.
                match st.items.iter().find(|i| i.id == id) {
                    Some(item) if item.info.is_none() || item.thumbnail.is_none() => {
                        item.path.clone()
                    }
                    _ => continue,
                }
            };
            match probe::probe(tools, &path) {
                Ok(info) => {
                    let thumb = self
                        .shared
                        .cache_dir
                        .join("thumbnails")
                        .join(format!("{}-{id}.jpg", self.label));
                    let has_thumb = pipeline::thumbnail(tools, &info, &path, &thumb).is_ok();
                    self.with_item(id, |item| {
                        item.size = info.size.max(item.size);
                        if item.info.is_none() {
                            item.info = Some(info);
                        }
                        item.thumbnail = has_thumb.then_some(thumb);
                    });
                }
                Err(err) => self.with_item(id, |item| {
                    if item.status == Status::Waiting {
                        item.status = Status::Failed;
                        item.error = Some(err.user_message());
                        log_failure(&self.shared.log_file, &item.name, &err);
                    }
                }),
            }
            self.emit(app);
        }
    }

    pub fn remove<R: Runtime>(&self, app: &AppHandle<R>, ids: &[u64], stop: bool) {
        {
            let mut st = self.state.lock().unwrap();
            let compressing = st
                .items
                .iter()
                .find(|i| ids.contains(&i.id) && i.status == Status::Compressing)
                .map(|i| i.id);
            // Stopping ffmpeg and tidying up carry on in the background. Under
            // the state lock, as in cancel().
            if let (Some(id), true) = (compressing, stop) {
                *self.cancel_id.lock().unwrap() = Some(id);
                self.job.cancel();
            }
            st.items
                .retain(|i| !ids.contains(&i.id) || (i.status == Status::Compressing && !stop));
        }
        self.wake.notify_all();
        self.emit(app);
    }

    /// The name of the video among these that's compressing, if one is.
    pub fn compressing_among(&self, ids: &[u64]) -> Option<String> {
        let st = self.state.lock().unwrap();
        st.items
            .iter()
            .find(|i| ids.contains(&i.id) && i.status == Status::Compressing)
            .map(|i| i.name.clone())
    }

    /// Moves a waiting item before `before` (another waiting item), or after
    /// the last waiting item.
    pub fn move_item<R: Runtime>(&self, app: &AppHandle<R>, id: u64, before: Option<u64>) {
        reorder(&mut self.state.lock().unwrap().items, id, before);
        self.emit(app);
    }

    /// Puts a failed item back in line, where it was.
    pub fn retry<R: Runtime>(&self, app: &AppHandle<R>, id: u64) {
        self.with_item(id, |item| {
            if item.status == Status::Failed {
                item.status = Status::Waiting;
                item.error = None;
                item.notes.clear();
                item.progress = 0.0;
                item.stage = None;
                item.attempt = None;
                item.outcome = None;
            }
        });
        self.wake.notify_all();
        self.emit(app);
    }

    /// Runs a done video again with the current settings. Its new file
    /// replaces the earlier one once it has been checked.
    pub fn redo<R: Runtime>(&self, app: &AppHandle<R>, id: u64) {
        let current = self.settings().resolve();
        self.with_item(id, |item| {
            if !can_redo(item, &current) {
                return;
            }
            if let Some(Outcome::Done { output, .. }) = item.outcome.take() {
                item.redo_of = Some(output);
            }
            item.status = Status::Waiting;
            item.estimate = None;
            item.notes.clear();
            item.progress = 0.0;
            item.stage = None;
            item.attempt = None;
        });
        self.wake.notify_all();
        self.emit(app);
    }

    /// Clears every done and skipped video from the list.
    pub fn clean_up<R: Runtime>(&self, app: &AppHandle<R>) {
        self.state.lock().unwrap().items.retain(|i| {
            !matches!(
                i.status,
                Status::Done | Status::Skipped | Status::Failed | Status::Cancelled
            )
        });
        self.emit(app);
    }

    /// Cancels a waiting or compressing video. A compressing one stops at
    /// once and the queue moves on to the next.
    pub fn cancel<R: Runtime>(&self, app: &AppHandle<R>, id: u64) {
        {
            let mut st = self.state.lock().unwrap();
            let Some(item) = st.items.iter_mut().find(|i| i.id == id) else {
                return;
            };
            let compressing = match item.status {
                // Keeps redo_of, so Add to queue redoes it rather than
                // finding its earlier output and skipping.
                Status::Waiting => {
                    item.status = Status::Cancelled;
                    false
                }
                // Shown as Cancelled straight away; stopping ffmpeg and
                // tidying up carry on in the background.
                Status::Compressing => {
                    item.status = Status::Cancelled;
                    item.stage = None;
                    item.progress = 0.0;
                    item.attempt = None;
                    item.eta_seconds = None;
                    true
                }
                _ => false,
            };
            // Under the state lock, so the worker either sees this cancel
            // while recording the result or has already marked the video
            // done (then there's nothing to cancel). A cancel can't land
            // after that and stop the next video instead.
            if compressing {
                *self.cancel_id.lock().unwrap() = Some(id);
                self.job.cancel();
            }
        }
        // A paused queue with nothing left wakes up and ends its run.
        self.wake.notify_all();
        self.emit(app);
    }

    /// Puts a cancelled video back at the bottom of the queue, as if it had
    /// just been added.
    pub fn requeue<R: Runtime>(self: &Arc<Self>, app: &AppHandle<R>, id: u64) {
        {
            let resolved = self.settings().resolve();
            let mut st = self.state.lock().unwrap();
            let Some(pos) = st
                .items
                .iter()
                .position(|i| i.id == id && i.status == Status::Cancelled)
            else {
                return;
            };
            let mut item = st.items.remove(pos);
            item.status = Status::Waiting;
            item.progress = 0.0;
            item.stage = None;
            item.attempt = None;
            item.outcome = None;
            item.estimate = None;
            item.notes.clear();
            skip_if_output_exists(&mut item, &resolved);
            st.items.push(item);
        }
        self.wake.notify_all();
        self.emit(app);
        self.start_if_automatic(app);
    }

    /// The originals of these items that still exist, or the compressed
    /// files of those that are done, in list order.
    pub fn paths(&self, ids: &[u64], compressed: bool) -> Vec<PathBuf> {
        let st = self.state.lock().unwrap();
        st.items
            .iter()
            .filter(|i| ids.contains(&i.id))
            .filter_map(|i| match (&i.outcome, compressed) {
                (Some(Outcome::Done { output, .. }), true) => Some(output.clone()),
                (_, true) => None,
                (_, false) => Some(i.path.clone()),
            })
            .filter(|p| p.exists())
            .collect()
    }

    /// The file to play or preview: the new one once it's done.
    pub fn playable_path(&self, id: u64) -> Option<PathBuf> {
        let st = self.state.lock().unwrap();
        let item = st.items.iter().find(|i| i.id == id)?;
        Some(match &item.outcome {
            Some(Outcome::Done { output, .. }) => output.clone(),
            _ => item.path.clone(),
        })
    }

    // Running

    pub fn start<R: Runtime>(self: &Arc<Self>, app: &AppHandle<R>) {
        if self.shared.tools.is_err() {
            return;
        }

        let spawn = {
            let mut st = self.state.lock().unwrap();
            if !st.items.iter().any(|i| i.status == Status::Waiting) {
                return;
            }
            st.running = true;
            st.paused = false;
            st.run_done = 0;
            st.run_saved = 0;
            st.run_finished = 0;
            if self.settings().keep_awake && st.caffeinate.is_none() {
                st.caffeinate = Command::new("/usr/bin/caffeinate")
                    .args(["-i", "-w", &std::process::id().to_string()])
                    .spawn()
                    .ok();
            }
            !std::mem::replace(&mut st.worker_active, true)
        };
        self.job.reset();
        self.job.resume();
        if spawn {
            let queue = Arc::clone(self);
            let app = app.clone();
            std::thread::spawn(move || queue.work(&app));
        } else {
            self.wake.notify_all();
        }
        self.emit(app);
    }

    /// Starts the queue if "Start automatically" is on and something is
    /// waiting. A paused queue stays paused.
    pub fn start_if_automatic<R: Runtime>(self: &Arc<Self>, app: &AppHandle<R>) {
        let idle = !self.state.lock().unwrap().running;
        if idle && self.settings().start_automatically {
            self.start(app);
        }
    }

    pub fn pause<R: Runtime>(&self, app: &AppHandle<R>) {
        self.state.lock().unwrap().paused = true;
        self.job.pause();
        self.emit(app);
    }

    pub fn resume<R: Runtime>(&self, app: &AppHandle<R>) {
        self.state.lock().unwrap().paused = false;
        self.job.resume();
        self.wake.notify_all();
        self.emit(app);
    }

    /// Stops any running encode. Called when the app quits.
    pub fn shutdown(&self) {
        {
            let mut st = self.state.lock().unwrap();
            st.closed = true;
            st.running = false;
            if let Some(mut c) = st.caffeinate.take() {
                let _ = c.kill();
            }
        }
        self.job.cancel();
        self.wake.notify_all();
    }

    fn work<R: Runtime>(&self, app: &AppHandle<R>) {
        let tools = self
            .shared
            .tools
            .as_ref()
            .expect("checked in start")
            .clone();
        loop {
            {
                let mut st = self.state.lock().unwrap();
                // Wait while paused, unless nothing is left to do (everything
                // waiting was cancelled or removed): then the run ends.
                while st.running
                    && st.paused
                    && st.items.iter().any(|i| i.status == Status::Waiting)
                {
                    st = self.wake.wait(st).unwrap();
                }
                if !st.running || st.closed {
                    drop(st);
                    self.finish_run(app);
                    return;
                }
            }
            let _turn = self.shared.encode.lock().unwrap();
            // Picking the next video and ending the run when there's none
            // happen under one lock, so a video added at that moment is
            // either picked up here or finds the queue stopped and starts it.
            let next = {
                let mut st = self.state.lock().unwrap();
                if st.closed || !st.running {
                    Err(end_run(&mut st))
                } else if let Some(item) = {
                    // Anything whose output is already there is skipped, not run.
                    let resolved = self.settings().resolve();
                    for item in st.items.iter_mut().filter(|i| i.status == Status::Waiting) {
                        skip_if_output_exists(item, &resolved);
                    }
                    st.items.iter_mut().find(|i| i.status == Status::Waiting)
                } {
                    item.status = Status::Compressing;
                    item.stage = Some(Stage::Analysing);
                    item.progress = 0.0;
                    item.eta_seconds = None;
                    Ok((item.id, item.path.clone(), item.redo_of.take()))
                } else {
                    Err(end_run(&mut st))
                }
            };
            let (id, path, redo_of) = match next {
                Ok(next) => next,
                Err(end) => {
                    drop(_turn);
                    self.after_run(app, end);
                    return;
                }
            };
            let resolved = self.settings().resolve();
            self.emit(app);

            let mut reporter = ItemReporter {
                queue: self,
                app,
                id,
                stage_started: Instant::now(),
                stage: None,
                attempts_done: 0,
                info: None,
                rates: None,
            };
            let ctx = Context {
                tools: &tools,
                job: &self.job,
                work_dir: self
                    .shared
                    .cache_dir
                    .join("work")
                    .join(format!("{}-{id}", self.label)),
                trash: &macos::trash,
            };
            let mut result = pipeline::run(&ctx, &path, &resolved, &mut reporter);
            drop(_turn);
            let mut redo_note = None;
            if let Some(previous) = &redo_of {
                redo_note = replace_previous_output(&mut result, previous);
            }

            let mut st = self.state.lock().unwrap();
            let original = st
                .items
                .iter()
                .find(|i| i.id == id)
                .map(|i| i.size)
                .unwrap_or(0);
            if let Ok(Outcome::Done { size, .. }) = &result {
                st.run_done += 1;
                st.run_saved += original.saturating_sub(*size);
            }
            if !matches!(result, Err(crate::error::Error::Cancelled)) {
                st.run_finished += 1;
            }
            if let Some(item) = st
                .items
                .iter_mut()
                .find(|i| i.id == id && i.status == Status::Cancelled)
                && matches!(result, Err(crate::error::Error::Cancelled))
            {
                // Already shown as Cancelled when it was cancelled.
                item.stage = None;
                item.progress = 0.0;
                item.redo_of = redo_of.clone();
                *self.cancel_id.lock().unwrap() = None;
            } else if let Some(item) = st.items.iter_mut().find(|i| i.id == id) {
                item.stage = None;
                item.progress = 1.0;
                item.attempt = None;
                item.eta_seconds = None;
                item.ran_with = Some(resolved.clone());
                if let Some(note) = redo_note {
                    item.notes.push(note);
                }
                match result {
                    Ok(outcome) => {
                        if let Outcome::Done { output, .. } = &outcome {
                            macos::note_changed(output);
                        }
                        item.status = match outcome {
                            Outcome::Done { .. } => Status::Done,
                            Outcome::Skipped { .. } => Status::Skipped,
                        };
                        item.outcome = Some(outcome);
                    }
                    Err(crate::error::Error::Cancelled) => {
                        // Cancelled from the menu, or the app is quitting.
                        let cancelled_here = self.cancel_id.lock().unwrap().take() == Some(id);
                        // Put back in the queue while the cancelled run was
                        // still stopping: leave it waiting.
                        item.status = if cancelled_here && item.status != Status::Waiting {
                            Status::Cancelled
                        } else {
                            Status::Waiting
                        };
                        item.progress = 0.0;
                        item.redo_of = redo_of.clone();
                    }
                    Err(err) => {
                        item.status = Status::Failed;
                        item.error = Some(err.user_message());
                        log_failure(&self.shared.log_file, &item.name, &err);
                    }
                }
            } else {
                // Removed while compressing.
                let mut cancel_id = self.cancel_id.lock().unwrap();
                if *cancel_id == Some(id) {
                    *cancel_id = None;
                }
            }
            // Cancelling one video carries on with the next. Cleared under
            // the state lock, so it pairs with cancel().
            let quitting = st.closed;
            if !quitting {
                self.job.reset();
            }
            drop(st);
            self.emit(app);
            if quitting {
                self.finish_run(app);
                return;
            }
        }
    }

    fn finish_run<R: Runtime>(&self, app: &AppHandle<R>) {
        let end = end_run(&mut self.state.lock().unwrap());
        self.after_run(app, end);
    }

    /// Everything after a run's state has been cleared: the update that was
    /// waiting, and the "done" notification.
    fn after_run<R: Runtime>(&self, app: &AppHandle<R>, (done, saved, had_run, closed): RunEnd) {
        if closed {
            return;
        }
        self.emit(app);
        // An update waiting for the queue installs now.
        crate::updates::after_queue(app);
        // Not when every video was cancelled: nothing finished to report.
        if had_run && self.settings().notify {
            let body = if done == 0 {
                "Every video has been checked.".to_string()
            } else {
                format!(
                    "Compressed {done} video{} and saved {}.",
                    if done == 1 { "" } else { "s" },
                    format_bytes(saved)
                )
            };
            crate::notify::show(app, "Tamp", &body);
        }
    }
}

/// Run totals and flags for `after_run`: videos done, bytes saved, whether a
/// run finished at least one video, and whether the app is quitting.
type RunEnd = (u32, u64, bool, bool);

/// Clears a run's state. Called with the state locked.
fn end_run(st: &mut State) -> RunEnd {
    let had_run = st.running;
    st.running = false;
    st.paused = false;
    st.worker_active = false;
    if let Some(mut c) = st.caffeinate.take() {
        let _ = c.kill();
    }
    (
        st.run_done,
        st.run_saved,
        had_run && st.run_finished > 0,
        st.closed,
    )
}

struct ItemReporter<'a, R: Runtime> {
    queue: &'a Queue,
    app: &'a AppHandle<R>,
    id: u64,
    stage: Option<Stage>,
    stage_started: Instant,
    attempts_done: usize,
    info: Option<MediaInfo>,
    rates: Option<Rates>,
}

impl<R: Runtime> Reporter for ItemReporter<'_, R> {
    fn stage(&mut self, stage: Stage, progress: f64) {
        let changed = self.stage != Some(stage);
        if changed {
            self.stage = Some(stage);
            self.stage_started = Instant::now();
        }
        let eta = self.info.as_ref().and_then(|info| {
            timing::remaining(
                stage,
                progress,
                self.stage_started.elapsed().as_secs_f64(),
                self.attempts_done,
                info.duration,
                info.fps,
                self.rates,
            )
        });
        self.queue.with_item(self.id, |item| {
            // Progress still arriving after Cancel doesn't bring it back.
            if item.status != Status::Compressing {
                return;
            }
            item.stage = Some(stage);
            item.progress = progress.clamp(0.0, 1.0);
            item.eta_seconds = eta;
        });
        if changed {
            self.queue.emit(self.app);
        } else {
            self.queue.emit_throttled(self.app);
        }
    }

    fn info(&mut self, info: &MediaInfo) {
        self.info = Some(info.clone());
        let info = info.clone();
        self.queue.with_item(self.id, |item| item.info = Some(info));
    }

    fn estimate(&mut self, estimate: &Estimate) {
        let estimate = *estimate;
        self.queue
            .with_item(self.id, |item| item.estimate = Some(estimate));
        self.queue.emit(self.app);
    }

    fn note(&mut self, note: String) {
        self.queue.with_item(self.id, |item| item.notes.push(note));
    }

    fn attempt(&mut self, number: usize, max: usize) {
        self.attempts_done = number.saturating_sub(1);
        self.queue
            .with_item(self.id, |item| item.attempt = Some((number, max)));
    }

    fn rates(&mut self, rates: Rates) {
        self.rates = Some(rates);
        if let Some(info) = &self.info {
            *self.queue.shared.rates.lock().unwrap() =
                Some(PixelRates::from_rates(rates, info.width, info.height));
        }
    }
}

/// A File menu item by id. `Menu::get` only looks at the menu bar itself,
/// so search inside each submenu.
fn menu_item<R: Runtime>(app: &AppHandle<R>, id: &str) -> Option<tauri::menu::MenuItem<R>> {
    let menu = app.menu()?;
    menu.items().ok()?.into_iter().find_map(|top| {
        top.as_submenu()
            .and_then(|sub| sub.get(id))
            .and_then(|item| item.as_menuitem().cloned())
    })
}

/// Appends a failure's full technical detail to Tamp's log, since the
/// tooltip only shows a plain sentence.
fn log_failure(log_file: &Path, name: &str, err: &crate::error::Error) {
    use std::io::Write;
    if let Some(dir) = log_file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file)
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "[{secs}] {name}: {err}");
    }
}

/// Marks a waiting item Skipped when a file is already at its output.
fn skip_if_output_exists(item: &mut Item, settings: &Resolved) {
    if item.status != Status::Waiting {
        return;
    }
    if let Some(path) = pipeline::existing_output(&item.path, settings, item.redo_of.as_deref()) {
        item.status = Status::Skipped;
        item.outcome = Some(Outcome::Skipped {
            reason: SkipReason::OutputExists { path },
        });
    }
}

/// Redo is offered for a done video whose original is still there and whose
/// settings have changed since it ran.
fn can_redo(item: &Item, current: &Resolved) -> bool {
    matches!(
        &item.outcome,
        Some(Outcome::Done {
            replaced_original: false,
            ..
        })
    ) && item.status == Status::Done
        && item.path.exists()
        && item.ran_with.as_ref().is_some_and(|ran| ran != current)
}

/// After a Redo, puts the new file where the earlier one was and moves the
/// earlier one to the Trash. Returns a note if that couldn't be done.
fn replace_previous_output(
    result: &mut crate::error::Result<Outcome>,
    previous: &Path,
) -> Option<String> {
    let Ok(Outcome::Done {
        output,
        replaced_original,
        ..
    }) = result
    else {
        return previous
            .exists()
            .then(|| "Your earlier compressed file was kept.".to_string());
    };
    if output.as_path() == previous || !previous.exists() {
        return None;
    }
    if let Err(err) = macos::trash(previous) {
        return Some(format!("{err} The earlier file is still there."));
    }
    if !*replaced_original && std::fs::rename(&*output, previous).is_ok() {
        *output = previous.to_path_buf();
    }
    None
}

/// Moves waiting item `id` before waiting item `before`, or after the last
/// waiting item. Other items keep their places.
pub fn reorder(items: &mut Vec<Item>, id: u64, before: Option<u64>) {
    let Some(from) = items
        .iter()
        .position(|i| i.id == id && i.status == Status::Waiting)
    else {
        return;
    };
    if before == Some(id) {
        return;
    }
    let item = items.remove(from);
    let to = match before.and_then(|b| items.iter().position(|i| i.id == b)) {
        Some(pos) => pos,
        None => items
            .iter()
            .rposition(|i| i.status == Status::Waiting)
            .map(|p| p + 1)
            .unwrap_or(from),
    };
    items.insert(to, item);
}

pub fn format_bytes(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.2} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.0} MB", b / 1e6)
    } else {
        format!("{:.0} KB", b / 1e3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(n: u64) -> Vec<Item> {
        (1..=n)
            .map(|id| Item::new(id, PathBuf::from(format!("/v/{id}.mov"))))
            .collect()
    }

    fn ids(items: &[Item]) -> Vec<u64> {
        items.iter().map(|i| i.id).collect()
    }

    #[test]
    fn reorders_waiting_items() {
        let mut v = items(4);
        reorder(&mut v, 4, Some(1));
        assert_eq!(ids(&v), vec![4, 1, 2, 3]);
        reorder(&mut v, 4, None);
        assert_eq!(ids(&v), vec![1, 2, 3, 4]);
        reorder(&mut v, 2, Some(4));
        assert_eq!(ids(&v), vec![1, 3, 2, 4]);
    }

    #[test]
    fn started_items_stay_put() {
        let mut v = items(3);
        v[0].status = Status::Compressing;
        reorder(&mut v, 1, None);
        assert_eq!(ids(&v), vec![1, 2, 3]);
        v[2].status = Status::Done;
        reorder(&mut v, 2, None);
        assert_eq!(ids(&v), vec![1, 2, 3]);
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tamp-queue-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn mode(save_to: crate::settings::OutputMode) -> Resolved {
        Settings {
            save_to,
            ..Settings::default()
        }
        .resolve()
    }

    #[test]
    fn skips_when_the_output_is_already_there() {
        use crate::settings::OutputMode;
        let dir = temp_dir("exists");
        let src = dir.join("Clip.mov");
        std::fs::write(&src, b"x").unwrap();
        let mut item = Item::new(1, src.clone());
        skip_if_output_exists(&mut item, &mode(OutputMode::NextToOriginal));
        assert_eq!(item.status, Status::Waiting);

        std::fs::write(dir.join("Clip.tamp.mov"), b"y").unwrap();
        skip_if_output_exists(&mut item, &mode(OutputMode::ReplaceOriginal));
        assert_eq!(
            item.status,
            Status::Waiting,
            "replacing has no separate output"
        );
        skip_if_output_exists(&mut item, &mode(OutputMode::NextToOriginal));
        assert_eq!(item.status, Status::Skipped);
        assert!(matches!(
            item.outcome,
            Some(Outcome::Skipped {
                reason: SkipReason::OutputExists { .. }
            })
        ));

        // A Redo may replace its own earlier output.
        let mut redo = Item::new(2, src);
        redo.redo_of = Some(dir.join("Clip.tamp.mov"));
        skip_if_output_exists(&mut redo, &mode(OutputMode::NextToOriginal));
        assert_eq!(redo.status, Status::Waiting);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn offers_redo_only_after_the_settings_change() {
        let dir = temp_dir("redo");
        let src = dir.join("Clip.mov");
        std::fs::write(&src, b"x").unwrap();
        let ran = Settings::default().resolve();
        let mut item = Item::new(1, src);
        item.status = Status::Done;
        item.ran_with = Some(ran.clone());
        item.outcome = Some(Outcome::Done {
            output: dir.join("Clip.tamp.mov"),
            size: 1,
            saving_percent: 50.0,
            vmaf_low: 95.0,
            vmaf_mean: 97.0,
            crf: 22.0,
            replaced_original: false,
        });
        assert!(!can_redo(&item, &ran));
        let changed = Settings {
            quality: crate::settings::Quality::Archival,
            ..Settings::default()
        }
        .resolve();
        assert!(can_redo(&item, &changed));
        if let Some(Outcome::Done {
            replaced_original, ..
        }) = item.outcome.as_mut()
        {
            *replaced_original = true;
        }
        assert!(!can_redo(&item, &changed), "the original is gone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formats_bytes() {
        assert_eq!(format_bytes(1_180_000_000), "1.18 GB");
        assert_eq!(format_bytes(25_400_000), "25 MB");
    }
}

/// The queue's start, pause, cancel and re-add flows, run against a mock
/// Tauri app and stand-in ffmpeg and ffprobe scripts: ffprobe describes a
/// ten-minute 1080p video, and ffmpeg "encodes" by sleeping until it's
/// stopped, so a video stays Compressing for as long as a test needs.
#[cfg(test)]
mod flow_tests {
    use super::*;
    use crate::updates::Updates;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tauri::test::{MockRuntime, mock_app};

    const PROBE_JSON: &str = r#"{"streams": [{"index": 0, "codec_name": "mpeg4", "profile": "Simple Profile", "codec_type": "video", "codec_tag_string": "mp4v", "width": 1920, "height": 1080, "pix_fmt": "yuv420p", "r_frame_rate": "30/1", "avg_frame_rate": "30/1", "time_base": "1/15360", "start_time": "0.000000", "duration": "600.0", "bit_rate": "5838864", "nb_frames": "30"}, {"index": 1, "codec_name": "aac", "profile": "LC", "codec_type": "audio", "codec_tag_string": "mp4a", "sample_rate": "44100", "channels": 1, "r_frame_rate": "0/0", "avg_frame_rate": "0/0", "time_base": "1/44100", "start_time": "0.000000", "duration": "600.0", "bit_rate": "66578", "nb_frames": "45"}], "format": {"format_name": "mov,mp4,m4a,3gp,3g2,mj2", "duration": "600.0", "size": "500000000", "bit_rate": "5927480"}}"#;

    struct Fixture {
        app: tauri::App<MockRuntime>,
        queue: Arc<Queue>,
        dir: PathBuf,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            self.queue.shutdown();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn script(path: &Path, body: &str) {
        std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn fixture(start_automatically: bool) -> Fixture {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tamp-queue-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        let ffprobe = dir.join("bin/ffprobe");
        let ffmpeg = dir.join("bin/ffmpeg");
        script(&ffprobe, &format!("cat <<'JSON'\n{PROBE_JSON}\nJSON"));
        // Thumbnails (one frame to a .jpg) finish at once; anything else
        // runs until it's stopped. exec, so signals reach the sleep itself.
        script(
            &ffmpeg,
            r#"for last; do :; done
case "$last" in *.jpg) : > "$last"; exit 0;; esac
exec sleep 30"#,
        );
        let shared = Arc::new(Shared {
            tools: Ok(Tools { ffmpeg, ffprobe }),
            encode: Mutex::new(()),
            rates: Mutex::new(None),
            settings_file: dir.join("settings.json"),
            cache_dir: dir.join("cache"),
            log_file: dir.join("failures.log"),
        });
        let settings = Settings {
            start_automatically,
            keep_awake: false,
            notify: false,
            check_updates: false,
            ..Settings::defaults(false)
        };
        let queue = Arc::new(Queue::new("test", settings, shared));
        let app = mock_app();
        app.manage(Arc::clone(&queue));
        app.manage(Updates::default());
        Fixture { app, queue, dir }
    }

    impl Fixture {
        fn add(&self, names: &[&str]) {
            let videos = self.dir.join("videos");
            std::fs::create_dir_all(&videos).unwrap();
            let paths = names
                .iter()
                .map(|n| {
                    let p = videos.join(n);
                    std::fs::write(&p, b"not really a video").unwrap();
                    p
                })
                .collect();
            self.queue.add_paths(self.app.handle(), paths);
            self.wait("videos added", |s| s.items.len() >= names.len());
        }

        fn status(&self, name: &str) -> Status {
            let s = self.queue.snapshot();
            s.items.iter().find(|i| i.name == name).unwrap().status
        }

        fn id(&self, name: &str) -> u64 {
            let s = self.queue.snapshot();
            s.items.iter().find(|i| i.name == name).unwrap().id
        }

        /// Waits up to 5 seconds for `done`.
        fn wait(&self, what: &str, done: impl Fn(&Snapshot) -> bool) -> Snapshot {
            let until = Instant::now() + Duration::from_secs(5);
            loop {
                let s = self.queue.snapshot();
                if done(&s) {
                    return s;
                }
                assert!(
                    Instant::now() < until,
                    "timed out waiting for {what}: {s:?}"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        /// What the window's main button would offer must match what's
        /// happening: never "running" with nothing compressing while a video
        /// waits, which shows Pause over a queue that's stuck.
        fn assert_consistent(&self) {
            let s = self.queue.snapshot();
            let compressing = s.items.iter().any(|i| i.status == Status::Compressing);
            let waiting = s.items.iter().any(|i| i.status == Status::Waiting);
            assert!(
                !(s.running && !s.paused && waiting && !compressing),
                "running with a video waiting and none compressing: {s:?}"
            );
            assert!(
                !compressing || s.running,
                "compressing while not running: {s:?}"
            );
        }

        /// Checks consistency repeatedly over `ms`, once things settle.
        fn assert_stays_consistent(&self, ms: u64) {
            let until = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < until {
                self.assert_consistent();
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    #[test]
    fn start_compresses_and_cancel_ends_the_run() {
        let f = fixture(false);
        f.add(&["a.mov"]);
        assert_eq!(f.status("a.mov"), Status::Waiting);
        assert!(!f.queue.snapshot().running, "doesn't start on its own");

        f.queue.start(f.app.handle());
        f.wait("compressing", |s| {
            s.running && s.items[0].status == Status::Compressing
        });

        f.queue.cancel(f.app.handle(), f.id("a.mov"));
        // Shown as cancelled straight away, then the run ends.
        assert_eq!(f.status("a.mov"), Status::Cancelled);
        f.wait("run to end", |s| !s.running);
        f.assert_stays_consistent(200);
    }

    #[test]
    fn re_adding_a_cancelled_video_never_leaves_pause_over_a_waiting_one() {
        let f = fixture(false);
        f.add(&["a.mov"]);
        f.queue.start(f.app.handle());
        f.wait("compressing", |s| s.items[0].status == Status::Compressing);
        let id = f.id("a.mov");
        f.queue.cancel(f.app.handle(), id);
        f.queue.requeue(f.app.handle(), id);
        // Either the run picks it up again, or the run ends and it waits
        // for Start. Never Pause with it just waiting.
        f.wait("settled", |s| {
            let st = s.items[0].status;
            (s.running && st == Status::Compressing) || (!s.running && st == Status::Waiting)
        });
        f.assert_stays_consistent(300);
    }

    #[test]
    fn start_automatically_starts_what_is_added() {
        let f = fixture(true);
        f.add(&["a.mov"]);
        f.wait("auto start", |s| {
            s.running && s.items[0].status == Status::Compressing
        });
        // Re-adding after a cancel starts it again too.
        let id = f.id("a.mov");
        f.queue.cancel(f.app.handle(), id);
        f.wait("run to end", |s| !s.running);
        f.queue.requeue(f.app.handle(), id);
        f.wait("auto restart", |s| {
            s.running && s.items[0].status == Status::Compressing
        });
        f.assert_stays_consistent(200);
    }

    #[test]
    fn removing_a_compressing_video_stops_it_and_moves_on() {
        let f = fixture(false);
        f.add(&["a.mov", "b.mov"]);
        f.queue.start(f.app.handle());
        f.wait("a compressing", |s| {
            s.items[0].status == Status::Compressing
        });
        let a = f.id("a.mov");
        // Without stopping, a video that's compressing stays.
        f.queue.remove(f.app.handle(), &[a], false);
        assert_eq!(f.status("a.mov"), Status::Compressing);
        // Stopped, it's gone at once and the queue carries on with b.
        f.queue.remove(f.app.handle(), &[a], true);
        assert_eq!(f.queue.snapshot().items.len(), 1);
        f.wait("b compressing", |s| {
            s.items[0].status == Status::Compressing
        });
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(f.status("b.mov"), Status::Compressing);
        f.assert_stays_consistent(200);
    }

    #[test]
    fn cancelling_one_video_moves_on_without_touching_the_next() {
        let f = fixture(false);
        f.add(&["a.mov", "b.mov"]);
        f.queue.start(f.app.handle());
        f.wait("a compressing", |s| {
            s.items[0].status == Status::Compressing
        });
        f.queue.cancel(f.app.handle(), f.id("a.mov"));
        f.wait("b compressing", |s| {
            s.items[1].status == Status::Compressing
        });
        // b keeps going: not stopped by a's cancel, not put back to waiting.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(f.status("b.mov"), Status::Compressing);
        assert_eq!(f.status("a.mov"), Status::Cancelled);
        assert!(!f.queue.job.is_cancelled());
        f.assert_consistent();
    }

    #[test]
    fn pause_holds_the_run_and_cancelling_everything_ends_it() {
        let f = fixture(false);
        f.add(&["a.mov", "b.mov"]);
        f.queue.start(f.app.handle());
        f.wait("compressing", |s| s.items[0].status == Status::Compressing);
        f.queue.pause(f.app.handle());
        assert!(f.queue.snapshot().paused);
        f.queue.resume(f.app.handle());
        assert!(!f.queue.snapshot().paused);
        f.queue.pause(f.app.handle());
        f.queue.cancel(f.app.handle(), f.id("a.mov"));
        f.queue.cancel(f.app.handle(), f.id("b.mov"));
        // Nothing left: the paused run ends instead of waiting forever.
        f.wait("run to end", |s| !s.running && !s.paused);
        f.assert_stays_consistent(200);
    }

    #[test]
    fn a_compressing_video_cant_be_removed() {
        let f = fixture(false);
        f.add(&["a.mov", "b.mov"]);
        f.queue.start(f.app.handle());
        f.wait("compressing", |s| s.items[0].status == Status::Compressing);
        f.queue
            .remove(f.app.handle(), &[f.id("a.mov"), f.id("b.mov")], false);
        let s = f.queue.snapshot();
        assert_eq!(s.items.len(), 1, "only the waiting one goes");
        assert_eq!(s.items[0].status, Status::Compressing);
    }

    #[test]
    fn videos_added_during_a_run_join_it() {
        let f = fixture(false);
        f.add(&["a.mov"]);
        f.queue.start(f.app.handle());
        f.wait("compressing", |s| s.items[0].status == Status::Compressing);
        f.add(&["a.mov", "b.mov"]);
        let s = f.queue.snapshot();
        assert_eq!(s.items.len(), 2, "a.mov isn't added twice");
        assert_eq!(f.status("b.mov"), Status::Waiting);
        f.queue.cancel(f.app.handle(), f.id("a.mov"));
        f.wait("b compressing", |s| {
            s.items[1].status == Status::Compressing
        });
        f.assert_consistent();
    }

    #[test]
    fn snapshots_are_numbered_in_order() {
        let f = fixture(false);
        let a = f.queue.snapshot().seq;
        let b = f.queue.snapshot().seq;
        assert!(b > a);
    }
}
