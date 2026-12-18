//! File access for the engine and the app. Desktop builds use the real file
//! system (`std::fs` re-exported as is); the web build (wasm32, the site's
//! live demo) keeps a library in memory, seeded from a bundle at startup, and
//! forgets edits on reload. In an agent's panel the memory is a mirror of the
//! user's real files behind a [`Backend`] (integrations/codex/PANEL.md): each
//! change under it is made there first, and a lock taken there.
//!
//! Path queries go through [`PathExt`] (`p.fs_exists()` for `p.exists()`, and
//! so on) and kinds through [`KindExt`], since `Path`'s own methods always ask
//! the real file system.

use std::io;
use std::path::{Path, PathBuf};

#[cfg(not(target_family = "wasm"))]
pub use std::fs::*;

// The calls that change a library tell `writers` who changed what (shadowing `std::fs`'s).
#[cfg(not(target_family = "wasm"))]
pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(p: P, contents: C) -> io::Result<()> {
    std::fs::write(p.as_ref(), contents)?;
    crate::writers::saw(crate::writers::Op::Write(p.as_ref().to_path_buf()));
    Ok(())
}
#[cfg(not(target_family = "wasm"))]
pub fn copy<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<u64> {
    let n = std::fs::copy(from, to.as_ref())?;
    crate::writers::saw(crate::writers::Op::Write(to.as_ref().to_path_buf()));
    Ok(n)
}
#[cfg(not(target_family = "wasm"))]
pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
    std::fs::rename(from.as_ref(), to.as_ref())?;
    crate::writers::saw(crate::writers::Op::Rename(from.as_ref().to_path_buf(), to.as_ref().to_path_buf()));
    Ok(())
}
#[cfg(not(target_family = "wasm"))]
pub fn remove_file<P: AsRef<Path>>(p: P) -> io::Result<()> {
    std::fs::remove_file(p.as_ref())?;
    crate::writers::saw(crate::writers::Op::Remove(p.as_ref().to_path_buf()));
    Ok(())
}
#[cfg(not(target_family = "wasm"))]
pub fn remove_dir_all<P: AsRef<Path>>(p: P) -> io::Result<()> {
    std::fs::remove_dir_all(p.as_ref())?;
    crate::writers::saw(crate::writers::Op::Remove(p.as_ref().to_path_buf()));
    Ok(())
}

#[cfg(target_family = "wasm")]
pub use mem::*;

/// `file.sync_all()`, which on Apple systems is F_FULLFSYNC: it waits for the drive's own cache and
/// queues behind every other writer on the device, tens of milliseconds a call when tests run side by
/// side (it was most of core's test time). Core's own tests simulate crashes rather than cut the power,
/// so there it stops at fsync(2), which still reports the errors a real sync would.
pub fn sync_all(file: &File) -> io::Result<()> {
    #[cfg(all(test, target_vendor = "apple"))]
    {
        use std::os::fd::AsRawFd;
        unsafe extern "C" { fn fsync(fd: i32) -> i32; }
        // SAFETY: the descriptor is `file`'s own and open.
        if unsafe { fsync(file.as_raw_fd()) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }
    #[cfg(not(all(test, target_vendor = "apple")))]
    file.sync_all()
}

/// Whether `path` is a placeholder whose contents are still only in the
/// cloud (iCloud's optimized storage, #406): reading it blocks until it is
/// downloaded, so nothing reads one on the main thread or in a background
/// scan; stat and listing a folder don't download. macOS: the stat flag
/// `SF_DATALESS`; false elsewhere. The one place that decides it (sync 1d
/// may ask the file provider instead, and Windows' RECALL_ON_DATA_ACCESS).
pub fn is_dataless(path: &Path) -> bool {
    #[cfg(test)]
    if DATALESS.with(|d| d.borrow().iter().any(|p| p == path)) { return true }
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        const SF_DATALESS: u32 = 0x4000_0000;
        std::fs::symlink_metadata(path).is_ok_and(|m| m.st_flags() & SF_DATALESS != 0)
    }
    #[cfg(not(target_os = "macos"))]
    { let _ = path; false }
}

