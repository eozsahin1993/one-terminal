//! JSON for `--json`, as far as it is needed here: `one` only writes it.

/// The pairs as an object. The values are JSON already.
pub fn object(pairs: &[(impl AsRef<str>, String)]) -> String {
    let pairs: Vec<String> = pairs
        .iter()
        .map(|(key, value)| format!("{}:{value}", string(key.as_ref())))
        .collect();
    format!("{{{}}}", pairs.join(","))
}

pub fn array<'a>(texts: impl IntoIterator<Item = &'a str>) -> String {
    let texts: Vec<String> = texts.into_iter().map(string).collect();
    format!("[{}]", texts.join(","))
}

pub fn string_or_null(text: Option<&str>) -> String {
    text.map_or("null".to_string(), string)
}

pub fn string(text: &str) -> String {
    let mut json = String::from('"');
    for letter in text.chars() {
        match letter {
            '"' | '\\' => json.extend(['\\', letter]),
            _ if letter.is_control() => json += &format!("\\u{:04x}", letter as u32),
            _ => json.push(letter),
        }
    }
    json + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_json() {
        let json = object(&[
            ("a", string("say \"hi\"\\\n\u{7f} ü")),
            ("b", array(["x", "y"])),
            ("c", string_or_null(None)),
        ]);
        assert_eq!(
            json,
            r#"{"a":"say \"hi\"\\\u000a\u007f ü","b":["x","y"],"c":null}"#
        );
    }
}
