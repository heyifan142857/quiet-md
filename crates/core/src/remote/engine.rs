use super::{Error, Result};
use std::collections::BTreeSet;
use crate::vfs::{self, KindExt, PathExt};
use std::path::{Path, PathBuf};

/// GitHub refuses files past this (2.5): not uploaded, listed as unsyncable.
pub const TOO_LARGE: u64 = 100 * 1024 * 1024;
/// GitHub warns past this: listed so the interface can say so.
pub const LARGE: u64 = 50 * 1024 * 1024;
/// A first download's batches: files up to `BATCH_SMALL` come together, up to
/// `BATCH_BYTES` and `BATCH_COUNT` a request (and that much in memory); larger ones alone, in pieces.
pub const BATCH_SMALL: u64 = 8 << 20;
// The cloud fetches a batch in several requests side by side (`client::PARALLEL`), up to 32
// files and about 4 MB each: on a slow link (a phone at 50 KB/s) each still comes inside a
// request's time, and a batch cut short costs 16 MB, not the 64 MB that 0.2.1's phones fetched
// again and again and never got (stuck at 9%). A computer takes eight at once (32 MB in memory
// at most); a phone four; a browser six, where a batch is also one step of the page's sync and
// its pictures show once it is written: 12 MB (24 MB held a pictures library's first picture back ~25 s).
#[cfg(not(any(target_family = "wasm", target_os = "ios", target_os = "android")))]
pub const BATCH_BYTES: u64 = 32 << 20;
#[cfg(not(any(target_family = "wasm", target_os = "ios", target_os = "android")))]
pub const BATCH_COUNT: usize = 8 * 32;
#[cfg(any(target_os = "ios", target_os = "android"))]
pub const BATCH_BYTES: u64 = 16 << 20;
#[cfg(any(target_os = "ios", target_os = "android"))]
pub const BATCH_COUNT: usize = 200;
#[cfg(target_family = "wasm")]
pub const BATCH_BYTES: u64 = 12 << 20;
#[cfg(target_family = "wasm")]
pub const BATCH_COUNT: usize = 6 * 32;

// ------------------------------------------------------------ what is synced

/// The file an iCloud placeholder stands for: `.<name>.icloud` is `<name>`, its contents left in
/// iCloud ("Optimize Mac Storage", macOS 13 and earlier; later ones keep the name and fetch on read).
/// Never uploaded itself, and never taken as its file gone ([`scan`]).
pub fn placeholder(path: &str) -> Option<String> {
    let (dir, name) = path.rsplit_once('/').map_or(("", path), |(d, n)| (d, n));
    let real = name.strip_prefix('.')?.strip_suffix(".icloud").filter(|r| !r.is_empty())?;
    Some(if dir.is_empty() { real.to_string() } else { format!("{dir}/{real}") })
}

fn stub_of(path: &str) -> String {
    let (dir, name) = path.rsplit_once('/').map_or(("", path), |(d, n)| (d, n));
    if dir.is_empty() { format!(".{name}.icloud") } else { format!("{dir}/.{name}.icloud") }
}

