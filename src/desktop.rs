//! Puts the game in your applications menu, so there is no installer.
//!
//! On start the game writes a `.desktop` file and its icon to your own data
//! folder. If you move the game, the next start fixes the path. Failures are
//! ignored, because the game must always run. Set `LOCKSMITH_NO_SHORTCUT=1` to
//! turn this off.
use std::path::Path;

/// The window's WM_CLASS and the name of both files. They must match, or the
/// taskbar can't tell which icon belongs to the window.
pub const APP_ID: &str = "locksmith-paradoxia";

pub fn register() {
    let set = |k: &str| std::env::var_os(k).is_some();
    if set("LOCKSMITH_NO_SHORTCUT") || set("LOCKSMITH_AUTOSHOT") {
        return;
    }
    if let (Some(data), Ok(exe)) = (crate::save::data_dir(), std::env::current_exe()) {
        let _ = register_in(&data, &exe);
    }
}

fn register_in(data: &Path, exe: &Path) -> std::io::Result<()> {
    // These characters need escaping in a .desktop file. Rather no menu entry
    // than a broken one.
    let Some(exe) = exe.to_str().filter(|s| !s.contains(['"', '\\', '`', '$', '%', '\n'])) else { return Ok(()) };
    let icons = data.join("icons/hicolor/scalable/apps");
    std::fs::create_dir_all(&icons)?;
    write_if_new(&icons.join(format!("{APP_ID}.svg")), crate::icon::SVG)?;

    let entry = data.join("applications").join(format!("{APP_ID}.desktop"));
    let exec = format!("Exec=\"{exe}\"");
    // Leave a working entry alone: you may have edited it.
    if std::fs::read_to_string(&entry).unwrap_or_default().lines().any(|l| l == exec) {
        return Ok(());
    }
    std::fs::create_dir_all(data.join("applications"))?;
    std::fs::write(
        &entry,
        format!(
            "[Desktop Entry]\nType=Application\nName=Locksmith Paradoxia\n\
             Comment=Learn how locks work, by feel\n{exec}\nIcon={APP_ID}\n\
             Terminal=false\nCategories=Game;Education;\nStartupWMClass={APP_ID}\n"
        ),
    )
}

fn write_if_new(path: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(());
    }
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_an_entry_keeps_edits_and_follows_the_game() {
        let dir = std::env::temp_dir().join(format!("locksmith-test-{}", std::process::id()));
        let entry = dir.join("applications/locksmith-paradoxia.desktop");
        let read = || std::fs::read_to_string(&entry).unwrap();
        register_in(&dir, Path::new("/my games/lock")).unwrap();
        assert!(read().contains("Exec=\"/my games/lock\"\n"));
        std::fs::write(&entry, read() + "# mine\n").unwrap();
        register_in(&dir, Path::new("/my games/lock")).unwrap();
        assert!(read().contains("# mine"));
        register_in(&dir, Path::new("/new/lock")).unwrap();
        assert!(read().contains("Exec=\"/new/lock\"\n"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
