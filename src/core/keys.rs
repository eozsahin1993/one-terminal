//! Finds keys, tokens and passwords, so that they stay on this machine.
//! It knows the usual forms. What looks like any other text it can't find.

const PRIVATE_KEY: &str = "a private key";

/// How the keys of well-known services start, and how long the rest is at least.
const STARTS: &[(&str, usize, &str)] = &[
    ("ghp_", 30, "a GitHub token"),
    ("gho_", 30, "a GitHub token"),
    ("ghu_", 30, "a GitHub token"),
    ("ghs_", 30, "a GitHub token"),
    ("ghr_", 30, "a GitHub token"),
    ("github_pat_", 30, "a GitHub token"),
    ("glpat-", 16, "a GitLab token"),
    ("sk-", 20, "an API key"),
    ("sk_live_", 16, "a Stripe key"),
    ("rk_live_", 16, "a Stripe key"),
    ("whsec_", 20, "a Stripe key"),
    ("xoxb-", 10, "a Slack token"),
    ("xoxp-", 10, "a Slack token"),
    ("xoxa-", 10, "a Slack token"),
    ("xoxr-", 10, "a Slack token"),
    ("xoxs-", 10, "a Slack token"),
    ("xapp-", 10, "a Slack token"),
    ("AKIA", 16, "an AWS key"),
    ("ASIA", 16, "an AWS key"),
    ("AIza", 30, "a Google key"),
    ("ya29.", 20, "a Google token"),
    ("npm_", 30, "an npm token"),
    ("pypi-", 30, "a PyPI token"),
    ("hf_", 30, "a Hugging Face token"),
    ("dop_v1_", 30, "a DigitalOcean token"),
    ("lin_api_", 20, "a Linear key"),
    ("SG.", 30, "a SendGrid key"),
    ("AGE-SECRET-KEY-", 20, "an age key"),
];

/// Names whose value is a secret. Compared without `_`, `-` and capitals.
const NAMES: &[&str] = &[
    "password",
    "passwd",
    "passphrase",
    "secret",
    "token",
    "apikey",
    "accesskey",
    "accesskeyid",
    "secretkey",
    "privatekey",
    "authkey",
    "encryptionkey",
    "credential",
    "credentials",
    "auth",
];

/// Something that looks as if it must stay here.
#[derive(Debug, PartialEq)]
pub struct Found {
    /// Its first line, from 0, and how many there are: a private key has several.
    pub line: usize,
    pub lines: usize,
    /// In words.
    pub what: &'static str,
}

pub fn find(text: &str) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    let mut in_key = false;
    for (number, line) in text.lines().enumerate() {
        if in_key {
            // All of it, down to its last line, and not only the one that says what it is.
            found.last_mut().expect("it began").lines += 1;
        } else if let Some(what) = begins_key(line)
            .then_some(PRIVATE_KEY)
            .or_else(|| in_line(line))
        {
            found.push(Found {
                line: number,
                lines: 1,
                what,
            });
            in_key = what == PRIVATE_KEY;
        }
        in_key &= !line.contains("-----END");
    }
    found
}

fn begins_key(line: &str) -> bool {
    line.contains("-----BEGIN") && line.contains("PRIVATE KEY")
        || line.contains("PuTTY-User-Key-File")
}

fn in_line(line: &str) -> Option<&'static str> {
    let is_key = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
    for word in line.split(|c| !is_key(c)) {
        for (start, length, what) in STARTS {
            if word.strip_prefix(start).is_some_and(|rest| {
                rest.len() >= *length && rest.contains(|c: char| c.is_ascii_digit())
            }) {
                return Some(what);
            }
        }
        if word.starts_with("eyJ") && word.len() > 40 && word.matches('.').count() == 2 {
            return Some("a token");
        }
    }
    if login_in_address(line) {
        return Some("an address with a password in it");
    }
    named(line).then_some("a password or token")
}

/// `https://name:password@host`
fn login_in_address(line: &str) -> bool {
    line.split("://").skip(1).any(|rest| {
        let end = rest.find(|c: char| c.is_whitespace() || "/\"'`".contains(c));
        rest[..end.unwrap_or(rest.len())]
            .rsplit_once('@')
            .and_then(|(login, _)| login.split_once(':'))
            .is_some_and(|(_, password)| is_literal(password))
    })
}