/// Whether `path` (relative to the library, with `/`) is a file Quiet
/// manages and so goes to the remote (D10): what a folder lists or a page shows,
/// by the app's one list of file types (`crate::shown`: documents, and the pictures
/// and PDFs pages show wherever they are, an Obsidian vault's `attachments/` as much
/// as `.assets/`), `.assets/` but its thumbnails, and the shared parts of `.inkfold/`
/// (format, per-device metadata, trash, themes). Never the history (D3), locks,
/// temporary files, system litter, folders that never hold notes (`node_modules` …,
/// `shown::skips_name`) or anything in a folder of another app (`.git/`, `.obsidian/` …)
/// but an Obsidian vault's `.obsidian/app.json`: where the vault keeps attachments, and
/// what makes `![[…]]` look for them across the whole vault on the other device too.
pub fn synced(path: &str) -> bool {
    if placeholder(path).is_some() { return false }
    if let Some(dir) = marked_folder(path) { return !dir.split('/').any(|p| p.starts_with('.') || crate::shown::skips_name(p)) }
    let parts: Vec<&str> = path.split('/').collect();
    let name = parts[parts.len() - 1];
    if matches!(name, ".DS_Store" | "Thumbs.db" | "desktop.ini") || [".lock", ".tmp", ".sqlite-journal"].iter().any(|s| name.ends_with(s)) { return false }
    match parts[..] {
        [".gitignore"] => true,
        [".inkfold", "format.json"] => true,
        // FORMAT 5's whole file per device; FORMAT 6's shards in a folder per
        // device. Not a conversion's `<id>.tmp/` or the `<id>.json.single` it keeps.
        [".inkfold", "meta", file] => file.ends_with(".json"),
        [".inkfold", "meta", dev, file] => !dev.ends_with(".tmp") && file.ends_with(".json"),
        // Markdown pages' 评论, a folder per device (comments.md 3).
        [".inkfold", "comments", dev, file] => !dev.ends_with(".tmp") && file.ends_with(".json"),
        // FORMAT 5's shared trash index and the copy FORMAT 6 keeps of it are this computer's.
        [".inkfold", "trash", "index.json" | "index.json.v5"] => false,
        [".inkfold", "trash" | "themes", _, ..] => true,
        [".inkfold", ..] => false,
        [".assets", "thumbs", ..] => false,
        [".assets", _, ..] => false,
        [.., ".obsidian", "app.json"] => !parts[..parts.len() - 2].iter().any(|p| p.starts_with('.') || crate::shown::skips_name(p)),
        _ => !parts.iter().any(|p| p.starts_with('.') || crate::shown::skips_name(p)) && is_document(name),
    }
}

/// An empty folder goes to the remote as this file in it (`<folder>/.quiet-folder`, empty), so the
/// folder is there on every device: git and the cloud keep files, not folders. On disk there is
/// no such file ([`Dir`] lists one for each empty folder, writing it makes the folder, removing it
/// takes the folder away if it is still empty); builds before it skip the name (a dot), leaving
/// the remote's as it is.
pub const FOLDER_MARK: &str = ".quiet-folder";

/// Where `path` comes in a first download (`round`'s order, which the browser's fetching ahead
/// follows): the library's own records first, then pages and tables, pictures and attachments
/// ([`attachment`], in batches of their own) last, empty folders' marks after everything.
pub fn take_order(path: &str) -> (bool, bool, bool) { (marked_folder(path).is_some(), !path.starts_with(".inkfold/"), attachment(path)) }

/// The folder `path` marks ([`FOLDER_MARK`]), if it is one's mark.
pub fn marked_folder(path: &str) -> Option<&str> { path.strip_suffix(FOLDER_MARK)?.strip_suffix('/').filter(|d| !d.is_empty()) }

/// What a folder may hold and still be empty: what the system leaves (Finder's, Explorer's).
fn litter(name: &str) -> bool { matches!(name, ".DS_Store" | "Thumbs.db" | "desktop.ini") }


/// The library's marker: its layout version and its id, one library-wide value each; the one file
/// of `.inkfold/` every device has.
pub const FORMAT_FILE: &str = ".inkfold/format.json";

/// Whether two sides' `path` come together on their own, never as a conflict: the marker
/// ([`merge_format`]). Records of one from builds before that are dropped (`conflict`).
pub fn merges_itself(path: &str) -> bool { path == FORMAT_FILE }


/// A folder nothing under which is synced, so a scan need not go in.
fn skipped_dir(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    match parts[..] {
        [".inkfold", "meta", dev, ..] if dev.ends_with(".tmp") => true,
        [".inkfold"] | [".assets"] | [".inkfold", "meta" | "trash" | "themes" | "comments", ..] => false,
        [".assets", "thumbs", ..] => true,
        [".assets", ..] => false,
        // An Obsidian vault's settings, for its `app.json` alone.
        [.., ".obsidian"] => parts[..parts.len() - 1].iter().any(|p| p.starts_with('.') || crate::shown::skips_name(p)),
        _ => parts.iter().any(|p| p.starts_with('.') || crate::shown::skips_name(p)),
    }
}

