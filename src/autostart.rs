/// The argument the Run key and the autostart entry start Inkfold with.
pub const BACKGROUND: &str = "--background";

/// Whether this system has login items Inkfold can join: an XDG desktop.
pub fn supported() -> bool { imp::supported() }

/// What the system said last: read once a run (the settings page draws often), then what `set` made it.
static ON: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2);

/// Whether the system starts Inkfold at login.
pub fn enabled() -> bool {
    use std::sync::atomic::Ordering;
    match ON.load(Ordering::Relaxed) { 2 => { let on = imp::enabled(); ON.store(on as u8, Ordering::Relaxed); on } v => v == 1 }
}

/// Start Inkfold at login, or no longer.
pub fn set(on: bool) -> Result<(), String> {
    let r = imp::set(on);
    ON.store(2, std::sync::atomic::Ordering::Relaxed);
    r
}

/// Whether the system started this run at login: open no window then.
pub fn at_login() -> bool {
    static AT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AT.get_or_init(|| std::env::args().skip(1).any(|a| a == BACKGROUND))
}

mod imp {
    use std::path::PathBuf;

    fn entry() -> Option<PathBuf> { Some(dirs::config_dir()?.join("autostart").join("io.github.heyifan142857.Inkfold.desktop")) }

    /// The AppImage itself when run from one (its mount point changes each run), else this program.
    fn program() -> Option<PathBuf> { std::env::var_os("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok()) }

    pub fn supported() -> bool { entry().is_some() }

    /// An entry there not switched off (`Hidden=true`, as desktops do).
    pub fn enabled() -> bool {
        entry().and_then(|p| std::fs::read_to_string(p).ok()).is_some_and(|s| !s.lines().any(|l| l.trim() == "Hidden=true"))
    }

    pub fn set(on: bool) -> Result<(), String> {
        let path = entry().ok_or("XDG_CONFIG_HOME")?;
        if !on { return match std::fs::remove_file(&path) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()), _ => Ok(()) } }
        let exe = program().ok_or("current_exe")?;
        // Exec quotes the path (the desktop entry spec: `"`, `` ` ``, `$` and `\` escaped inside).
        let quoted: String = exe.to_string_lossy().chars().flat_map(|c| if matches!(c, '"' | '`' | '$' | '\\') { vec!['\\', c] } else { vec![c] }).collect();
        let text = format!("[Desktop Entry]\nType=Application\nName=Inkfold\nExec=\"{quoted}\" {}\nIcon=io.github.heyifan142857.Inkfold\nTerminal=false\nX-GNOME-Autostart-enabled=true\n", super::BACKGROUND);
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| e.to_string())
    }

}
