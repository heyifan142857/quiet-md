use super::*;

fn ops(list: &[Op2]) -> Vec<(Op2, u64)> { list.iter().cloned().enumerate().map(|(i, o)| (o, i as u64 + 1)).collect() }
fn w(p: &str) -> Op2 { Op2::Write(p.into()) }

#[test]
fn agents_are_noted_and_quiets_own_saves_join_them() {
    let mut n = Notes::new();
    apply(&mut n, &ops(&[w("a.md"), w("b/c.md"), Op2::Rename("b".into(), "d".into())]), Some(("Codex", "r1")));
    assert_eq!(n["a.md"].by, "Codex");
    assert!(n["b"].gone && !n["d"].gone && n.contains_key("d/c.md") && !n.contains_key("b/c.md"));
    apply(&mut n, &ops(&[w("a.md"), w("mine.md"), Op2::Rename("d".into(), "e".into())]), None);
    assert!(n["a.md"].yours && n["a.md"].by == "Codex", "your save over an agent's change: both wrote it");
    assert!(!n.contains_key("mine.md"), "a file only you wrote isn't noted");
    assert!(n.contains_key("e/c.md") && n.contains_key("e") && !n.contains_key("d"), "a rename of yours carries the agent's notes along");
    apply(&mut n, &ops(&[Op2::Remove("e".into())]), Some(("Claude Code", "r2")));
    assert!(n["e"].gone && !n.contains_key("e/c.md"));
}


#[test]
fn notes_have_a_ceiling() {
    let mut n = Notes::new();
    let many: Vec<Op2> = (0..MAX + 5).map(|i| w(&format!("f{i}.md"))).collect();
    apply(&mut n, &ops(&many), Some(("Codex", "")));
    assert_eq!(n.len(), MAX);
    assert!(!n.contains_key("f0.md") && n.contains_key(&format!("f{}.md", MAX + 4)));
}

/// A big move past the ceiling is cut down in one go, not one search per note.
#[test]
fn thirty_thousand_notes_are_cut_to_the_ceiling_at_once() {
    let mut n = Notes::new();
    let many: Vec<Op2> = (0..30_000).map(|i| w(&format!("d/f{i}.md"))).collect();
    let started = std::time::Instant::now();
    apply(&mut n, &ops(&many), Some(("Codex", "")));
    apply(&mut n, &ops(&[Op2::Rename("d".into(), "e".into())]), Some(("Codex", "")));
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_secs(1), "{took:?}");
    assert_eq!(n.len(), MAX);
    assert!(n.keys().filter(|k| k.starts_with("e/")).count() >= MAX - 2, "the move carried them");
}

/// What Quiet's own saves change: a noted file, or a folder holding one; nothing else.
#[test]
fn quiets_own_saves_affect_only_noted_files() {
    let mut n = Notes::new();
    apply(&mut n, &ops(&[w("a.md"), w("b/c.md"), w("bb.md")]), Some(("Codex", "")));
    let mine = |o: Op2| affects(&n, &[(o, 9)]);
    assert!(mine(w("a.md")) && mine(Op2::Remove("b".into())) && mine(Op2::Rename("b/c.md".into(), "x.md".into())));
    assert!(!mine(w("z.md")) && !mine(Op2::Remove("b/d".into())) && !mine(Op2::Rename("bbb".into(), "y".into())) && !mine(Op2::Remove("a".into())));
    apply(&mut n, &ops(&[w("a.md")]), None);
    assert!(!affects(&n, &[(w("a.md"), 9)]), "marked yours already");
}

/// What a save in Quiet costs with 20,000 notes kept (`cargo test --release -- --ignored --nocapture writers_flush_cost`).
#[test]
#[ignore]
fn writers_flush_cost() {
    let dir = crate::vfs::TestDir::new("quiet-writers-cost");
    std::fs::create_dir_all(&dir).unwrap();
    let lib = format!("cost-{}", uuid::Uuid::new_v4().simple());
    let mut n = Notes::new();
    apply(&mut n, &ops(&(0..MAX).map(|i| w(&format!("项目/文档 {i}.xml"))).collect::<Vec<_>>()), Some(("Claude Code", "abc123def456")));
    save(&lib, n);
    watch(&dir, &lib);
    let page = dir.join("我的页面.xml");
    let round = || { crate::vfs::write(&page, "<p/>").unwrap(); flush(&dir); };
    round();
    let k = 200;
    let t = std::time::Instant::now();
    for _ in 0..k { round() }
    let with = t.elapsed() / k;
    let bare = std::time::Instant::now();
    for _ in 0..k { unrecorded(|| crate::vfs::write(&page, "<p/>")).unwrap(); }
    let bare = bare.elapsed() / k;
    // As it was: the whole file read and parsed, copied and compared each save.
    let t = std::time::Instant::now();
    for _ in 0..20 { let a: Notes = serde_json::from_slice(&std::fs::read(file(&lib)).unwrap()).unwrap(); let b = a.clone(); assert_eq!(a, b); }
    let old = t.elapsed() / 20;
    eprintln!("save with {MAX} notes: {with:?} (write alone {bare:?}); reading them each time took {old:?}");
    ROOTS.lock().unwrap().retain(|r| r.dir != *dir);
    let _ = std::fs::remove_file(file(&lib));
    let _ = std::fs::remove_dir_all(&dir);
}
