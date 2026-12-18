//! Vim's command line. Paths, shell commands and scripting are deliberately unsupported.
use super::core::{Core, EditKind, Pos, Selection, TITLE};
use crate::find::{MAX_HITS, replace_in};

#[derive(Debug, PartialEq)]
pub enum Command {
    Write, Quit, WriteQuit, NoHighlight, Help,
    Substitute { all: bool, pattern: String, replacement: String, global: bool, insensitive: bool },
}

fn part(s: &str, required: bool) -> Result<(String, &str), &'static str> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '/' => return Ok((out, chars.as_str())),
            '\\' => match chars.next() {
                Some('/') => out.push('/'),
                Some(next) => { out.push('\\'); out.push(next); }
                None => return Err("Incomplete escape"),
            },
            _ => out.push(c),
        }
    }
    if required { Err("Missing /") } else { Ok((out, "")) }
}

pub fn parse(input: &str) -> Result<Command, &'static str> {
    let s = input.trim_start();
    match s.trim_end() {
        "w" | "write" => Ok(Command::Write),
        "q" | "quit" => Ok(Command::Quit),
        "wq" | "x" => Ok(Command::WriteQuit),
        "noh" | "nohlsearch" => Ok(Command::NoHighlight),
        "help" | "h" => Ok(Command::Help),
        _ => {
            let all = s.starts_with('%');
            let rest = s.strip_prefix('%').unwrap_or(s).strip_prefix("s/").ok_or("Unknown command")?;
            let (pattern, rest) = part(rest, true)?;
            if pattern.is_empty() { return Err("Empty pattern") }
            let (replacement, flags) = part(rest, false)?;
            if !flags.trim_end().chars().all(|c| matches!(c, 'g' | 'i')) { return Err("Unsupported flag") }
            Ok(Command::Substitute { all, pattern, replacement, global: flags.contains('g'), insensitive: flags.contains('i') })
        }
    }
}

fn expand(caps: &regex::Captures<'_>, template: &str) -> String {
    let mut chars = template.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '&' => out.push_str(&caps[0]),
            '\\' => match chars.next() {
                Some(n @ '0'..='9') => if let Some(m) = caps.get(n as usize - '0' as usize) { out.push_str(m.as_str()); },
                Some(c) => out.push(c),
                None => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    out
}

impl Core {
    /// Match logical lines including folded text. Plan every edit before taking one undo snapshot.
    pub fn substitute(&mut self, cmd: &Command) -> Result<usize, &'static str> {
        let Command::Substitute { all, pattern, replacement, global, insensitive } = cmd else { return Err("Expected :s") };
        let re = regex::RegexBuilder::new(pattern).case_insensitive(*insensitive).size_limit(1 << 22)
            .build().map_err(|_| "Invalid regular expression")?;
        let pos = self.sel.head;
        let mut edits = vec![];
        let mut bytes = 0;
        self.doc.for_each_block(|b| {
            if !b.kind.has_text() || (!all && b.id != pos.block) || edits.len() > MAX_HITS { return }
            let objects: Vec<_> = b.text.spans().filter_map(|(r, m)| m.inline.is_some().then_some(r)).collect();
            let mut base = 0;
            for line in b.text.text.split('\n') {
                let end = base + line.len();
                if *all || (base..=end).contains(&pos.offset) {
                    for caps in re.captures_iter(line) {
                        let m = caps.get(0).unwrap();
                        let range = base + m.start()..base + m.end();
                        if objects.iter().any(|r| r.start < range.end && r.end > range.start) { continue }
                        let new = expand(&caps, replacement);
                        bytes += new.len();
                        edits.push((b.id, range, new));
                        if edits.len() > MAX_HITS || bytes > 32 * 1024 * 1024 { return }
                        if !global { break }
                    }
                }
                base = end + 1;
            }
        });
        if edits.len() > MAX_HITS || bytes > 32 * 1024 * 1024 { return Err("Too many replacements") }
        let Some((id, r, _)) = edits.first() else { return Err("Pattern not found") };
        let target = Pos::new(*id, r.start);
        let n = edits.len();
        self.checkpoint(EditKind::Other);
        for (id, r, new) in edits.into_iter().rev() {
            if let Some(t) = self.text_mut(id) { replace_in(t, r, &new, id == TITLE); }
        }
        self.sel = Selection::caret(target);
        self.reveal_caret();
        self.fix_selection();
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse_file;

    #[test]
    fn commands() {
        for (s, cmd) in [("w", Command::Write), ("q", Command::Quit), ("wq", Command::WriteQuit), ("x", Command::WriteQuit), ("noh", Command::NoHighlight), ("help", Command::Help)] {
            assert_eq!(parse(s), Ok(cmd));
        }
        for s in ["q!", "w file", "s//foo/", "s/a/b/z", "!sh", "s/a"] { assert!(parse(s).is_err()); }
    }

    #[test]
    fn current_line_and_whole_note() {
        let mut core = Core::new(parse_file("中文 中文\n\n中文 中文", "中文", None));
        let id = core.doc.blocks[0].id;
        core.sel = Selection::caret(Pos::new(id, 0));
        assert_eq!(core.substitute(&parse(r"s/(中)文/\1国/").unwrap()), Ok(1));
        assert_eq!(core.doc.blocks[0].text.text, "中国 中文");
        assert_eq!(core.substitute(&parse(r"%s/中文/a\/b/g").unwrap()), Ok(3));
        assert_eq!(core.doc.blocks[1].text.text, "a/b a/b");
        assert_eq!(core.doc.title.text, "中文");
        assert!(core.undo());
        assert_eq!(core.doc.blocks[1].text.text, "中文 中文");
        assert_eq!(core.doc.blocks[0].text.text, "中国 中文");
        assert!(core.substitute(&parse("s/[/x/").unwrap()).is_err());
        assert!(core.undo());
        assert_eq!(core.doc.blocks[0].text.text, "中文 中文");
    }
}
