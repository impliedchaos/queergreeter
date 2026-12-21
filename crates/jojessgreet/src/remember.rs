//! Remembered last user, and last session per user, as small files under the
//! cache dir (default `/var/cache/jojessgreet`, owned by the greeter user):
//!
//! ```text
//! last_user
//! sessions/<username>
//! ```
//!
//! Failures are ignored: forgetting is better than refusing to log in. Names
//! are validated before they touch a path, so a username can't escape the dir.

use std::path::{Path, PathBuf};

pub struct Remember {
    dir: PathBuf,
}

/// Usernames and session ids we're willing to use as file names.
fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('.')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@' | '+'))
}

fn read_line(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let line = text.lines().next()?.trim().to_string();
    safe_name(&line).then_some(line)
}

/// Write via a temp file and rename, so a crash never leaves half a name.
fn write_line(path: &Path, value: &str) {
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, format!("{value}\n")).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

impl Remember {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Remember { dir: dir.into() }
    }

    pub fn last_user(&self) -> Option<String> {
        read_line(&self.dir.join("last_user"))
    }

    pub fn session_for(&self, user: &str) -> Option<String> {
        safe_name(user).then(|| read_line(&self.dir.join("sessions").join(user)))?
    }

    /// Records a successful login.
    pub fn save(&self, user: &str, session_id: &str) {
        if !safe_name(user) {
            return;
        }
        write_line(&self.dir.join("last_user"), user);
        if safe_name(session_id) {
            write_line(&self.dir.join("sessions").join(user), session_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_rejects_bad_names() {
        let dir = std::env::temp_dir().join(format!("jgreet-remember-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let r = Remember::new(&dir);
        assert_eq!(r.last_user(), None);

        r.save("jojess", "i3");
        r.save("guest", "xfce");
        assert_eq!(r.last_user().as_deref(), Some("guest"));
        assert_eq!(r.session_for("jojess").as_deref(), Some("i3"));
        assert_eq!(r.session_for("guest").as_deref(), Some("xfce"));

        r.save("../evil", "i3");
        r.save("ok", "../../etc/passwd");
        assert_eq!(r.last_user().as_deref(), Some("ok"));
        assert_eq!(r.session_for("ok"), None);
        assert_eq!(r.session_for("../evil"), None);
        assert!(!dir.parent().unwrap().join("evil").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unwritable_dir_is_harmless() {
        let r = Remember::new("/proc/definitely/not/writable");
        r.save("jojess", "i3");
        assert_eq!(r.last_user(), None);
    }
}
