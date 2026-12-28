//! Puts together what was changed here and what was changed on the other machines.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use super::files::{File, Files};
use super::git::Git;

#[derive(Debug, Default, PartialEq)]
pub struct Merged {
    pub files: Files,
    /// Both changed the same lines of these. The shared ones won, so what was here has to be kept.
    pub lost: Vec<String>,
    /// Deleted on one side, changed on the other. `files` has the changed one, until the person says.
    pub unsure: Vec<Unsure>,
}

#[derive(Debug, PartialEq)]
pub struct Unsure {
    pub path: String,
    /// Deleted here and changed there, or the other way round.
    pub deleted_here: bool,
}

/// `base` is what both started from. `folder` is for files that git needs meanwhile.
pub fn merge(
    git: &Git,
    folder: &Path,
    base: &Files,
    ours: &Files,
    theirs: &Files,
) -> io::Result<Merged> {
    let mut merged = Merged::default();
    let paths: BTreeSet<&String> = [base, ours, theirs].iter().flat_map(|f| f.keys()).collect();
    for path in paths {
        let (was, our, their) = (base.get(path), ours.get(path), theirs.get(path));
        let file = if our == their || our == was {
            their.cloned()
        } else if their == was {
            our.cloned()
        } else if let (Some(our), Some(their)) = (our, their) {
            // Lines put together may be no JSON any more, as every one but the last ends with a comma.
            let by_line = ![".json", ".jsonc"].iter().any(|end| path.ends_with(end));
            let (file, lost) = both(git, folder, was, our, their, by_line)?;
            if lost {
                merged.lost.push(path.clone());
            }
            Some(file)
        } else {
            merged.unsure.push(Unsure {
                path: path.clone(),
                deleted_here: our.is_none(),
            });
            our.or(their).cloned()
        };
        if let Some(file) = file {
            merged.files.insert(path.clone(), file);
        }
    }
    Ok(merged)
}

/// Both changed it. True if some of ours had to go.
fn both(
    git: &Git,
    folder: &Path,
    was: Option<&File>,
    our: &File,
    their: &File,
    by_line: bool,
) -> io::Result<(File, bool)> {
    let base = was.unwrap_or(their);
    let (content, lost) = if our.content == their.content || our.content == base.content {
        // Without a common start, `base` is theirs: ours is lost unless it's the same.
        (their.content.clone(), false)
    } else if was.is_some() && their.content == base.content {
        (our.content.clone(), false)
    } else if was.is_none() || !by_line {
        (their.content.clone(), true)
    } else {
        match git.merge(folder, [&base.content, &our.content, &their.content])? {
            Some(Ok(content)) => (content, false),
            Some(Err(content)) => (content, true),
            None => (their.content.clone(), true),
        }
    };
    let pick = |was: bool, our: bool, their: bool| if our == was { their } else { our };
    let file = File {
        content,
        // Without a common start, the more careful one.
        private: match was {
            Some(was) => pick(was.private, our.private, their.private),
            None => our.private || their.private,
        },
        executable: pick(base.executable, our.executable, their.executable),
    };
    Ok((file, lost))
}
