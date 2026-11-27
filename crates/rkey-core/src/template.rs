// SPDX-License-Identifier: GPL-3.0-or-later
//! `{date}`, `{time}` and `{clipboard}` in "Type some text".

/// The placeholders the editor offers as chips.
pub const PLACEHOLDERS: [&str; 3] = ["{date}", "{time}", "{clipboard}"];

/// Replaces each `{name}` that `lookup` knows. Unknown names and lone braces
/// are typed as they are, so text with braces in it still works.
pub fn expand(text: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close)
                if after[..close]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_') =>
            {
                let name = &after[..close];
                match lookup(name) {
                    Some(v) => out.push_str(&v),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(name: &str) -> Option<String> {
        match name {
            "date" => Some("2026-11-27".into()),
            "clipboard" => Some("pasted".into()),
            _ => None,
        }
    }

    #[test]
    fn replaces_known_and_keeps_the_rest() {
        assert_eq!(expand("Today is {date}.", look), "Today is 2026-11-27.");
        assert_eq!(expand("{clipboard}{clipboard}", look), "pastedpasted");
        assert_eq!(expand("{nope} {date", look), "{nope} {date");
        assert_eq!(expand("fn x() { 1 }", look), "fn x() { 1 }");
        assert_eq!(expand("", look), "");
        assert_eq!(expand("ünï {date} 😀", look), "ünï 2026-11-27 😀");
    }
}
