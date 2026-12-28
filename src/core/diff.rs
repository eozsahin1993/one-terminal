//! What differs between two versions of a setup, in words and lines for the person to read.

use std::collections::{BTreeMap, BTreeSet};

use super::files::{File, Files, readable, visible};
use super::keys;

/// More than this many pairs of lines aren't compared one by one.
const MOST_PAIRS: usize = 4_000_000;

/// The files that differ.
pub fn changed(from: &Files, to: &Files) -> Vec<String> {
    let paths: BTreeSet<&String> = from.keys().chain(to.keys()).collect();
    paths
        .into_iter()
        .filter(|path| from.get(*path) != to.get(*path))
        .cloned()
        .collect()
}

/// Every line that differs, of what is the person's own. Not those with a key in them: whoever reads
/// along, an agent too, sees only that there is one.
pub fn diff(from: &Files, to: &Files) -> String {
    all(from, to, None)
}

/// The same for what comes from elsewhere, where all is shown: a text that looks like a key can say
/// what runs, or be it, and a line that goes can be what kept another from running. Only the
/// person's own lines are left out if they have a key in them: those that aren't in `shared`, the
/// version that this machine has.
pub fn diff_incoming(from: &Files, to: &Files, shared: &Files) -> String {
    all(from, to, Some(shared))
}

fn all(from: &Files, to: &Files, shared: Option<&Files>) -> String {
    changed(from, to)
        .iter()
        .map(|path| {
            let shared = shared.map(|files| {
                let file = files.get(path).map(|file| readable(&file.content));
                file.unwrap_or_default()
            });
            one_file(path, from.get(path), to.get(path), shared.as_deref())
        })
        .collect()
}

fn one_file(path: &str, from: Option<&File>, to: Option<&File>, shared: Option<&str>) -> String {
    let mut words = Vec::new();
    match (from, to) {
        (None, _) => words.push("new"),
        (_, None) => words.push("deleted"),
        _ => {}
    }
    let (before, after) = (
        from.cloned().unwrap_or_default(),
        to.cloned().unwrap_or_default(),
    );
    if to.is_some() {
        match (before.executable, after.executable) {
            (false, true) => words.push("can be run"),
            (true, false) => words.push("can't be run any more"),
            _ => {}
        }
        match (before.private, after.private) {
            (false, true) => words.push("only for you to read"),
            (true, false) => words.push("others on the machine can read it"),
            _ => {}
        }
    }
    let words = if words.is_empty() {
        String::new()
    } else {
        format!("  ({})", words.join(", "))
    };
    let mut shown = format!("~/{}{words}\n", visible(path));
    if before.content == after.content {
        return shown;
    }
    // UTF-16 has zeros in it too, but says so at its start.
    let text = |content: &[u8]| {
        let is_utf16 = content.starts_with(&[0xff, 0xfe]) || content.starts_with(&[0xfe, 0xff]);
        (is_utf16 || !content.contains(&0)).then(|| readable(content))
    };
    match (text(&before.content), text(&after.content)) {
        (Some(before), Some(after)) => {
            let mut secret = BTreeMap::new();
            for text in [&before, &after] {
                let lines: Vec<&str> = text.lines().collect();
                for found in keys::find(text) {
                    let its = &lines[found.line..found.line + found.lines];
                    secret.extend(its.iter().map(|line| (*line, found.what)));
                }
            }
            let is_known = |sign: char, line: &str| {
                shared
                    .is_some_and(|shared| sign == '+' || shared.split('\n').any(|its| its == line))
            };
            let lines = lines(&before, &after);
            if lines.is_empty() {
                shown += "  only the end of its last line differs\n";
            }
            for (sign, line) in lines {
                shown += &match secret.get(line.trim_end_matches('\r')) {
                    Some(what) if is_known(sign, line) => format!(
                        "  {sign} {}\n      (looks like {what}: shown, as it could say what runs)\n",
                        visible(line)
                    ),
                    Some(what) => format!("  {sign} (looks like {what}, not shown)\n"),
                    None => format!("  {sign} {}\n", visible(line)),
                };
            }
        }
        _ => shown += &format!("  not text, {} bytes\n", after.content.len()),
    }
    shown
}

/// The lines that are gone, with `-`, and those that are new, with `+`.
pub fn lines<'a>(before: &'a str, after: &'a str) -> Vec<(char, &'a str)> {
    // Not `lines()`: that hides a \r at the end.
    let split = |text: &'a str| text.split_terminator('\n').collect::<Vec<_>>();
    let (before, after) = (split(before), split(after));
    let same = before
        .iter()
        .zip(&after)
        .take_while(|(a, b)| a == b)
        .count();
    let (a, b) = (&before[same..], &after[same..]);
    let same = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (a, b) = (&a[..a.len() - same], &b[..b.len() - same]);

    if a.len().saturating_mul(b.len()) > MOST_PAIRS {
        let gone = a.iter().map(|line| ('-', *line));
        return gone.chain(b.iter().map(|line| ('+', *line))).collect();
    }
    // How many lines the rest of both have in common, from every place in them.
    let width = b.len() + 1;
    let mut common = vec![0u32; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            common[i * width + j] = if a[i] == b[j] {
                common[(i + 1) * width + j + 1] + 1
            } else {
                common[(i + 1) * width + j].max(common[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j, mut lines) = (0, 0, Vec::new());
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            (i, j) = (i + 1, j + 1);
        } else if j == b.len()
            || (i < a.len() && common[(i + 1) * width + j] >= common[i * width + j + 1])
        {
            lines.push(('-', a[i]));
            i += 1;
        } else {
            lines.push(('+', b[j]));
            j += 1;
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_lines() {
        assert_eq!(
            lines("a\nb\nc\nd\n", "a\nx\nc\ny\nd\n"),
            [('-', "b"), ('+', "x"), ('+', "y")]
        );
        assert_eq!(lines("", "a\n"), [('+', "a")]);
        assert_eq!(lines("a\r\n", "a\n"), [('-', "a\r"), ('+', "a")]);
        assert_eq!(lines("a", "a\n"), []);
    }
}
