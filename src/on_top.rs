//! 窗口保持在最前 (#127): the "…" menu floats this window above other apps'
//! windows, like a sticky note, until it is turned off or the window closes;
//! on macOS and Windows alike, the menu only. Not remembered: a window left above
//! everything is easy to forget, so it is turned on each time.
use crate::app::Workspace;
use gpui::*;

/// The menu row's glyph, a layer in front of others (Nucleo LayerFront): the
/// pin is 置顶's, which pins a document, not the window.
pub const ICON: &str = "layer-front";

pub const SUPPORTED: bool = false;
pub fn set(_: &Window, _: bool) {}

impl Workspace {
    /// The "…" menu's switch.
    pub fn set_on_top(&mut self, on: bool, window: &Window, cx: &mut Context<Self>) {
        self.on_top = on;
        set(window, on);
        cx.notify();
    }
}
