#![recursion_limit = "512"]

pub(crate) const APP_ID: &str = "io.github.heyifan142857.Inkfold";

mod app;
mod conflict;
mod big_alloc;
#[global_allocator]
static ALLOC: big_alloc::Alloc = big_alloc::Alloc;
mod shared_store;
mod quick_note;
mod assets;
mod clipboard;
mod devtools {
    pub static RENDER_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    pub fn scripted() -> bool { crate::selftest::active() }
    pub fn mark(_: &str) {}
    pub fn start(_: &mut gpui::Window, _: &mut gpui::App) {}
    pub fn opened(_: &mut gpui::Window, _: &mut gpui::App) {}
    pub fn parked(options: gpui::WindowOptions, _: &gpui::App) -> gpui::WindowOptions { options }
    pub fn take_pick() -> Option<Vec<std::path::PathBuf>> { None }
    pub fn file_drag() -> bool { false }
    pub fn rows_begin(_: &gpui::Window) {}
    pub fn row_probe(_: impl Into<gpui::SharedString>) -> Option<gpui::AnyElement> { None }
    pub fn anchor_probe(_: impl Into<gpui::SharedString>) -> Option<gpui::AnyElement> { None }
    pub fn frame_begin() {}
    pub fn frame_probe() -> Option<gpui::AnyElement> { None }
    pub fn span(_: &'static str) -> Option<()> { None }
    pub fn parks() -> bool { false }
    pub fn hide_cursor(cx: &mut gpui::App) { cx.hide_cursor_until_mouse_moves(); }
    pub fn before_windows() {}
}
mod design;
mod disk_watch;
mod disk_poll;
mod docinfo;
mod copy_path;
mod docmenu;
mod editor;
mod emoji_style;
mod highlight;
mod history;
mod history_folder;
mod folder_page;
mod input;
mod logging;
mod modes;
mod spelling;
mod typewriter;
mod zoom;
mod nav_history;
mod native_header;
mod mermaid;
mod on_top;
mod focus;
mod regions;
mod tree_keys;
mod page_keys;
mod reduce_motion;
mod search;
mod phone;
mod phone_nav;
mod selftest {
    pub fn active() -> bool { false }
    pub fn start(_: &mut gpui::Window, _: &mut gpui::App) {}
}
mod sidebar;
mod sidebar_slide;
mod local_files;
mod loading;
mod local_folders;
mod external_link;
mod single_instance;
mod tray;
mod autostart;
mod sidebar_drag;
mod sidebar_drop;
mod folder_card;
mod folders;
mod file_history;
mod pin_drag;
mod settings;
mod tabs;
mod restore;
mod templates;
mod l10n;
mod themes;
mod fonts;
mod font_classes;
mod font_downloads;
mod home_shortcuts;
mod shortcuts;
#[allow(dead_code, unused_imports)]
mod feishu_theme;
#[allow(dead_code, unused_imports)]
mod editor_theme;
#[allow(dead_code, unused_imports)]
mod editor_ui;
mod theme;
mod transfer;
mod trash;
mod tree;
mod entries;
mod tree_writes;
mod ui;

use fdl_core::{docxml, lang, markdown, model, palette, paste, store, time};

use gpui::*;


/// The main window's options: at `at`, else at the remembered spot on its own
/// display, clamped into the work area.
pub(crate) fn main_window_options(scripted: bool, at: Option<Bounds<Pixels>>, cx: &mut App) -> WindowOptions {
    // Scripted dev runs must not steal keyboard focus from whatever the
    // user is typing into.
    let (display_id, mut bounds) = match at { Some(at) => (None, at), None => quick_note::main_window_bounds(cx) };
    let maximized = at.is_none() && quick_note::main_window_maximized(cx);
    // A half-point origin (an odd leftover height) makes AppKit grow the
    // window by a point when it aligns the frame to pixels.
    bounds.origin = bounds.origin.map(|v| v.round());
    WindowOptions {
        window_bounds: Some(if maximized { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) }),
        // The frame is measured from that display's own top-left corner, so the
        // window has to be opened on it: anywhere else that number means
        // somewhere on another screen (#253).
        display_id,
        window_background: crate::theme::window_background(),
        app_id: Some(crate::APP_ID.into()),
        window_decorations: Some(WindowDecorations::Client),
        titlebar: Some(TitlebarOptions {
            title: Some("Inkfold".into()),
            appears_transparent: false,
            traffic_light_position: Some(crate::focus::lights_at()),
        }),
        window_min_size: Some(size(px(app::DOC_MIN_W), px(480.))),
        // AppKit does not drag from the transparent title bar: the app marks its
        // own drag areas (ui::TitleBarExt) and moves the window itself.
        app_owns_titlebar_drag: true,
        // GPUI caps a window at 30 frames a second in Low Power Mode by default, and scrolling
        // stutters (#655). Frames are drawn only when something changes, so this costs nothing
        // while idle; the cap for inactive windows and the one under thermal pressure stay.
        low_power_frame_interval: None,
        focus: !scripted,
        ..Default::default()
    }
}

