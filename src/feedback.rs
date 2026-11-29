//! Feedback about the project. The window builds a new GitHub issue with the star rating filled in
//! and opens it in the browser when the person presses send. The person presses submit on that
//! page. SysScope makes no connection of its own, and the issue holds only the rating and the
//! version of SysScope.

use std::fmt::Write;

/// The most stars a person can give.
pub const MAX_STARS: u8 = 5;

/// The link to open a new issue for `stars` stars. `repo_url` is the project's page, such as
/// `https://github.com/owner/repo`. The stars are kept between 1 and `MAX_STARS`.
pub fn issue_url(repo_url: &str, stars: u8, version: &str) -> String {
    let stars = stars.clamp(1, MAX_STARS);
    let title = format!("Feedback: {stars} of {MAX_STARS} stars");
    let body = format!(
        "Stars: {stars} of {MAX_STARS}\nSysScope version: {version}\n\nWhat would make it better? (optional)\n"
    );
    format!(
        "{}/issues/new?title={}&body={}",
        repo_url.trim_end_matches('/'),
        encode(&title),
        encode(&body)
    )
}

/// Percent-encodes everything except the unreserved characters, so any text is safe in a URL.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(byte));
            }
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPO: &str = "https://github.com/owner/repo";

    #[test]
    fn unreserved_characters_are_kept() {
        assert_eq!(encode("Az09-_.~"), "Az09-_.~");
    }

    #[test]
    fn spaces_and_line_breaks_are_escaped() {
        assert_eq!(encode("a b\nc"), "a%20b%0Ac");
    }

    #[test]
    fn reserved_characters_are_escaped() {
        assert_eq!(encode("&=+?#/%"), "%26%3D%2B%3F%23%2F%25");
    }

    #[test]
    fn non_ascii_text_is_escaped_byte_by_byte() {
        assert_eq!(encode("é"), "%C3%A9");
    }

    #[test]
    fn the_issue_holds_only_the_rating_and_version() {
        let url = issue_url("https://github.com/owner/repo/", 4, "0.1.0");
        assert!(url.starts_with("https://github.com/owner/repo/issues/new?title="));
        assert!(url.contains("Feedback%3A%204%20of%205%20stars"));
        assert!(url.contains("SysScope%20version%3A%200.1.0"));
        assert_eq!(url.matches('?').count(), 1);
        assert_eq!(url.matches('&').count(), 1);
    }

    #[test]
    fn stars_are_kept_in_range() {
        assert!(issue_url(REPO, 0, "0.1.0").contains("Feedback%3A%201%20of%205%20stars"));
        assert!(issue_url(REPO, 5, "0.1.0").contains("Feedback%3A%205%20of%205%20stars"));
        assert!(issue_url(REPO, 6, "0.1.0").contains("Feedback%3A%205%20of%205%20stars"));
        assert!(issue_url(REPO, 9, "0.1.0").contains("Feedback%3A%205%20of%205%20stars"));
    }

    #[test]
    fn version_text_cannot_add_fields() {
        let url = issue_url(REPO, 3, "0.1.0+build 7&x=y#z\n");
        assert!(url.contains("SysScope%20version%3A%200.1.0%2Bbuild%207%26x%3Dy%23z%0A"));
        assert_eq!(url.matches('&').count(), 1);
        assert!(!url.contains('#'));
    }
}
