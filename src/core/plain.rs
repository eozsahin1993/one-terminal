//! Puts a copy in the place of a link, so that `one` can look after it. What it leads to stays.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::files::NEOVIM;
use super::sync::at;
use super::{App, Setup, System};

/// In the state folder, while a copy is being put in place: where. Any path may be one.
const UNDER_WAY: &str = "copy-begun";

/// Beside the place: a copy that isn't whole yet, and one that is.
fn beside(place: &Path) -> [PathBuf; 2] {
    [".one-copying", ".one-copy"].map(|end| {
        let mut name = place.as_os_str().to_owned();
        name.push(end);
        name.into()
    })
}

/// The link itself goes to `kept`.
pub fn make_plain(setup: &Setup, system: &dyn System, path: &str) -> io::Result<()> {
    let place = setup.home.join(path);
    let real = place.canonicalize().map_err(|error| at(&place, error))?;
    let [copying, copied] = beside(&place);
    let begun = setup.state.join(UNDER_WAY);
    fs::write(&begun, path).map_err(|error| at(&begun, error))?;
    remove(system, &copying)?;
    copy(system, &real, &real, &copying)?;
    fs::rename(&copying, &copied).map_err(|error| at(&copied, error))?;
    let kept = setup.next_kept()?.join(path);
    fs::create_dir_all(kept.parent().expect("it's in `kept`")).map_err(|error| at(&kept, error))?;
    fs::rename(&place, &kept).map_err(|error| at(&place, error))?;
    fs::rename(&copied, &place).map_err(|error| {
        _ = fs::rename(&kept, &place);
        at(&place, error)
    })?;
    fs::remove_file(&begun).map_err(|error| at(&begun, error))
}

/// Where the parts of the setup are that could be links.
fn places(apps: &[&dyn App]) -> Vec<&'static str> {
    let apps = apps.iter().filter_map(|app| app.place());
    apps.chain([NEOVIM.trim_end_matches('/')]).collect()
}

/// After a stop: the copy takes the place if the link is gone already. Before anything else is put
/// there.
pub fn mend(setup: &Setup, system: &dyn System, apps: &[&dyn App]) -> io::Result<()> {
    let begun = setup.state.join(UNDER_WAY);
    let added = fs::read_to_string(&begun).ok();
    for path in places(apps).into_iter().chain(added.as_deref()) {
        let place = setup.home.join(path);
        let [copying, copied] = beside(&place);
        // Half a copy is in nobody's way: if it can't go, the next copy says why.
        _ = remove(system, &copying);
        if copied.symlink_metadata().is_err() {
            continue;
        }
        if place.symlink_metadata().is_err() {
            fs::rename(&copied, &place).map_err(|error| at(&place, error))?;
        } else if place.is_symlink() {
            _ = remove(system, &copied);
        } else {
            // Something else is there by now.
            let kept = setup.next_kept()?.join(path);
            fs::create_dir_all(kept.parent().expect("it's in `kept`"))?;
            fs::rename(&copied, &kept).map_err(|error| at(&kept, error))?;
        }
    }
    if added.is_some() {
        fs::remove_file(&begun).map_err(|error| at(&begun, error))?;
    }
    Ok(())
}

fn copy(system: &dyn System, top: &Path, from: &Path, to: &Path) -> io::Result<()> {
    let about = from.symlink_metadata().map_err(|error| at(from, error))?;
    if about.is_symlink() {
        let leads = fs::read_link(from).map_err(|error| at(from, error))?;
        let whole = from.parent().unwrap_or(top).join(&leads);
        // One that stays in the folder works in the copy too. Any other has to say where it leads.
        let inside = leads.is_relative()
            && whole
                .canonicalize()
                .is_ok_and(|whole| whole.starts_with(top));
        let leads = if inside { leads } else { whole };
        return system.link(&leads, to).map_err(|error| at(to, error));
    }
    if !about.is_dir() {
        if !about.is_file() {
            return Err(at(
                from,
                io::Error::other("it's no plain file, so it can't be copied"),
            ));
        }
        return fs::copy(from, to)
            .map(|_| ())
            .map_err(|error| at(from, error));
    }
    fs::create_dir(to).map_err(|error| at(to, error))?;
    for entry in fs::read_dir(from).map_err(|error| at(from, error))? {
        let entry = entry.map_err(|error| at(from, error))?;
        // The repo stays where it is: with it, this would be one of its own again.
        if from == top && entry.file_name() == ".git" {
            continue;
        }
        copy(system, top, &entry.path(), &to.join(entry.file_name()))?;
    }
    fs::set_permissions(to, about.permissions()).map_err(|error| at(to, error))
}

/// Takes one of our own copies away.
fn remove(system: &dyn System, copy: &Path) -> io::Result<()> {
    match copy.symlink_metadata() {
        Ok(about) if about.is_dir() => system.remove_folder(copy),
        Ok(_) => fs::remove_file(copy),
        Err(_) => Ok(()),
    }
    .map_err(|error| at(copy, error))
}