/// The main window, at `at` or else the remembered spot.
pub(crate) fn open_main_window(scripted: bool, at: Option<Bounds<Pixels>>, cx: &mut App) {
    let options = devtools::parked(main_window_options(scripted, at, cx), cx);
    cx.open_window(options, |window, cx| {
        devtools::start(window, cx);
        selftest::start(window, cx);
        cx.new(|cx| app::Workspace::new(window, cx))
    })
    .expect("open window");
}

/// Everything that needs the library, then the main window.
/// `opening` hands over the top-level folders: the desktop's waits for its thread.
fn start(_existed: bool, scripted: bool, background: bool, opening: impl FnOnce() -> (fdl_core::top_folders::TopFolders, Option<(std::path::PathBuf, anyhow::Error)>), incoming: local_files::Incoming, cx: &mut App) {
    shortcuts::init(cx);
    // No top-level folder is fatal: one that can't be opened shows as such in the sidebar.
    let (tops, failed) = opening();
    cx.set_global(shared_store::SharedStore::with_top_folders(tops));
    // The top-level folder in front brings its own look (W21).
    settings::top_switched(cx);
    quick_note::install(cx, !scripted);
    app::set_menus(cx);
    devtools::before_windows();
    // Started at login (autostart, #486): no window, only the tray icon or the Dock, unless something
    // needs saying (the library couldn't be made) or there is nowhere else to find it (no tray).
    let quiet = background && failed.is_none() && tray::keeps_running();
    if quiet { logging::write("started at login: no window") }
    // Started to open files too: they come in its tabs once it has listed its folders (`Incoming::deliver`).
    else { open_main_window(scripted, None, cx) }
    // A synced library (or one used elsewhere) moves to real folders only once the user agrees.
    if let store::MigrationState::NeedsConsent(r) = store::Store::migration_state(&store::Store::active_dir()) && settings::migrate_ask_due()
        && let Some(ws) = cx.windows().into_iter().find_map(|w| w.downcast::<app::Workspace>()) {
        let _ = ws.update(cx, |w, _, cx| { w.confirm = Some(app::Confirm::Migrate(r)); cx.notify(); });
    }
    if let Some((at, err)) = failed && let Some(ws) = cx.windows().into_iter().find_map(|w| w.downcast::<app::Workspace>()) {
        let _ = ws.update(cx, |w, _, cx| { w.confirm = Some(local_folders::library_failed(at, &err)); cx.notify(); });
    }
    incoming.deliver(cx);
    local_folders::follow_folder_list(cx);
}

