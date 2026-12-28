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
            "cx: function\nff: function\ng: function\nga: function\ngd: function\nhdl: function\n\
             hsl: function\nl: function\nla: function\nlg: function\nll: function\nlt: function\n\
             n: function\n",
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

/// A machine with this in `~/.zshrc` before our line.
fn with_zshrc(text: &str) -> Machine {
    let machine = Machine::new();
    write(&machine.home(".zshrc"), text);
    machine.with_defaults()
}

/// A program that prints this.
fn program(machine: &Machine, path: &Path, prints: &str) {
    write(&machine.path("prints"), prints);
    let from = machine.path("prints").with_file_name(format!(
        "prints-{}",
        path.file_name().unwrap().to_str().unwrap()
    ));
    fs::rename(machine.path("prints"), &from).unwrap();
    write(path, &format!("#!/bin/sh\ncat '{}'\n", from.display()));
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn history_that_someone_set_stays() {
    let shown = "print -r - ${HISTFILE:t}:$HISTSIZE:$SAVEHIST";
    let theirs = |zshrc| with_zshrc(zshrc).zsh(shown, true);
    // As macOS's /etc/zshrc has it
    let system = "HISTFILE=~/.zsh_history HISTSIZE=2000 SAVEHIST=1000\n";
    assert_eq!(theirs(system), ".zsh_history:32768:32768\n");
    assert_eq!(theirs("unset HISTFILE; SAVEHIST=0\n"), ":2000:0\n");
    assert_eq!(theirs("unset HISTFILE\n"), ":2000:1000\n");
    assert_eq!(
        theirs("HISTFILE=~/mine HISTSIZE=500 SAVEHIST=500\n"),
        "mine:500:500\n"
    );
}

#[test]
fn no_option_is_changed() {
    // All of them as they were, whichever way someone has set them
    for zshrc in ["", "setopt no_share_history no_auto_cd no_beep vi\n"] {
        let machine = with_zshrc(&format!("{zshrc}{{ setopt; unsetopt }} >~/before\n"));
        let file = machine.home(".zshrc");
        let text = fs::read_to_string(&file).unwrap() + "{ setopt; unsetopt } >~/after\n";
        write(&file, &text);
        let changed = machine.zsh("diff ~/before ~/after; true", true);
        assert_eq!(changed, "", "{zshrc}");
    }
}

#[test]
fn the_path_keeps_its_order() {
    let machine = Machine::new();
    let brew = machine.path("homebrew/bin");
    program(&machine, &brew.join("brew"), "");
    let brew = brew.to_str().unwrap().to_string();
    let path_of = |machine: &Machine| machine.zsh("print -r - $PATH", false);
    let set = |machine: &Machine, path: &str| {
        write(
            &machine.home(".zshrc"),
            &format!("export PATH={path}\nsource ~/.config/one/shell.zsh\n"),
        );
    };
    let machine = machine.with_defaults();
    let home = machine.home("").to_str().unwrap().to_string();

    // Nothing moves that is there.
    let theirs = format!("{home}.nvm/bin:{brew}:{brew}/../sbin:/usr/bin:/bin:{home}.local/bin");
    let theirs = theirs.replace("bin/../sbin", "sbin");
    set(&machine, &theirs);
    assert_eq!(path_of(&machine).trim(), theirs);
    // What isn't goes after theirs, and before the system's.
    set(&machine, &format!("{home}.nvm/bin:/usr/bin:/bin"));
    let sbin = brew.replace("/bin", "/sbin");
    assert_eq!(
        path_of(&machine).trim(),
        format!("{home}.nvm/bin:{home}.local/bin:{brew}:{sbin}:/usr/bin:/bin")
    );
}

#[test]
fn keys_that_someone_chose_stay() {
    let keys = "bindkey -lL main; bindkey '^[[A'";
    let machine = Machine::new().with_defaults();
    let ours = "bindkey -A emacs main\n\"^[[A\" up-line-or-beginning-search\n";
    assert_eq!(machine.zsh(keys, true), ours);

    let machine = with_zshrc("bindkey '^[[A' up-line-or-search\n");
    let shown = machine.zsh(keys, true);
    assert!(shown.ends_with(" up-line-or-search\n"), "{shown}");

    // In a file of its own, and with an editor that has "vi" in it
    let machine = with_zshrc("source ~/.keys\n");
    write(&machine.home(".keys"), "bindkey -v\nbindkey '^[[A' beep\n");
    let theirs = "bindkey -A viins main\n\"^[[A\" beep\n";
    assert_eq!(machine.zsh(keys, true), theirs);
    let inside = format!("EDITOR=nvim zsh -i -c {keys:?}");
    assert_eq!(machine.zsh(&inside, true), theirs);
    // We don't set one: zsh would take vi's keys in every shell inside this one.
    assert_eq!(machine.zsh("print $+EDITOR $+VISUAL", true), "0 0\n");
}

#[test]
fn fzf_takes_no_key_that_does_something() {
    let fzf = "for map in emacs viins; do bindkey -M $map '^R' fzf-history-widget; \
               bindkey -M $map '^T' fzf-file-widget; done\nbindkey '^I' fzf-completion\n";
    let machine = with_zshrc("bindkey '^R' atuin-search\n");
    program(&machine, &machine.path("bin/fzf"), fzf);
    assert_eq!(
        machine.zsh("bindkey '^R'; bindkey '^T'; bindkey '^I'", true),
        "\"^R\" atuin-search\n\"^T\" fzf-file-widget\n\"^I\" fzf-completion\n"
    );
    // What is one keymap's default is a choice in the other, and so is a key that does nothing.
    let vi = "bindkey -v\nbindkey '^R' history-incremental-search-backward\nbindkey -r '^T'\n";
    let machine = with_zshrc(vi);
    program(&machine, &machine.path("bin/fzf"), fzf);
    assert_eq!(
        machine.zsh("bindkey '^R'; bindkey '^T'; bindkey '^I'", true),
        "\"^R\" history-incremental-search-backward\n\"^T\" undefined-key\n\"^I\" fzf-completion\n"
    );
}

#[test]
fn zoxide_takes_no_zi() {
    let zoxide =
        "function z() { print z }\nunalias zi 2>/dev/null\nfunction zi() { print zoxide }\n";
    for (zshrc, zi) in [
        ("", "zoxide\n"),
        ("alias zi='print mine'\n", "mine\n"),
        ("zi() { print mine }\n", "mine\n"),
    ] {
        let machine = with_zshrc(zshrc);
        program(&machine, &machine.path("bin/zoxide"), zoxide);
        assert_eq!(machine.zsh("eval zi", true), zi, "{zshrc}");
    }
}

#[test]
fn the_settings_of_tools_stay() {
    let shown = "print $+BAT_THEME $+MANPAGER; print -r - $FZF_DEFAULT_OPTS";
    let theirs = |zshrc: &str, bat: bool| {
        let machine = with_zshrc(zshrc);
        program(&machine, &machine.path("bin/bat"), "");
        if bat {
            write(&machine.home(".config/bat/config"), "--theme=Nord\n");
        }
        machine.zsh(shown, true)
    };
    let ours = "--color=16 --height=40% --layout=reverse";
    assert_eq!(theirs("", false), format!("1 1\n{ours}\n"));
    assert_eq!(
        theirs("export PAGER=most\n", true),
        format!("0 1\n{ours}\n")
    );
    assert_eq!(
        theirs("export FZF_DEFAULT_OPTS=--height=90%\n", false),
        format!("1 1\n{ours} --height=90%\n")
    );
    let file = "export FZF_DEFAULT_OPTS_FILE=~/.fzfrc\n";
    assert_eq!(theirs(file, false), "1 1\n\n");
}

#[test]
fn every_command_can_be_made_ones_own_below() {
    let machine = Machine::new().with_defaults();
    let names = machine.zsh("print -l ${(k)functions}", false);
    let names: Vec<_> = names.lines().filter(|name| *name != "_one_split").collect();
    assert!(names.contains(&"g") && names.contains(&"...") && names.contains(&"hdl"));
    let own: String = names
        .iter()
        .map(|name| format!("{name}() {{ print mine }}\n"))
        .collect();
    let zshrc = machine.home(".zshrc");
    let text = fs::read_to_string(&zshrc).unwrap() + &own;
    write(&zshrc, &text);
    let all = names.join("; ");
    assert_eq!(machine.zsh(&all, false), "mine\n".repeat(names.len()));
}

#[test]
fn a_short_command_completes_as_the_long_one() {
    let machine = Machine::new().with_defaults();
    let shown = "print $_comps[g] ${_comps[gcm]:-none} ${_comps[ll]:-none}";
    assert_eq!(machine.zsh(shown, true), "_git none none\n");
}

#[test]
fn an_agent_starts_as_it_does_by_itself() {
    let machine = Machine::new().with_defaults();
    let shown = "claude() { print claude $# $@ }; opencode() { print opencode $# }; \
                 codex() { print codex $# }; c; cx; cx 'a b'; cy";
    assert_eq!(
        machine.zsh(shown, false),
        "opencode 0\nclaude 0\nclaude 1 a b\ncodex 0\n"
    );
}

#[test]
fn what_comes_after_ours_counts_too() {
    let machine = Machine::new().with_defaults();
    for name in ["g", "ff"] {
        program(&machine, &machine.home(&format!("bin2/{name}")), "theirs\n");
    }
    let after = "path=(~/bin2 $path); g; ff; alias docker='print podman'";
    assert_eq!(
        machine.zsh(&format!("{after}; d ps"), false),
        "theirs\ntheirs\npodman ps\n"
    );
    program(&machine, &machine.path("bin/bat"), "bat\n");
    let man =
        "print page | eval $MANPAGER; export PAGER='sed s/page/mine/'; print page | eval $MANPAGER";
    assert_eq!(machine.zsh(man, false), "bat\nmine\n");
}

#[test]
fn completion_that_someone_set_stays() {
    let shown = "zstyle -L ':completion:*' menu; zstyle -L ':completion:*' matcher-list";
    let ours = Machine::new().with_defaults().zsh(shown, true);
    assert!(
        ours.starts_with("zstyle ':completion:*' menu select\n"),
        "{ours}"
    );
    let machine = with_zshrc("zstyle ':completion:*' menu no\n");
    assert_eq!(
        machine.zsh(shown, true),
        ours.replace("menu select", "menu no")
    );

    // A folder with completions that wasn't there the last time
    write(&machine.home("own/_mine"), "#compdef mine\n");
    let zshrc = machine.home(".zshrc");
    let text = fs::read_to_string(&zshrc).unwrap();
    write(&zshrc, &format!("fpath+=(~/own)\n{text}"));
    assert_eq!(machine.zsh("print $_comps[mine]", true), "_mine\n");
}

#[test]
fn a_prompt_that_someone_set_stays() {
    let starship = "PROMPT='starship> '\nPROMPT2='ours> '\n";
    let shown = "print -r - $PROMPT$PROMPT2$RPROMPT";
    for (zshrc, prompt) in [
        ("PROMPT='%m%# '\n", "starship> ours> \n"),
        ("PROMPT='%m%# ' PROMPT2='more> '\n", "starship> more> \n"),
        ("PROMPT='%m%# ' RPROMPT=mine\n", "%m%# %_> mine\n"),
        ("PROMPT='mine> '\n", "mine> %_> \n"),
    ] {
        let machine = with_zshrc(zshrc);
        program(&machine, &machine.path("bin/starship"), starship);
        assert_eq!(machine.zsh(shown, true), prompt, "{zshrc}");
    }
}

#[test]
fn starts_with_any_options_and_aliases() {
    for zshrc in [
        "setopt ksh_arrays",
        "setopt no_unset",
        "setopt sh_glob",
        "setopt glob_subst sh_word_split",
        "setopt no_bare_glob_qual warn_create_global",
        "setopt noglob",
        "setopt no_clobber",
        "alias print='print -l' eval=false mv='mv -iv' mkdir='mkdir -pv'; alias -g l='| less'",
    ] {
        let machine = with_zshrc(&format!("{zshrc}\n"));
        program(
            &machine,
            &machine.path("bin/zoxide"),
            "function z() { : }\n",
        );
        for terminal in [true, false] {
            let names = "whence -w g ff z";
            assert_eq!(
                machine.zsh(names, terminal),
                "g: function\nff: function\nz: function\n",
                "{zshrc}"
            );
        }
    }
}

/// What `line` prints in a repo with a commit, with git's settings from the defaults, where
/// all questions get this answer.
fn in_a_repo(line: &str, yes: bool) -> String {
    let machine = Machine::new().with_defaults();
    let repo = "unset GIT_CONFIG_GLOBAL; git init -q ~/site; cd ~/site; git commit -q --allow-empty -m start";
    let read = format!("read() {{ print -r - $2; {yes} }}");
    machine.zsh(&format!("{{ {read}; {repo}; {line} }} 2>&1"), false)
}

#[test]
fn gd_shows_what_would_be_lost() {
    let made =
        "ga try; git commit -q --allow-empty -m unmerged; print a >.env; print .env >.gitignore";
    let shown = "print; print in ${PWD:t}; git branch | cat";
    let said = in_a_repo(&format!("{made}; gd; {shown}"), false);
    for part in [
        "unmerged",
        "!! .env",
        "?? .gitignore",
        "in site--try\n",
        "* try",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let said = in_a_repo(&format!("{made}; gd; {shown}"), true);
    assert!(said.contains("in site\n"), "{said}");
    assert!(!said.contains("* try") && !said.contains("+ try"), "{said}");

    let said = in_a_repo("ga try; gd; cd ../site; gd; true", false);
    assert!(said.contains("Nothing would be lost."), "{said}");
    assert!(said.contains("this isn't a folder that ga made"), "{said}");
}

#[test]
fn dip_ends_only_that_port() {
    let machine = Machine::new().with_defaults();
    let pkill = "pkill() { print -r - $2 }; dip 80; dip 80.. 2>&1; dip '' 2>&1; true";
    assert_eq!(
        machine.zsh(pkill, false),
        "^ssh -f -N -L 80:localhost:80 \nended 80\ndip: 80.. isn't a port\ndip:  isn't a port\n"
    );
}

#[test]
fn a_name_and_email_stay_on_this_machine() {
    let set = "unset GIT_CONFIG_GLOBAL; git config --global user.email me@example.com";
    let machine = Machine::new().with_defaults();
    machine.zsh(set, false);
    let of = |machine: &Machine, name| fs::read_to_string(machine.home(name)).unwrap();
    assert!(of(&machine, ".gitconfig").contains("me@example.com"));
    assert!(!of(&machine, ".config/git/config").contains("me@example.com"));

    // Who has only the other file keeps it so.
    let machine = Machine::new();
    write(&machine.home(".config/git/config"), "# mine\n");
    let machine = machine.with_defaults();
    assert!(!machine.home(".gitconfig").exists());
    assert_eq!(of(&machine, ".config/git/config"), "# mine\n");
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