#[cfg(test)]
thread_local! {
    /// Files this test treats as cloud-only placeholders.
    static DATALESS: std::cell::RefCell<Vec<std::path::PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Treat `path` as a cloud-only placeholder in this test thread (or no longer).
#[cfg(test)]
pub fn set_dataless(path: &Path, on: bool) {
    DATALESS.with(|d| { let mut d = d.borrow_mut(); d.retain(|p| p != path); if on { d.push(path.to_path_buf()); } });
}

pub trait PathExt {
    fn fs_exists(&self) -> bool;
    fn fs_try_exists(&self) -> io::Result<bool>;
    fn fs_is_dir(&self) -> bool;
    fn fs_is_file(&self) -> bool;
    fn fs_metadata(&self) -> io::Result<Metadata>;
    fn fs_symlink_metadata(&self) -> io::Result<Metadata>;
    fn fs_canonicalize(&self) -> io::Result<PathBuf>;
    fn fs_read_dir(&self) -> io::Result<ReadDir>;
    /// `is_absolute()`, which is false for every path on wasm32-unknown-unknown.
    fn fs_is_absolute(&self) -> bool;
}

impl PathExt for Path {
    fn fs_exists(&self) -> bool { metadata(self).is_ok() }
    fn fs_try_exists(&self) -> io::Result<bool> {
        match metadata(self) { Ok(_) => Ok(true), Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false), Err(e) => Err(e) }
    }
    fn fs_is_dir(&self) -> bool { metadata(self).map(|m| m.is_dir()).unwrap_or(false) }
    fn fs_is_file(&self) -> bool { metadata(self).map(|m| m.is_file()).unwrap_or(false) }
    fn fs_metadata(&self) -> io::Result<Metadata> { metadata(self) }
    fn fs_symlink_metadata(&self) -> io::Result<Metadata> { symlink_metadata(self) }
    fn fs_canonicalize(&self) -> io::Result<PathBuf> { canonicalize(self) }
    fn fs_read_dir(&self) -> io::Result<ReadDir> { read_dir(self) }
    fn fs_is_absolute(&self) -> bool { if cfg!(target_family = "wasm") { self.has_root() } else { self.is_absolute() } }
}

/// `is_dir` / `is_file` on metadata and entry kinds, named like [`PathExt`]'s
/// so one rename covers both.
pub trait KindExt {
    fn fs_is_dir(&self) -> bool;
    fn fs_is_file(&self) -> bool;
}
impl KindExt for Metadata {
    fn fs_is_dir(&self) -> bool { self.is_dir() }
    fn fs_is_file(&self) -> bool { self.is_file() }
}
impl KindExt for FileType {
    fn fs_is_dir(&self) -> bool { self.is_dir() }
    fn fs_is_file(&self) -> bool { self.is_file() }
}

/// `std::env::temp_dir()`; the web build has `/tmp` in memory (std panics there).
pub fn temp_dir() -> PathBuf {
    #[cfg(not(target_family = "wasm"))] { std::env::temp_dir() }
    #[cfg(target_family = "wasm")] { PathBuf::from("/tmp") }
}

/// A test's own folder under [`temp_dir`], removed with everything in it when the guard drops (a
/// failed test's too: unwinding drops it). Derefs to its path. `QUIET_KEEP_TEST_DIRS=1` keeps it and
/// prints where it is. Tests run all day on a shared machine, so none may leave its folder behind.
pub struct TestDir { root: PathBuf, path: PathBuf, owned: bool }
impl TestDir {
    /// `<temp>/<prefix>-<uuid>`, created.
    pub fn new(prefix: &str) -> TestDir {
        let root = temp_dir().join(format!("{prefix}-{}", uuid::Uuid::new_v4().simple()));
        create_dir_all(&root).expect("test folder");
        TestDir { path: root.clone(), root, owned: true }
    }
    /// `name` inside a fresh [`TestDir::new`], not created: what's put beside it
    /// (`with_extension`, a sibling) goes when the guard does.
    pub fn inside(prefix: &str, name: &str) -> TestDir { let mut d = TestDir::new(prefix); d.path = d.root.join(name); d }
    /// Takes over a folder made elsewhere (removed whole on drop).
    pub fn adopt(path: impl Into<PathBuf>) -> TestDir { let root = path.into(); TestDir { path: root.clone(), root, owned: true } }
    /// Another guard's folder (or one inside it), left for that guard to remove.
    pub fn alias(path: impl Into<PathBuf>) -> TestDir { let root = path.into(); TestDir { path: root.clone(), root, owned: false } }
    /// The same folder by its resolved path (`/private/var` for `/var`; on Windows in its ordinary form, not
    /// `\\?\C:\…`, as the app's own `top_folders::canonical` gives it), still removed on drop.
    #[cfg_attr(target_family = "wasm", allow(unused_mut))]
    pub fn canonical(mut self) -> TestDir {
        #[cfg(not(target_family = "wasm"))] if let Ok(p) = std::fs::canonicalize(&self.path) { self.path = crate::top_folders::plain(p); }
        self
    }
    pub fn path(&self) -> &Path { &self.path }
}
impl std::ops::Deref for TestDir { type Target = Path; fn deref(&self) -> &Path { &self.path } }
impl AsRef<Path> for TestDir { fn as_ref(&self) -> &Path { &self.path } }
impl AsRef<std::ffi::OsStr> for TestDir { fn as_ref(&self) -> &std::ffi::OsStr { self.path.as_os_str() } }
impl Drop for TestDir {
    fn drop(&mut self) {
        if !self.owned { return }
        if std::env::var_os("QUIET_KEEP_TEST_DIRS").is_some_and(|v| v == "1") { eprintln!("kept test folder {}", self.root.display()); return }
        // A library in it starts its history in the background: done first, or it puts the folder back.
        #[cfg(not(target_family = "wasm"))] crate::objects::settle(&self.root);
        #[cfg(not(target_family = "wasm"))] let _ = std::fs::remove_dir_all(&self.root);  // not `writers`' copy: nobody watches a test's end
        #[cfg(target_family = "wasm")] let _ = remove_dir_all(&self.root);
    }
}

