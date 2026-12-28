//! The settings that come with `one`, in a throwaway home.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use common::{Machine, write};
use one_terminal::core::Theme;
use one_terminal::core::defaults::{OURS, STARTS};

/// All files in a folder, by their paths in it.
fn files(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let path = path.strip_prefix(folder).unwrap();
                found.push(path.to_str().unwrap().to_string());
            }
        }
    }
    found.retain(|path| !path.ends_with(".DS_Store"));
    found.sort();
    found
}

#[test]
fn every_file_in_the_folder_is_in_the_program() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("defaults");
    let mut ours: Vec<_> = OURS
        .iter()
        .map(|file| {
            file.path
                .strip_prefix(".local/share/one/defaults/")
                .unwrap()
        })
        .collect();
    ours.sort_unstable();
    assert_eq!(files(&folder.join("share")), ours);
    let mut starts: Vec<_> = STARTS.iter().map(|start| start.file.path).collect();
    starts.sort_unstable();
    assert_eq!(files(&folder.join("home")), starts);
}

#[test]
fn a_shell_starts_without_errors_and_has_the_commands() {
    let machine = Machine::new().with_defaults();
    // As the real one, whose lines are an error without a terminal.
    let fzf = machine.path("bin/fzf");
    write(&fzf, "#!/bin/sh\necho 'options=(zle on)'\n");
    fs::set_permissions(&fzf, fs::Permissions::from_mode(0o755)).unwrap();
    for terminal in [true, false] {
        let names = "whence -w l ll la lt n g lg cx ff ga gd hdl hsl | sort";
        assert_eq!(
            machine.zsh(names, terminal),
            "cx: alias\nff: function\ng: alias\nga: function\ngd: function\nhdl: function\n\
             hsl: function\nl: alias\nla: alias\nlg: alias\nll: alias\nlt: alias\nn: alias\n",
            "with a terminal: {terminal}"
        );
        // Nothing of it is left behind.
        let left = "print -l ${(k)functions[(I)_one_*]} ${(k)parameters[(I)_one*]}";
        assert_eq!(machine.zsh(left, terminal).trim(), "_one_split");
    }
}

#[test]
fn a_command_says_which_tool_is_missing() {
    let machine = Machine::new().with_defaults();
    let missing = machine.zsh("eval ll 2>&1; eval lg 2>&1; true", false);
    assert!(missing.contains("command not found: eza"), "{missing}");
    assert!(missing.contains("command not found: lazygit"), "{missing}");
}

#[test]
fn no_command_hides_one_of_macos() {
    let machine = Machine::new().with_defaults();
    let ours = "print -l ${(k)aliases} ${(k)functions}";
    for name in machine.zsh(ours, false).lines() {
        for folder in ["/bin", "/usr/bin", "/sbin", "/usr/sbin"] {
            assert!(!Path::new(folder).join(name).is_file(), "{name}");
        }
    }
    assert_eq!(
        machine.zsh("whence -w ls cd r", false),
        "ls: command\ncd: builtin\nr: builtin\n"
    );
}

#[test]
fn what_is_there_already_stays() {
    let machine = Machine::new();
    write(
        &machine.home(".zshrc"),
        "alias g=mine ga='git add' hdl=mine\nll() { print mine }\nPROMPT='mine> '\n\
         EDITOR=nano\nBAT_THEME=mine\n",
    );
    write(&machine.home(".config/nvim/init.vim"), "\" mine\n");
    write(&machine.home(".tmux.conf"), "# mine\n");
    write(&machine.home(".config/one/theme"), "nord\n");
    let machine = machine.with_defaults();
    let shown = "whence g ga hdl; ll; print -r - $PROMPT $EDITOR $BAT_THEME";
    assert_eq!(
        machine.zsh(shown, true),
        "mine\ngit add\nmine\nmine\nmine>  nano mine\n"
    );
    assert!(!machine.home(".config/nvim/init.lua").exists());
    assert!(!machine.home(".config/tmux/tmux.conf").exists());
}

#[test]
fn keys_that_someone_chose_stay() {
    let keys = "bindkey -lL main; bindkey '^[[A'";
    let machine = Machine::new().with_defaults();
    let ours = "bindkey -A emacs main\n\"^[[A\" up-line-or-beginning-search\n";
    assert_eq!(machine.zsh(keys, true), ours);
    // zsh would take vi's keys here by itself.
    let inside = format!("EDITOR=nvim zsh -i -c {keys:?}");
    assert_eq!(machine.zsh(&inside, true), ours);

    let machine = Machine::new();
    write(
        &machine.home(".zshrc"),
        "bindkey -v\nbindkey '^[[A' beep\nexport EDITOR=nvim\n",
    );
    let machine = machine.with_defaults();
    let theirs = "bindkey -A viins main\n\"^[[A\" beep\n";
    assert_eq!(machine.zsh(keys, true), theirs);
    assert_eq!(machine.zsh(&inside, true), theirs);
}

#[test]
fn what_someone_adds_wins() {
    let machine = Machine::new().with_defaults();
    let prompt = || machine.zsh("print $STARSHIP_CONFIG", false);
    assert!(prompt().ends_with("/.local/share/one/defaults/starship.toml\n"));
    write(&machine.home(".config/starship.toml"), "");
    assert!(prompt().ends_with("/.config/starship.toml\n"));
    write(&machine.home(".config/one/starship.toml"), "");
    assert!(prompt().ends_with("/.config/one/starship.toml\n"));

    let own = machine.home(".config/one/shell.zsh");
    let text = fs::read_to_string(&own).unwrap() + "alias ll='mine'\n";
    write(&own, &text);
    assert_eq!(machine.zsh("whence ll", false), "mine\n");

    let own = machine.home(".config/git/config");
    let text = fs::read_to_string(&own).unwrap() + "[pull]\n\trebase = false\n";
    write(&own, &text);
    // The tests otherwise keep git from all settings.
    let asked = "unset GIT_CONFIG_GLOBAL; git config pull.rebase; git config push.autoSetupRemote";
    assert_eq!(machine.zsh(asked, false), "false\ntrue\n");
}

#[test]
fn neovim_takes_every_theme() {
    let machine = Machine::new();
    let file = machine.home(".local/state/one/nvim.lua");
    let says = |theme| {
        let output = machine.one(&["theme", theme]);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    // Someone's own Neovim isn't touched, and says so.
    assert!(says("nord").contains("Neovim       left as it is"));

    let machine = machine.with_defaults();
    let says = |theme| String::from_utf8(machine.one(&["theme", theme]).stdout).unwrap();
    assert!(says("tokyo-night").contains("Neovim       switched, open windows too"));
    let written = fs::read_to_string(&file).unwrap();
    assert!(
        written.contains("colorscheme = \"tokyonight-night\""),
        "{written}"
    );
    says("nord");
    let nord = Theme::named("nord").unwrap();
    let written = fs::read_to_string(&file).unwrap();
    assert!(
        written.contains(&format!("bg = \"{}\"", nord.background)),
        "{written}"
    );
}
