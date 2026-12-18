//! The system pasteboard beyond what GPUI reads.

/// Devtools stand-in for the pasteboard: scripted tests
/// must not touch the shared system clipboard.
#[derive(Clone, Default)]
pub struct FakeClipboard {
    pub html: Option<String>,
    pub text: String,
    pub images: Vec<gpui::Image>,
}

pub static FAKE_CLIPBOARD: std::sync::Mutex<Option<FakeClipboard>> = std::sync::Mutex::new(None);

/// Plain text onto the clipboard, or a script's stand-in for it (devtools `clip`).
pub fn write_text(text: String, cx: &mut gpui::App) {
    match FAKE_CLIPBOARD.lock().unwrap().as_mut() {
        Some(f) => *f = FakeClipboard { text, ..Default::default() },
        None => cx.write_to_clipboard(gpui::ClipboardItem::new_string(text)),
    }
}

pub fn clipboard_html(item: Option<&gpui::ClipboardItem>) -> Option<String> {
    let html = item?.entries().iter().find_map(|e| match e {
        gpui::ClipboardEntry::String(s) => s.html.as_deref(),
        _ => None,
    })?;
    Some(fdl_core::clip_html::cf_html_page(html)).filter(|h| !h.trim().is_empty())
}

pub fn clipboard_source_url(item: Option<&gpui::ClipboardItem>) -> Option<String> {
    let html = item?.entries().iter().find_map(|e| match e {
        gpui::ClipboardEntry::String(s) => s.html.as_deref(),
        _ => None,
    })?;
    fdl_core::clip_html::cf_html_source(html).as_deref().and_then(web_page)
}

/// An `http(s)` address, trimmed.
fn web_page(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('\0');
    (s.starts_with("http://") || s.starts_with("https://")).then(|| s.to_string())
}

pub fn copied(text: String, xml: String, blocks: &[fdl_core::model::Block]) -> gpui::ClipboardItem {
    use fdl_core::clip_html::{blocks_to_html, html_page};
    let dir = crate::store::Store::active_dir();
    let s = gpui::ClipboardString::new(text).with_json_metadata(xml);
    let html = blocks_to_html(blocks, &dir);
    let html = html_page(&html);
    let entries = vec![gpui::ClipboardEntry::String(s.with_html(html))];
    gpui::ClipboardItem { entries }
}