/// A picture or attachment, in `.assets/` or wherever a page keeps it (an Obsidian vault's `attachments/`):
/// a first download brings them after the pages.
pub fn attachment(path: &str) -> bool { path.starts_with(".assets/") || crate::shown::is_attachment(path.rsplit('/').next().unwrap_or(path)) }

/// A document a folder lists (`shown::LIBRARY_FILES`, `.markdown` and `.mdown` too).
fn is_document(name: &str) -> bool { crate::shown::kind_of_name(name).is_some() }

/// The titles of the documents among `paths`, for a commit message
/// (`周报、提案 (MacBook)`): file names without extension, each once.
pub fn titles(paths: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in paths {
        let name = p.rsplit('/').next().unwrap_or(p);
        if p.split('/').any(|s| s.starts_with('.')) || !is_document(name) { continue }
        let title = name.rsplit_once('.').map_or(name, |(t, _)| t).to_string();
        if !out.contains(&title) { out.push(title) }
    }
    out
}

const GITIGNORE_START: &str = "# >>> Quiet.md（自动生成，请勿修改这一段）";
const GITIGNORE_END: &str = "# <<< Quiet.md";
/// What a clone of the repository should leave alone (2.4); mostly older
/// layouts' local files, since FORMAT 5 keeps them outside the library.
const GITIGNORE: &[&str] = &[
    ".inkfold/.lock", ".inkfold/index.json", ".inkfold/index.json.bak", ".inkfold/*.corrupt-*", ".inkfold/settings.json",
    ".inkfold/history/", ".inkfold/history-trash/", ".inkfold/before-folders-*/", ".inkfold/trash/index.json", ".inkfold/trash/index.json.v5", ".assets/thumbs/",
    ".inkfold/meta/*.json.single", ".inkfold/meta/*.tmp/", ".inkfold/moving/", ".inkfold/removed-assets/", ".inkfold/migration.json", ".inkfold/migration.json.rejected",
    "*.sqlite-journal", "*.tmp", ".DS_Store", "Thumbs.db",
];

/// `.inkfold/.gitignore`, written once when a library is made: `GITIGNORE`'s
/// rules for `.inkfold/` and for any folder, so a vault already in git (an
/// Obsidian one) keeps Quiet's local files out without a rule of its own.
pub fn quiet_gitignore() -> String {
    let rules = GITIGNORE.iter().filter_map(|r| r.strip_prefix(".inkfold/").or((!r.contains('/')).then_some(*r)));
    format!("# Quiet.md：本机文件，不进 git\n{}\n", rules.collect::<Vec<_>>().join("\n"))
}

/// `.gitignore` with Quiet's marked part put in or brought up to date;
/// everything outside the markers stays as the person wrote it.
pub fn gitignore(existing: &str) -> String {
    let block = format!("{GITIGNORE_START}\n{}\n{GITIGNORE_END}\n", GITIGNORE.join("\n"));
    let lines: Vec<&str> = existing.split_inclusive('\n').collect();
    let start = lines.iter().position(|l| l.trim_end().starts_with("# >>> Quiet.md"));
    let Some(start) = start else {
        if existing.is_empty() { return block }
        let sep = if existing.ends_with("\n\n") { "" } else if existing.ends_with('\n') { "\n" } else { "\n\n" };
        return format!("{existing}{sep}{block}");
    };
    // No end marker: the part runs to the end.
    let end = lines[start..].iter().position(|l| l.trim_end().starts_with(GITIGNORE_END)).map_or(lines.len(), |i| start + i + 1);
    format!("{}{block}{}", lines[..start].concat(), lines[end..].concat())
}

// ------------------------------------------------------------ the local folder

/// A file in the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    pub path: String,
    pub size: u64,
    /// Last modified, in nanoseconds since 1970; 0 when unknown.
    pub modified: u128,
}

