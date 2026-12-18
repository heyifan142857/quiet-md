# Inkfold architecture

Inkfold is a Linux desktop application. The Rust workspace contains the GPUI binary, the UI-independent document engine in `crates/core` and a vendored XIM decoder. The editor uses a tree of blocks in memory and stores notes as local Markdown. The desktop application does not start an online service.

## Storage and input

- `store` keeps metadata and history under `.inkfold/`. The default notebook lives under the system Documents folder. Personal settings use the XDG configuration directory and the top-level folder list uses the local application data directory.
- `local_files` accepts Markdown paths at startup and on subsequent single-instance launches. Files opened in place stay at their original path.
- `editor::vim` implements modal keys and `editor::ex` parses commands and edits through Core. GPUI owns input method activation, focus and file operations. Save and close commands use the ordinary workspace flush path. A failed flush prevents closing the tab.
- The internal DocxXML codec remains for compatibility and clipboard operations. It is independent of the file types listed in the notebook.

## Editing flow

1. On an edit event the view calls `core.checkpoint(kind)`. This takes an undo snapshot, increments `generation` and sets `dirty`. Consecutive typing in the same block coalesces when keystrokes are less than 700 ms apart.
2. A Core method updates `core.doc` and/or `core.sel`.
3. Choose the notification according to where the viewport should go:
   - Typing and navigation follow the caret. `Editor::changed()` calls `core.reveal_caret()` to unfold headings or list items hiding the selection and requests a scroll to the caret.
   - Actions on independent targets, such as toggling a checkbox or resizing a column, use `changed_preserving_viewport()` to preserve the caret, selection and viewport. If folding moves the caret to a heading, use `changed()` to reveal it.
   - Both paths emit `EditorEvent::Changed` for actual changes and refresh find results, the slash menu and the mention panel.
4. `Workspace` receives `Changed` and calls `schedule_save`. After 500 ms, `flush()` writes to disk. On failure the document stays unsaved, the top bar shows the error and the app prompts before switching documents, creating one or quitting. The dialog offers retry, reload from disk or save a recovery copy. Reload resets editor state across windows showing the document. Quit checks all windows again after each resolved conflict and waits while conflicts remain. If a save still fails during system shutdown, the app writes the body to local app data in `quiet-md/recovery/<library-id>/`. Reopening that library creates a new recovery document and preserves the original on disk.

## Undo

Each `Snapshot` holds a complete `Document`. A `VecDeque` retains up to 500 steps with an approximate 256 MB budget and a minimum of 20 steps even for long documents. During undo and redo, `keep_outside_history` preserves the current document icon and fold state. Every change, including folding, increments `generation` so rendering caches, the table of contents and word counts can detect stale results.

An edit group (`begin_group` … `end_group`) makes everything in between one step, however many checkpoints it takes and however slowly it is typed. Vim mode uses it so that one command, or one Insert together with the command that began it, undoes as a unit. Undo and redo inside a group leave it open but make its next edit record a fresh snapshot, and a cloned `Core` starts outside any group.

## Rendering and virtualization

- A GPUI `List` contains the title area (`Item::Header`), visible top-level blocks and the references section (`Item::Below`).
- Children of text, heading and list blocks get separate rows (`flattens`). Containers draw children within the container row.
- `sync_items` uses `hash_block` as the row key. It compares keys with the previous frame and uses `splice` on the interval between the unchanged prefix and suffix. Only changed rows need new height measurements.
- `hash_block` hashes text length. The list remeasures visible rows each frame. A same-length change such as applying ⌘B to a paragraph may leave an offscreen cached height temporarily stale. Hashing the text itself added about 3 ms per keystroke for a million-character document. See the measurements in the comments in `render.rs`.
- The scrollbar uses the vendored GPUI method `ListState::estimated_scroll_metrics` to estimate unmeasured rows from average row height. See vendor/PATCHES.md.
