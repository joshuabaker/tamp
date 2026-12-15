//! Locating and running the bundled sidecars (ffmpeg, ffprobe, dovi_tool).

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::{Error, Result};

#[derive(Debug, Clone)]
pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
    pub dovi_tool: Option<PathBuf>,
}

impl Tools {
    /// Finds the sidecars next to the running executable, which is where
    /// Tauri puts `externalBin` programs in both `tauri dev` and bundles.
    pub fn locate() -> Result<Tools> {
        let exe = std::env::current_exe()?;
        let dir = exe
            .parent()
            .ok_or_else(|| Error::Io("can't find the app folder".into()))?;
        Tools::in_dir(dir, "")
    }

    /// Finds sidecars in `dir`, named `<tool><suffix>` (the suffix is the
    /// target triple, such as `-aarch64-apple-darwin`, in `src-tauri/binaries`).
    pub fn in_dir(dir: &Path, suffix: &str) -> Result<Tools> {
        let find = |name: &str| {
            let path = dir.join(format!("{name}{suffix}"));
            path.is_file().then_some(path)
        };
        Ok(Tools {
            ffmpeg: find("ffmpeg").ok_or(Error::MissingTool("ffmpeg"))?,
            ffprobe: find("ffprobe").ok_or(Error::MissingTool("ffprobe"))?,
            dovi_tool: find("dovi_tool"),
        })
    }
}

/// Shared control for the process currently running, so the queue can pause
/// (SIGSTOP), resume (SIGCONT) or cancel it from another thread.
#[derive(Default)]
pub struct Job {
    pid: Mutex<Option<u32>>,
    paused: AtomicBool,
    cancelled: AtomicBool,
}

impl Job {
    // The flags change and the signals go out under the pid lock, the same
    // lock run_ffmpeg holds while it starts a process, so a pause, resume
    // or cancel can't slip between them and reach the process out of order
    // or not at all.

    pub fn pause(&self) {
        let pid = self.pid.lock().unwrap();
        self.paused.store(true, Ordering::SeqCst);
        if let Some(pid) = *pid {
            signal(pid, "-STOP");
        }
    }

    pub fn resume(&self) {
        let pid = self.pid.lock().unwrap();
        self.paused.store(false, Ordering::SeqCst);
        if let Some(pid) = *pid {
            signal(pid, "-CONT");
        }
    }

    pub fn cancel(&self) {
        let pid = self.pid.lock().unwrap();
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(pid) = *pid {
            signal(pid, "-CONT");
            signal(pid, "-TERM");
        }
    }

    pub fn reset(&self) {
        self.cancelled.store(false, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

fn signal(pid: u32, sig: &str) {
    let _ = Command::new("/bin/kill")
        .arg(sig)
        .arg(pid.to_string())
        .status();
}

/// Runs ffmpeg with `-progress pipe:1` and reports progress from 0 to 1
/// using `duration` (seconds). Returns an error with the end of stderr if
/// ffmpeg fails.
pub fn run_ffmpeg(
    job: &Job,
    ffmpeg: &Path,
    args: &[OsString],
    step: &'static str,
    duration: Option<f64>,
    on_progress: &mut dyn FnMut(f64),
) -> Result<()> {
    // Held while checking, starting and recording the process: see Job.
    let mut pid = job.pid.lock().unwrap();
    if job.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let mut child = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-nostdin",
            "-nostats",
            "-progress",
            "pipe:1",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    *pid = Some(child.id());
    if job.paused.load(Ordering::SeqCst) {
        signal(child.id(), "-STOP");
    }
    drop(pid);

    let mut stderr = child.stderr.take().expect("stderr is piped");
    let stderr_thread = std::thread::spawn(move || {
        let mut buf = String::new();
        let _ = stderr.read_to_string(&mut buf);
        buf
    });

    let stdout = child.stdout.take().expect("stdout is piped");
    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        if let (Some(total), Some(us)) = (duration, line.strip_prefix("out_time_us="))
            && let Ok(us) = us.trim().parse::<f64>()
            && total > 0.0
            && us >= 0.0
        {
            on_progress((us / 1_000_000.0 / total).clamp(0.0, 1.0));
        }
    }

    let status = child.wait()?;
    *job.pid.lock().unwrap() = None;
    let stderr = stderr_thread.join().unwrap_or_default();
    if job.is_cancelled() {
        return Err(Error::Cancelled);
    }
    if !status.success() {
        return Err(Error::Tool {
            step,
            detail: tail(&stderr),
        });
    }
    Ok(())
}

/// Runs a short command (ffprobe) and returns stdout.
pub fn run_capture(program: &Path, args: &[OsString], step: &'static str) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()?;
    if !output.status.success() {
        return Err(Error::Tool {
            step,
            detail: tail(&String::from_utf8_lossy(&output.stderr)),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn tail(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let start = lines.len().saturating_sub(3);
    let text = lines[start..].join(" ");
    if text.is_empty() {
        "the tool exited with an error".into()
    } else {
        text
    }
}

/// Builds an argument list from string-like parts.
#[macro_export]
macro_rules! args {
    ($($arg:expr),* $(,)?) => {
        vec![$(::std::ffi::OsString::from($arg)),*]
    };
}