/// The folder being synced, as sync sees it. Paths are relative, with `/`.
pub trait Folder {
    /// Every file that may be synced (it may list more; [`synced`] picks).
    fn list(&self) -> Result<Vec<Local>>;
    fn read(&self, path: &str) -> Result<Vec<u8>>;
    /// Whole or not at all, making the folders it needs.
    fn write(&self, path: &str, bytes: &[u8]) -> Result<()>;
    fn remove(&self, path: &str) -> Result<()>;
    fn exists(&self, path: &str) -> bool;
    /// Where it is on disk, if it is a folder there (`writers` names who wrote its files).
    fn root(&self) -> Option<&Path> { None }
    /// [`write`](Self::write) of contents that come in pieces: `fill` hands each to the
    /// writer it gets. A folder on disk writes them as they come (a large download).
    /// [`write`](Self::write) as one of a batch: whole or not at all, but not yet pushed to the
    /// disk; [`settle`](Self::settle) does that for the batch at once (a first download's).
    fn write_batched(&self, path: &str, bytes: &[u8]) -> Result<()> { self.write(path, bytes) }
    /// The files of a batch written with [`write_batched`](Self::write_batched) pushed to the disk together.
    fn settle(&self, _paths: &[String]) -> Result<()> { Ok(()) }
    fn write_parts(&self, path: &str, fill: &mut dyn FnMut(&mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()>) -> Result<()> {
        let mut all = vec![];
        fill(&mut |b| { all.extend_from_slice(b); Ok(()) })?;
        self.write(path, &all)
    }
}

/// A folder on disk. (The library's own writes go through `Store`; joining
/// that up is the next step.)
pub struct Dir(pub PathBuf);

fn local(path: &Path, e: std::io::Error) -> Error { Error::Local(format!("{}: {e}", path.display())) }

impl Dir {
    /// An empty folder's mark coming in ([`FOLDER_MARK`]): the folder, and no file. False for
    /// anything else (a mark with something in it is a file someone put there, kept as it is).
    fn make_folder(&self, path: &str, bytes: &[u8]) -> Result<bool> {
        let Some(d) = marked_folder(path).filter(|_| bytes.is_empty()) else { return Ok(false) };
        let d = self.0.join(d);
        vfs::create_dir_all(&d).map_err(|e| local(&d, e))?;
        Ok(true)
    }

