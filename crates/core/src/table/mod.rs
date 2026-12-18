//! Series filling for Markdown cells and old XML reference metadata.
pub mod fill;
pub mod field;
pub mod model;
pub mod order;
pub mod wire;
/// The block's default height in a page.
pub const DEFAULT_HEIGHT: f32 = 420.;

/// A table or column name the file can carry as it is: not empty, not one of
/// our bookkeeping names (`_fields`, `id`), nothing SQLite reserves.
pub fn sqlite_name_ok(n: &str) -> bool {
    let l = n.to_ascii_lowercase();
    !n.trim().is_empty() && n.trim() == n && !n.starts_with('_') && !l.starts_with("sqlite_") && l != "id" && !n.contains('\0')
}

/// A 数据表 block: which file, and which of its tables and views shows.
/// The data itself lives in the file (`.sqlite`), not in the page.
#[derive(Clone, Debug, PartialEq)]
pub struct TableRef {
    /// A standalone table's document id in the library. Page assets have no id.
    pub doc_id: Option<String>,
    /// Relative to the library (`.assets/<uuid>.sqlite`, or a standalone table's fallback path).
    pub src: String,
    /// The table and view shown, by name (None: the first).
    pub table: Option<String>,
    pub view: Option<String>,
    pub height: f32,
    /// Dragged wider or narrower than the text column, centred on it (None: the column's width).
    pub width: Option<f32>,
}

impl TableRef {
    pub fn new(src: impl Into<String>) -> Self { TableRef { doc_id: None, src: src.into(), table: None, view: None, height: DEFAULT_HEIGHT, width: None } }
}

/// A table file as the page the store hands out: its title and one 数据表 block showing it.
pub fn file_doc(title: &str, rel: &str) -> crate::model::Document {
    let mut doc = crate::model::Document::default();
    doc.title = crate::model::RichText::plain(title);
    doc.blocks = vec![crate::model::Block::new(crate::model::BlockKind::DataTable(TableRef::new(rel)), crate::model::RichText::default())];
    doc
}
