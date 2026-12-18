//! 系统托盘 (Windows, Linux): closing the last window leaves Inkfold running behind an icon there,
//! cloud sync, the update check and the folders' watch going on; macOS keeps running after ⌘W anyway
//! (main.rs). A click on the icon brings the last window back (a new main window when none is
//! open); its menu has 打开 Inkfold, 新建文档, 重启以更新 once a package is ready (update.rs) and
//! 退出 Inkfold, which with Ctrl+Q is the only way out. 设置 › 通用's switch
//! (`close_to_tray`, on by default) puts the icon up or takes it down; the first time a window
//! closes into it a notice says where Inkfold went, once.
//!
//! Windows: Shell_NotifyIcon on a hidden window of its own, on the main thread (whose message loop
//! is GPUI's); a restarted Explorer gets the icon back (`TaskbarCreated`). The installer's
//! CloseApplications reaches the process through GPUI's hidden top-level window (WM_ENDSESSION).
//! Linux: a StatusNotifierItem over D-Bus (ksni). Where no tray host answers (GNOME without the
//! AppIndicator extension), or it goes away, there is no icon and closing the last window quits,
//! leaving nothing unseen running.

#![cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]

use gpui::App;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd { Open, NewDoc, Quit }

/// The icon is up.
static SHOWN: AtomicBool = AtomicBool::new(false);
/// Picked on the icon (from the tray's thread on Linux), for `init`'s loop, and its waker.
static PICKED: std::sync::Mutex<(Vec<Cmd>, Option<std::task::Waker>)> = std::sync::Mutex::new((Vec::new(), None));

/// Whether this system has a tray Inkfold uses.
pub const SUPPORTED: bool = cfg!(any(windows, target_os = "linux"));

/// Closing the last window leaves Inkfold running here (the icon is up and the switch on).
pub fn keeps_running() -> bool { SHOWN.load(Ordering::Acquire) && crate::settings::prefs().close_to_tray }

fn send(cmd: Cmd) {
    let Ok(mut p) = PICKED.lock() else { return };
    p.0.push(cmd);
    if let Some(w) = p.1.take() { w.wake() }
}

fn picked() -> impl std::future::Future<Output = Vec<Cmd>> {
    std::future::poll_fn(|cx| {
        let Ok(mut p) = PICKED.lock() else { return std::task::Poll::Pending };
        if p.0.is_empty() { p.1 = Some(cx.waker().clone()); std::task::Poll::Pending } else { std::task::Poll::Ready(std::mem::take(&mut p.0)) }
    })
}

/// Puts the icon up (when the switch is on) and carries out what is picked on it. Not in a script.
pub fn init(cx: &mut App) {
    if !SUPPORTED || crate::devtools::scripted() { return }
    cx.spawn(async |cx| loop {
        for cmd in picked().await { cx.update(|cx| handle(cmd, cx)); }
    }).detach();
    // Gone with the process, not left as a ghost until the pointer passes over it.
    cx.on_app_quit(|_| { take_down(); async {} }).detach();
    sync();
}

/// The icon follows 设置 › 通用's switch.
pub fn sync() {
    if !SUPPORTED || crate::devtools::scripted() { return }
    let want = crate::settings::prefs().close_to_tray;
    if want && !SHOWN.load(Ordering::Acquire) {
        let up = imp::add();
        crate::logging::write(if up { "tray: icon up" } else { "tray: no system tray; closing the last window quits" });
        SHOWN.store(up, Ordering::Release);
    } else if !want { take_down() }
}

fn take_down() {
    if SHOWN.swap(false, Ordering::AcqRel) { imp::remove() }
}


/// The last window closed and Inkfold stays: the first time, a notice says where it went.
pub fn left_running(cx: &mut App) {
    let mut p = crate::settings::prefs();
    if p.tray_hinted { return }
    p.tray_hinted = true;
    if let Err(e) = crate::settings::save(&p) { crate::logging::write(&format!("tray: {e}")) }
    use crate::settings::tr;
    notify(tr("Inkfold 仍在后台运行", "Inkfold is still running"), tr("可在系统托盘中找到。", "You can find it in the system tray."), cx);
}

/// A notice from the tray: Windows' balloon (a toast on Windows 10 and 11) from the icon, else the system's notification.
pub fn notify(title: &str, body: &str, cx: &mut App) {
    if SHOWN.load(Ordering::Acquire) && imp::notice(title, body) { return }
    #[cfg(not(any(target_family = "wasm", target_os = "ios", target_os = "android")))]
    cx.show_system_notification(gpui::SystemNotification { tag: "quiet-tray".into(), title: title.to_string().into(), body: body.to_string().into(), actions: vec![] });
    let _ = cx;
}

fn handle(cmd: Cmd, cx: &mut App) {
    match cmd {
        Cmd::Open => crate::local_files::show_app(cx),
        Cmd::NewDoc => {
            crate::local_files::show_app(cx);
            // Once the window has listed its folders: a document needs one to go in.
            cx.spawn(async |cx| {
                for _ in 0..200 {
                    let done = cx.update(|cx| {
                        let Some(w) = crate::local_files::front_window(cx) else { return true };
                        w.update(cx, |ws, window, cx| { if ws.starting() { return false } ws.new_doc(window, cx); true }).unwrap_or(true)
                    });
                    if done { return }
                    cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
                }
            }).detach();
        }
        Cmd::Quit => crate::app::quit(cx),
    }
}

/// The menu's items, in order: (command, label). 重启以更新 only while a package waits.
fn items() -> Vec<(Cmd, &'static str)> {
    use crate::settings::tr;
    let mut v = vec![(Cmd::Open, tr("打开 Inkfold", "Open Inkfold")), (Cmd::NewDoc, tr("新建文档", "New Document"))];
    v.push((Cmd::Quit, tr("退出 Inkfold", "Quit Inkfold")));
    v
}


#[cfg(target_os = "linux")]
mod imp {
    use super::{Cmd, items, send};
    use ksni::blocking::TrayMethods;

    struct Tray;
    static HANDLE: std::sync::Mutex<Option<ksni::blocking::Handle<Tray>>> = std::sync::Mutex::new(None);


    impl ksni::Tray for Tray {
        fn id(&self) -> String { "inkfold".into() }
        fn title(&self) -> String { "Inkfold".into() }
        fn icon_name(&self) -> String { crate::APP_ID.into() }
        fn tool_tip(&self) -> ksni::ToolTip { ksni::ToolTip { title: "Inkfold".into(), ..Default::default() } }
        fn activate(&mut self, _x: i32, _y: i32) { send(Cmd::Open) }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            let mut v = vec![];
            for (cmd, label) in items() {
                if cmd == Cmd::Quit { v.push(ksni::MenuItem::Separator) }
                v.push(ksni::menu::StandardItem { label: label.into(), activate: Box::new(move |_: &mut Self| send(cmd)), ..Default::default() }.into());
            }
            v
        }
        // The panel's tray went away: no icon now, so closing the last window quits.
        fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool {
            super::SHOWN.store(false, std::sync::atomic::Ordering::Release);
            false
        }
    }

    pub fn add() -> bool {
        match Tray.spawn() {
            Ok(h) => { if let Ok(mut s) = HANDLE.lock() { *s = Some(h) } true }
            Err(e) => { crate::logging::write(&format!("tray: {e}")); false }
        }
    }

    pub fn remove() {
        if let Some(h) = HANDLE.lock().ok().and_then(|mut s| s.take()) { let _ = h.shutdown(); }
    }


    /// The system's notification does it.
    pub fn notice(_title: &str, _body: &str) -> bool { false }
}
