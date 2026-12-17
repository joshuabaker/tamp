//! Finding videos in dropped files and folders.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mov", "m4v"];

/// Folder extensions that are bundles even if the system doesn't say so.
const BUNDLE_EXTENSIONS: &[&str] = &[
    "photoslibrary",
    "fcpbundle",
    "fcpxbundle",
    "imovielibrary",
    "tvlibrary",
    "musiclibrary",
    "app",
    "bundle",
    "framework",
    "lrlibrary",
    "dvdmedia",
    "rcproject",
    "theater",
];

pub fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

/// `name.tamp.ext`, or `name.hevc.ext` from Tamp 0.1.0.
pub fn is_tamp_output(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.to_ascii_lowercase())
        .is_some_and(|n| n.contains(".tamp.") || n.contains(".hevc."))
}

/// A supported video that isn't hidden and isn't one of Tamp's outputs.
pub fn is_candidate(path: &Path) -> bool {
    let ext_ok = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| VIDEO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
    ext_ok && !is_hidden(path) && !is_tamp_output(path) && path.is_file()
}

pub fn is_bundle(path: &Path, is_package: &dyn Fn(&Path) -> bool) -> bool {
    let by_ext = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| BUNDLE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
    by_ext || is_package(path)
}

/// Whether `dir` contains any folder Tamp would look inside.
pub fn has_subfolders(dir: &Path, is_package: &dyn Fn(&Path) -> bool) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        let p = e.path();
        e.file_type().is_ok_and(|t| t.is_dir()) && !is_hidden(&p) && !is_bundle(&p, is_package)
    })
}

/// Lists the videos in `dir`, recursing into subfolders when asked. Skips
/// hidden files, bundles, symlinked folders, Tamp outputs and anything in
/// `existing`. Results are sorted by path.
pub fn scan_folder(
    dir: &Path,
    recursive: bool,
    existing: &HashSet<PathBuf>,
    is_package: &dyn Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if is_hidden(&path) {
                continue;
            }
            if kind.is_dir() {
                if recursive && !is_bundle(&path, is_package) {
                    stack.push(path);
                }
            } else if is_candidate(&path) && !existing.contains(&path) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn touch(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"x").unwrap();
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tamp-scan-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn filters_names() {
        assert!(is_hidden(Path::new("/a/.b.mov")));
        assert!(is_tamp_output(Path::new("/a/clip.tamp.mov")));
        assert!(is_tamp_output(Path::new("/a/clip.hevc.mov")));
        assert!(is_tamp_output(Path::new("/a/clip 2.HEVC.MP4")));
        assert!(!is_tamp_output(Path::new("/a/hevc-clip.mov")));
        assert!(!is_tamp_output(Path::new("/a/tamp-clip.mov")));
    }

    #[test]
    fn scans_folders_with_the_rules() {
        let root = temp_dir("rules");
        for name in [
            "a.mov",
            "b.MP4",
            "c.m4v",
            "d.mkv",
            ".hidden.mov",
            "a.tamp.mov",
            "a.hevc.mov",
            "notes.txt",
            "sub/e.mov",
            "sub/deeper/f.mp4",
            ".git/g.mov",
            "Photos Library.photoslibrary/originals/h.mov",
            "Movie.fcpbundle/i.mov",
        ] {
            touch(&root.join(name));
        }
        let no_pkg = |_: &Path| false;
        let mut existing = HashSet::new();
        existing.insert(root.join("c.m4v"));

        let names = |v: Vec<PathBuf>| -> Vec<String> {
            v.iter()
                .map(|p| {
                    p.strip_prefix(&root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect()
        };
        assert_eq!(
            names(scan_folder(&root, false, &existing, &no_pkg)),
            vec!["a.mov", "b.MP4"]
        );
        assert_eq!(
            names(scan_folder(&root, true, &existing, &no_pkg)),
            vec!["a.mov", "b.MP4", "sub/deeper/f.mp4", "sub/e.mov"]
        );
        assert!(has_subfolders(&root, &no_pkg));
        assert!(!has_subfolders(&root.join("sub/deeper"), &no_pkg));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn bundles_only_count_as_subfolders_when_not_packages() {
        let root = temp_dir("bundles");
        touch(&root.join("Library.photoslibrary/x.mov"));
        assert!(!has_subfolders(&root, &|_: &Path| false));
        touch(&root.join("Other/y.mov"));
        assert!(!has_subfolders(&root, &|_: &Path| true));
        let _ = fs::remove_dir_all(&root);
    }
}