    /// A file coming from the remote in the place of an iCloud placeholder: the placeholder goes
    /// first, or iCloud keeps both (`name 2`). Its file was unchanged here ([`scan`]), so what
    /// iCloud held is what the remote replaces.
    fn unstub(&self, path: &str) {
        let stub = self.0.join(stub_of(path));
        if stub.fs_is_file() { let _ = vfs::remove_file(&stub); }
    }
}

impl Folder for Dir {
    fn root(&self) -> Option<&Path> { Some(&self.0) }
    fn list(&self) -> Result<Vec<Local>> {
        fn walk(root: &Path, rel: &str, out: &mut Vec<Local>) -> Result<()> {
            let dir = if rel.is_empty() { root.to_path_buf() } else { root.join(rel) };
            let mut empty = !rel.is_empty();
            for e in vfs::read_dir(&dir).map_err(|e| local(&dir, e))? {
                let e = e.map_err(|e| local(&dir, e))?;
                if !e.file_name().to_str().is_some_and(litter) { empty = false }
                let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
                let path = if rel.is_empty() { name } else { format!("{rel}/{name}") };
                let kind = e.file_type().map_err(|e| local(&dir, e))?;
                if kind.is_symlink() { continue }
                if kind.fs_is_dir() {
                    if !skipped_dir(&path) { walk(root, &path, out)? }
                } else if let Ok(m) = e.metadata() {
                    let modified = m.modified().ok().and_then(|t| t.duration_since(web_time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
                    out.push(Local { path, size: m.len(), modified });
                }
            }
            // An empty folder: its mark, read every time (it is nothing to read).
            if empty { out.push(Local { path: format!("{rel}/{FOLDER_MARK}"), size: 0, modified: 0 }) }
            Ok(())
        }
        let mut out = vec![];
        walk(&self.0, "", &mut out)?;
        Ok(out)
    }

    fn read(&self, path: &str) -> Result<Vec<u8>> {
        let p = self.0.join(path);
        if let Some(d) = marked_folder(path) && !p.fs_exists() && self.0.join(d).fs_is_dir() { return Ok(vec![]) }
        vfs::read(&p).map_err(|e| local(&p, e))
    }

    fn write(&self, path: &str, bytes: &[u8]) -> Result<()> {
        if self.make_folder(path, bytes)? { return Ok(()) }
        let p = self.0.join(path);
        if let Some(dir) = p.parent() { vfs::create_dir_all(dir).map_err(|e| local(dir, e))? }
        self.unstub(path);
        crate::store::write_atomic(&p, bytes).map_err(|e| Error::Local(format!("{}: {e}", p.display())))
    }

    /// Ordered before its rename (a power cut leaves no file or the whole one, never a torn one),
    /// without waiting for the drive: that is `settle`'s, once for the batch.
    fn write_batched(&self, path: &str, bytes: &[u8]) -> Result<()> {
        if self.make_folder(path, bytes)? { return Ok(()) }
        let p = self.0.join(path);
        if let Some(dir) = p.parent() { vfs::create_dir_all(dir).map_err(|e| local(dir, e))? }
        self.unstub(path);
        crate::store::write_atomic_with(&p, bytes, false, crate::store::Flush::Ordered).map_err(|e| Error::Local(format!("{}: {e}", p.display())))
    }

    /// The batch's folders' entries ordered, then one full sync, which takes the drive's cache with it.
    /// Windows and the web have no folder sync (a folder doesn't open as a file there): each file
    /// was synced whole before its rename, and that is as far as it goes.
    #[cfg(not(unix))]
    fn settle(&self, _paths: &[String]) -> Result<()> { Ok(()) }
    #[cfg(unix)]
    fn settle(&self, paths: &[String]) -> Result<()> {
        let dirs: BTreeSet<PathBuf> = paths.iter().filter_map(|p| self.0.join(p).parent().map(Path::to_path_buf)).filter(|d| d.fs_is_dir()).collect();
        let sync = |d: &Path, flush| vfs::File::open(d).and_then(|f| crate::store::sync_file(&f, flush)).map_err(|e| local(d, e));
        for d in &dirs { sync(d, crate::store::Flush::Ordered)? }
        sync(&self.0, crate::store::Flush::Full)
    }

    fn write_parts(&self, path: &str, fill: &mut dyn FnMut(&mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()>) -> Result<()> {
        if marked_folder(path).is_some() {
            let mut all = vec![];
            fill(&mut |b| { all.extend_from_slice(b); Ok(()) })?;
            return self.write(path, &all)
        }
        let p = self.0.join(path);
        if let Some(dir) = p.parent() { vfs::create_dir_all(dir).map_err(|e| local(dir, e))? }
        self.unstub(path);
        // The remote's error (a piece that didn't come) stops the write and is the one returned.
        let mut failed = None;
        let r = crate::store::write_atomic_stream(&p, &mut |w| {
            match fill(&mut |b| w.write_all(b).map_err(|e| local(&p, e))) {
                Ok(()) => Ok(()),
                Err(e) => { failed = Some(e); Err(std::io::Error::other("stopped")) }
            }
        });
        if let Some(e) = failed { return Err(e) }
        r.map_err(|e| Error::Local(format!("{}: {e}", p.display())))
    }

    /// Folders left empty go too, unless they are to stay ([`FOLDER_MARK`]: written after the
    /// round's removals). A mark removed takes its folder if nothing but litter is left in it.
    fn remove(&self, path: &str) -> Result<()> {
        let p = self.0.join(path);
        if let Some(d) = marked_folder(path) && !p.fs_exists() {
            let d = self.0.join(d);
            let left: Vec<_> = vfs::read_dir(&d).into_iter().flatten().flatten().collect();
            if !left.iter().all(|e| e.file_name().to_str().is_some_and(litter)) { return Ok(()) }
            for e in left { let _ = vfs::remove_file(e.path()); }
        }
        self.unstub(path);
        match vfs::remove_file(&p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(local(&p, e)),
            _ => {}
        }
        let mut dir = p.parent();
        while let Some(d) = dir && d != self.0 && vfs::remove_dir(d).is_ok() { dir = d.parent() }
        Ok(())
    }

    fn exists(&self, path: &str) -> bool {
        self.0.join(path).fs_exists() || self.0.join(stub_of(path)).fs_is_file() || marked_folder(path).is_some_and(|d| self.0.join(d).fs_is_dir())
    }
}
