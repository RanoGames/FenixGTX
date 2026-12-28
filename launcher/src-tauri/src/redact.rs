// SPDX-License-Identifier: GPL-3.0-or-later
//! Defense in depth for the allowlisted diagnostic fields.
pub fn clean(s: &str, user: &str) -> String {
    let paths = regex::Regex::new(r#"(?i)(?:[a-z]:[\\/]|\\\\|/users/|/home/)[^"\r\n]*"#).unwrap();
    let out = paths.replace_all(s, "[path]").into_owned();
    if user.trim().is_empty() {
        return out;
    }
    regex::RegexBuilder::new(&regex::escape(user))
        .case_insensitive(true)
        .build()
        .unwrap()
        .replace_all(&out, "[user]")
        .into_owned()
}
#[test]
fn personal_paths() {
    let text = clean(
        "ЖАН C:\\Users\\жан\\My Files\\a\nD:/games/test\n\\\\host\\share\\private",
        "жан",
    );
    for word in ["ЖАН", "жан", "Files", "games", "share"] {
        assert!(!text.contains(word))
    }
}