/// `std::process::id()`, which panics in the browser.
pub fn process_id() -> u32 {
    #[cfg(not(target_family = "wasm"))] { std::process::id() }
    #[cfg(target_family = "wasm")] { 1 }
}

/// When the file at `path` was made and last changed, in unix seconds, for
/// an import to keep. Made: its creation time where the system keeps one
/// (macOS, Windows; Linux on file systems with statx), else the change time,
/// and never later than that (a copied file is made after its last change).
/// None in the web build, or when neither can be read.
pub fn file_times(path: &Path) -> Option<(u64, u64)> {
    #[cfg(not(target_family = "wasm"))] {
        let m = std::fs::metadata(path).ok()?;
        let secs = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
        let modified = m.modified().ok().and_then(secs)?;
        let made = m.created().ok().and_then(secs).unwrap_or(modified).min(modified);
        Some((made, modified))
    }
    #[cfg(target_family = "wasm")] { let _ = path; None }
}

/// When the file or folder at `path` was made, in unix seconds, where the
/// system keeps that (macOS, Windows; Linux on file systems with statx).
pub fn made_time(path: &Path) -> Option<u64> {
    #[cfg(not(target_family = "wasm"))] { std::fs::metadata(path).ok()?.created().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs()) }
    #[cfg(target_family = "wasm")] { let _ = path; None }
}

/// Set the change time of the file at `path` to unix second `secs`, as a
/// copy that keeps it (the web build: as its copy elsewhere had it, so a sync
/// knows the file unchanged without reading it again).
pub fn set_modified(path: &Path, secs: u64) -> io::Result<()> {
    #[cfg(not(target_family = "wasm"))] {
        std::fs::File::options().write(true).open(path)?.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs))
    }
    #[cfg(target_family = "wasm")] { mem::set_time(path, web_time::UNIX_EPOCH + std::time::Duration::from_secs(secs)) }
}

/// Whether `path` is a lazy file still being fetched (web build): the UI shows
/// it as loading, not missing. Always false on the desktop.
pub fn pending(path: &Path) -> bool {
    #[cfg(target_family = "wasm")] { mem::pending(path) }
    #[cfg(not(target_family = "wasm"))] { let _ = path; false }
}

/// A lazy file's pixel size, when whoever added it knew it (`mem::add_lazy_sized`): a picture is
/// laid out at it before it comes. None natively.
pub fn lazy_size(path: &Path) -> Option<(f32, f32)> {
    #[cfg(target_family = "wasm")] { mem::lazy_size(path) }
    #[cfg(not(target_family = "wasm"))] { let _ = path; None }
}

/// Whether `path` is a lazy file not fetched yet (web build), without starting
/// the fetch: a file that will be there once something shows it. Always false
/// on the desktop.
pub fn lazy(path: &Path) -> bool {
    #[cfg(target_family = "wasm")] { mem::lazy(path) }
    #[cfg(not(target_family = "wasm"))] { let _ = path; false }
}

/// Natively nothing is noted: `f` as it is (the web build's [`mem::unjournaled`]).
#[cfg(not(target_family = "wasm"))]
pub fn unjournaled<R>(f: impl FnOnce() -> R) -> R { f() }

#[cfg(target_family = "wasm")]
pub use mem::{add_lazy, finish_lazy, set_fetcher, lazy_under, lazy_url, journal, take_journal, unjournaled, set_loader, seed_backed, evict, Backend, set_backend, mirrored, seed_remote, apply_quietly};

/// Puts a file into the in-memory library (web build), creating its folders.
#[cfg(target_family = "wasm")]
pub fn seed(path: &Path, bytes: Vec<u8>) {
    if let Some(dir) = path.parent() { let _ = create_dir_all(dir); }
    let _ = write(path, bytes);
}

// Also built for the tests on the desktop, which try it directly (`mem::tests`).