/// `API_TOKEN=...`, `"password": "..."`, `password ...` as in .netrc, `Authorization: Bearer ...`
fn named(line: &str) -> bool {
    let lower = line.to_lowercase();
    if let Some(at) = lower.find("bearer ") {
        let value = value(&lower[at + 7..]);
        if value.len() >= 16 && is_literal(value) {
            return true;
        }
    }
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let mut start = 0;
    while let Some(from) = line[start..].find(is_name).map(|at| start + at) {
        let to = line[from..]
            .find(|c| !is_name(c))
            .map_or(line.len(), |at| from + at);
        start = to;
        let name = line[from..to].to_lowercase().replace(['_', '-'], "");
        if !NAMES.iter().any(|secret| name.ends_with(secret)) {
            continue;
        }
        let rest = line[to..].trim_start_matches(['"', '\'']);
        let after = rest.trim_start();
        let assigned = after.strip_prefix(['=', ':']);
        let value = value(assigned.unwrap_or(after));
        // Without a sign between them it's a password only in few files, and mostly just text.
        let long_enough = match assigned {
            Some(_) => value.len() >= 8,
            None => rest != after && value.len() >= 8 && has_digit(value),
        };
        // A long value of letters alone is a word, or the name of a program.
        if long_enough && is_literal(value) && (has_digit(value) || name.ends_with("password")) {
            return true;
        }
    }
    false
}

fn has_digit(value: &str) -> bool {
    value.contains(|c: char| c.is_ascii_digit())
}

/// The first word, without quotes.
fn value(text: &str) -> &str {
    let text = text.trim_start_matches([' ', '\t', '=', '>', ':']);
    match text.chars().next() {
        Some(quote @ ('"' | '\'')) => text[1..].split(quote).next().unwrap_or_default(),
        _ => text
            .split(|c: char| c.is_whitespace() || ",;)}".contains(c))
            .next()
            .unwrap_or_default(),
    }
}

/// Is it the secret itself, and not where to find it: a variable, a command or a file?
/// In doubt it is: a password may have any sign in it.
fn is_literal(value: &str) -> bool {
    const ELSEWHERE: &[&str] = &["$", "`", "<", "{", "~/", "./", "../", "op://"];
    const FOLDERS: &[&str] = &[
        "Applications",
        "Library",
        "Users",
        "Volumes",
        "bin",
        "dev",
        "etc",
        "home",
        "nix",
        "opt",
        "private",
        "root",
        "run",
        "sbin",
        "srv",
        "tmp",
        "usr",
        "var",
    ];
    let is_file = value
        .strip_prefix('/')
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(folder, _)| FOLDERS.contains(&folder));
    let is_call = value.contains('(') && value.ends_with(['(', ')']);
    let is_filler = value.chars().all(|c| value.starts_with(c));
    !(is_file
        || is_call
        || is_filler
        || value.contains("$(")
        || value.contains("${")
        || ELSEWHERE.iter().any(|start| value.starts_with(start)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Put together here, so that no search for keys finds them in this repo.
    fn made_up(start: &str) -> String {
        format!("{start}{}", "a1B2c3D4".repeat(5))
    }

    #[test]
    fn finds_keys() {
        for line in [
            made_up("export X=ghp_"),
            made_up("//registry.example.com/:_authToken="),
            made_up("  oauth_token: "),
            made_up("\"apiKey\": \""),
            made_up("OPENAI_API_KEY=sk-proj-"),
            made_up("aws_secret_access_key = "),
            made_up("header = \"Authorization: Bearer "),
            format!("key AKIA{}", "ABCDEFGH12345678"),
            format!("-----BEGIN OPENSSH {}-----", "PRIVATE KEY"),
            "url = https://me:hunter2222@example.com/x".to_string(),
            "machine example.com login me password hunter2222".to_string(),
            "password = correcthorse".to_string(),
            "export DB_PASSWORD='ab*cd$12(34'".to_string(),
            made_up("aws_secret_access_key = /"),
            "alias x='curl -H \"X-Token: abcd1234efgh\"'".to_string(),
        ] {
            assert!(in_line(&line).is_some() || begins_key(&line), "{line}");
        }
    }

    #[test]
    fn finds_all_of_a_private_key() {
        let key = format!(
            "a\n-----BEGIN {0}-----\nbbb\n-----END {0}-----\nc\n",
            "PRIVATE KEY"
        );
        let found = Found {
            line: 1,
            lines: 3,
            what: PRIVATE_KEY,
        };
        assert_eq!(find(&key), [found]);
    }

    #[test]
    fn leaves_the_rest_alone() {
        for line in [
            "export GITHUB_TOKEN=$(gh auth token)",
            "export API_KEY=\"$OTHER_KEY\"",
            "API_KEY_FILE=~/.keys/openai1",
            "password_command = /usr/local/bin/pass1 show mail",
            "helper = osxkeychain",
            "credential = osxkeychain",
            "url = https://example.com/x",
            "url = git@example.com:me/x",
            "bat # a better cat",
            "alias task-list='ls -la'",
            "# the password is in the keychain",
            "signingkey = ssh-ed25519",
            "token = \"\"",
            "password = get_password()",
            "password: ********",
            "color = \"#1a1b26\"",
            "über password: é",
        ] {
            assert_eq!(in_line(line), None, "{line}");
        }
    }
}
