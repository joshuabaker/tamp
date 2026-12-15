use std::fmt;

/// Every failure the pipeline can report. `Display` is the technical detail,
/// for the log; `user_message` is the short sentence people see.
#[derive(Debug)]
pub enum Error {
    MissingTool(&'static str),
    Io(String),
    Probe(String),
    NoVideoStream,
    Tool { step: &'static str, detail: String },
    BadVmafLog(String),
    Trash(String),
    Destination(String),
    Cancelled,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::MissingTool(name) => write!(
                f,
                "{name} isn't bundled with this build of Tamp. Run scripts/setup-sidecars.sh and rebuild."
            ),
            Error::Io(detail) => write!(f, "File error: {detail}"),
            Error::Probe(detail) => write!(f, "Couldn't read this video: {detail}"),
            Error::NoVideoStream => write!(f, "This file has no video track."),
            Error::Tool { step, detail } => write!(f, "{step} failed: {detail}"),
            Error::BadVmafLog(detail) => write!(f, "Couldn't read the quality scores: {detail}"),
            Error::Trash(detail) => write!(f, "Couldn't move the original to the Trash: {detail}"),
            Error::Destination(detail) => write!(f, "Can't save there. {detail}"),
            Error::Cancelled => write!(f, "Cancelled."),
        }
    }
}

impl std::error::Error for Error {}

impl Error {
    /// A short, plain sentence for the status tooltip: no paths, codes or
    /// tool output. Common problems get their own message; anything else is
    /// generic. The full detail is in `Display`.
    pub fn user_message(&self) -> String {
        match self {
            Error::MissingTool(_) => {
                "This copy of Tamp is missing a part it needs. Reinstall Tamp.".into()
            }
            Error::NoVideoStream => "This file has no video in it.".into(),
            Error::Trash(_) => "Couldn't move the original to the Trash.".into(),
            Error::Cancelled => "Cancelled.".into(),
            // The pattern checks are already written for people.
            Error::Destination(detail) if detail.starts_with("The path pattern") => detail.clone(),
            Error::Destination(detail) => common_problem(detail)
                .unwrap_or("Tamp couldn't save to the folder set in Settings.")
                .into(),
            Error::Io(detail)
            | Error::Probe(detail)
            | Error::BadVmafLog(detail)
            | Error::Tool { detail, .. } => common_problem(detail)
                .unwrap_or("Something went wrong while compressing this video.")
                .into(),
        }
    }
}

/// Recognises the failures people can do something about.
fn common_problem(detail: &str) -> Option<&'static str> {
    let d = detail.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| d.contains(n));
    if has(&[
        "moov atom not found",
        "invalid data found",
        "could not find codec parameters",
        "end of file",
        "truncat",
    ]) {
        Some("This file isn't a complete video. It may still be copying, or it may be damaged.")
    } else if has(&["matches no streams", "does not contain any stream"]) {
        Some("This file has no video in it.")
    } else if has(&["permission denied", "operation not permitted"]) {
        Some("Tamp doesn't have permission to read this video or save next to it.")
    } else if has(&["no space left", "disk full"]) {
        Some("There isn't enough space on the disk.")
    } else if has(&["no such file or directory"]) {
        Some("The video couldn't be found. It may have been moved or deleted.")
    } else {
        None
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Error::Io(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_plain_messages_for_common_problems() {
        let broken = Error::Tool {
            step: "Reading the video",
            detail: "[mov,mp4,m4a,3gp,3g2,mj2 @ 0x76e8840000] moov atom not found \
                     /private/tmp/clip.mp4: Invalid data found when processing input"
                .into(),
        };
        assert_eq!(
            broken.user_message(),
            "This file isn't a complete video. It may still be copying, or it may be damaged."
        );
        assert!(!broken.user_message().contains('/'));
        assert_eq!(
            Error::Io("Permission denied (os error 13)".into()).user_message(),
            "Tamp doesn't have permission to read this video or save next to it."
        );
        assert_eq!(
            Error::Io("No space left on device (os error 28)".into()).user_message(),
            "There isn't enough space on the disk."
        );
        assert_eq!(
            Error::NoVideoStream.user_message(),
            "This file has no video in it."
        );
    }

    #[test]
    fn falls_back_to_a_generic_message() {
        let odd = Error::Tool {
            step: "Encoding",
            detail: "x265 [error]: something unusual at 0x1234".into(),
        };
        assert_eq!(
            odd.user_message(),
            "Something went wrong while compressing this video."
        );
        assert_eq!(
            Error::Destination("Read-only file system (os error 30)".into()).user_message(),
            "Tamp couldn't save to the folder set in Settings."
        );
        assert_eq!(
            Error::Destination("The path pattern needs a file name.".into()).user_message(),
            "The path pattern needs a file name."
        );
    }
}