/// Fonts, keys, preferences and theme: the same for the desktop and the web build.
pub(crate) fn init_app(cx: &mut App) {
    // The editor and fields hide the pointer themselves while typing
    // (`pointer_hidden`); GPUI would also hide it for shortcuts.
    cx.set_cursor_hide_mode(CursorHideMode::Never);
    editor::emoji::load_font(cx);
    editor::math::load_fonts(cx);
    input::bind_keys(cx);
    editor::keymap::bind_keys(cx);
    app::bind_keys(cx);
    regions::bind_keys(cx);
    settings::load();
    settings::apply_appearance(&settings::prefs().appearance);
    settings::sync_dark(cx);
    themes::load(&settings::prefs().theme_id(), false, || cx.text_system().all_font_names());
    emoji_style::init(cx);
    settings::check_fonts(cx);
    cx.observe_global::<font_downloads::Changed>(settings::font_changed).detach();
}


fn main() {
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--version") { println!(concat!("Inkfold ", env!("CARGO_PKG_VERSION"))); return }
    logging::init();
    let scripted = devtools::scripted();
    // Markdown files opened from the file manager or the command line are edited in place.
    let incoming = local_files::Incoming::from_args();
    // Windows and Linux start a copy for each file opened: the one running takes them (#436).
    if !scripted {
        // Started with nothing (the Start menu, a second launch), it brings the running copy's window forward,
        // which may be only an icon in the tray.
        let handoff = incoming.handoff();
        // Started at login while one runs (it was started by hand first): nothing to show.
        let nothing = if autostart::at_login() { single_instance::HERE } else { single_instance::SHOW };
        if single_instance::hand_over(&if handoff.is_empty() { vec![nothing.into()] } else { handoff }) { return }
        single_instance::listen();
    }
    let root = store::Store::legacy_dir();
    let fixed = std::env::var_os("QUIET_MD_HOME").is_some();
    logging::write(&format!("library {}", root.display()));
    let existed = (!fixed && fdl_core::top_folders::TopFolders::list_file().is_file()) || root.join(store::INTERNAL).is_dir();
    let first = !existed && !scripted && !fixed;
    let opening = std::thread::spawn(move || {
        let mut failed = None;
        if first && let Err(err) = std::fs::create_dir_all(&root).map_err(anyhow::Error::from) {
            // First launch refused in Documents (#660: Windows' 受控文件夹访问, an antivirus) opens anyway and
            // asks where else (`Confirm::LibraryFailed`); nothing is written down, so the next launch tries again.
            if !first { logging::fatal(&format!("无法初始化文档库 / Could not set up the library at {}", root.display()), &err) }
            logging::write(&format!("ERROR could not set up the library at {}: {err:#}", root.display()));
            failed = Some((root.clone(), err));
        }
        let mut tops = fdl_core::top_folders::TopFolders::load();
        // First launch's library is a top-level folder even beside a list older builds left.
        if first && failed.is_none() { let _ = tops.add(&root); }
        (tops, failed)
    });
    // Whether closing the last window quits is decided below (on_window_closed: macOS and the tray keep running).
    let app = platform_application().with_assets(assets::Assets).with_quit_mode(gpui::QuitMode::Explicit);
    let urls = incoming.clone();
    app.on_open_urls(move |u| urls.push_urls(u));
    let launch = move |cx: &mut App| {
        init_app(cx);
        // The settings may have been read before the system could take the long-press items.
        home_shortcuts::install();
        let quick_enabled = !scripted;

        let background = !scripted && autostart::at_login();
        // Before `start`: whether there is a tray decides whether a login start opens a window.
        tray::init(cx);
        start(existed, scripted, background, move || opening.join().unwrap_or_else(|e| std::panic::resume_unwind(e)), incoming, cx);
        cx.on_window_closed(move |cx, _| {
            if !cx.windows().is_empty() { return }
            // Windows and Linux: on in the tray, unless switched off or there is no tray (tray.rs).
            if quick_enabled && tray::keeps_running() { tray::left_running(cx) } else { cx.quit() }
        })
        .detach();
        if !scripted && !background {
            cx.activate(true);
        }
    };
    app.run(launch);
    devtools::mark("ran");
}

/// This system's GPUI application.
pub(crate) fn platform_application() -> Application {
    gpui_platform::application()
}
