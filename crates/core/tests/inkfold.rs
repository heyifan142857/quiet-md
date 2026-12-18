//! Use the production file scanner, separate from the legacy XML unit fixtures.
use fdl_core::{store::{Store, INTERNAL}, vfs::TestDir, model::Document};
use std::fs;

#[test]
fn mixed_directory_only_manages_markdown() {
    let scratch = TestDir::new("inkfold-mixed");
    let root = scratch.join("Inkfold");
    let dir = root.join("notes");
    fs::create_dir_all(&dir).unwrap();
    for name in ["a.md", "b.MARKDOWN", "c.mdown", "d.mdx"] {
        fs::write(dir.join(name), "你好\n").unwrap();
    }
    for name in ["other.txt", "db.sqlite", "board.excalidraw", "pic.png", "page.xml", "report.html", ".hidden.md"] {
        fs::write(dir.join(name), "untouched").unwrap();
    }
    fs::write(root.join("format.json"), "foreign").unwrap();
    let mut store = Store::open_library(root.clone()).unwrap();
    let entries = store.list();
    assert_eq!(entries.len(), 5);
    assert!(entries.iter().all(|e| e.meta.folder.is_some() || e.meta.markdown));
    assert!(store.open_local(&dir.join("other.txt")).is_err());
    let folder = entries.iter().find(|e| e.meta.folder.is_some()).unwrap().id.clone();
    assert!(store.rename(&folder, "moved").is_err());
    assert!(store.delete(&folder, None).is_err());
    assert_eq!(fs::read_to_string(dir.join("pic.png")).unwrap(), "untouched");
    assert_eq!(fs::read_to_string(root.join("format.json")).unwrap(), "foreign");
    assert!(root.join(INTERNAL).is_dir());
    assert!(!root.join(".quiet").exists());
    let id = store.create_from_in(&Document::default(), Some(&folder)).unwrap();
    assert_eq!(store.file_path(&id).unwrap().extension().unwrap(), "md");
    assert!(store.list().iter().any(|e| e.id == id && e.meta.markdown));
}

#[test]
fn edit_preserves_markdown_image_references_without_importing_them() {
    let root = TestDir::new("inkfold-references");
    let file = root.join("a.md");
    let refs = "![local](missing.png)\n\n![remote](https://example.invalid/a.png)";
    fs::write(&file, format!("first\n\n{refs}\n")).unwrap();
    let mut store = Store::open_at(root.to_path_buf()).unwrap();
    let id = store.list()[0].id.clone();
    let mut doc = store.load_for_edit(&id, false).unwrap();
    doc.blocks[0].text = fdl_core::model::RichText::plain("changed");
    store.save_editor(&id, &doc).unwrap();
    let saved = fs::read_to_string(file).unwrap();
    assert!(saved.contains("changed") && saved.contains(refs), "{saved}");
    assert!(!root.join(".assets").exists());
}

#[test]
fn colon_only_opens_a_command_in_normal_mode() {
    use fdl_core::editor::{core::Core, vim::{VimState, VimKey, VimViewCmd}};
    let mut c = Core::new(Document::default());
    let mut v = VimState::default();
    v.enter_normal(&mut c);
    assert_eq!(v.handle_key(&mut c, VimKey::char(':')).view_cmd, Some(VimViewCmd::CommandLine));
    v.handle_key(&mut c, VimKey::char('i'));
    assert!(!v.handle_key(&mut c, VimKey::char(':')).consumed);
}
