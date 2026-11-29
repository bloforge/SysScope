//! The platform layer. All calls to Windows live here, so the collectors and the window never
//! touch PowerShell, the registry, or WMI directly. Other systems get stubs that report the
//! query as unsupported.

use crate::model::Field;
use std::time::Duration;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use other::*;

/// How long a single PowerShell query may run before it's stopped.
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(20);

/// Why a query couldn't give its rows.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum QueryError {
    #[error("not supported on this system")]
    Unsupported,
    #[error("access denied, this needs an administrator terminal")]
    AccessDenied,
    #[error("the query took longer than {0} seconds")]
    Timeout(u64),
    #[error("{0}")]
    Failed(String),
}

/// The field a collector shows for a query that gave no rows. A query that went wrong is failed.
/// Anything the machine doesn't provide, or isn't allowed to read, is unavailable.
pub fn field_from_error<T>(err: &QueryError) -> Field<T> {
    match err {
        QueryError::Failed(error) => Field::failed(error.clone()),
        other => Field::unavailable(other.to_string()),
    }
}

/// The two registry roots the startup collector reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryRoot {
    CurrentUser,
    LocalMachine,
}

/// Quotes a value for a PowerShell single-quoted string. Use it for every value that goes into
/// a script, such as a file path. PowerShell reads four more characters as single quotes, so each
/// of them is doubled too, the same as the ASCII one.
pub fn ps_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for c in value.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

/// Parses the JSON that `query_rows` prints. PowerShell prints a single object without brackets,
/// a list with them, and `null` when nothing came back. All of them give a list of rows.
pub fn parse_rows(json: &str) -> Result<Vec<serde_json::Value>, QueryError> {
    // A byte order mark is not whitespace, so it is removed before the text is trimmed.
    let text = json.trim().trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|err| QueryError::Failed(format!("bad query output: {err}")))?;
    Ok(match value {
        serde_json::Value::Array(rows) => rows.into_iter().filter(|row| !row.is_null()).collect(),
        serde_json::Value::Null => Vec::new(),
        other => vec![other],
    })
}

/// Sorts the error text from a PowerShell run that exited with an error. Denied access and a WMI
/// class the machine doesn't have are gaps, not failures. Anything else is a failed read.
pub fn error_from_stderr(stderr: &str) -> QueryError {
    let text = stderr.trim();
    let lowered = text.to_ascii_lowercase();
    if lowered.contains("access is denied") || lowered.contains("unauthorizedaccess") {
        QueryError::AccessDenied
    } else if lowered.contains("invalid class") || lowered.contains("invalid namespace") {
        QueryError::Unsupported
    } else {
        let first = text.lines().next().unwrap_or_default().trim();
        if first.is_empty() {
            QueryError::Failed("the query failed".to_string())
        } else {
            QueryError::Failed(first.to_string())
        }
    }
}

/// A string field from a row, or None when the key is missing, null, or blank.
pub fn row_string(row: &serde_json::Value, key: &str) -> Option<String> {
    row.get(key)
        .and_then(|value| value.as_str())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn quotes_single_quotes_for_powershell() {
        assert_eq!(ps_quote("C:\\Users\\it's me"), "'C:\\Users\\it''s me'");
    }

    #[test]
    fn quotes_the_curly_single_quotes_too() {
        assert_eq!(ps_quote("Bob\u{2019}s tool"), "'Bob\u{2019}\u{2019}s tool'");
        assert_eq!(ps_quote("a\u{2018}b"), "'a\u{2018}\u{2018}b'");
    }

    #[test]
    fn a_single_object_becomes_one_row() {
        let rows = parse_rows(r#"{"Name":"a"}"#).unwrap();
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn a_list_becomes_its_rows() {
        let rows = parse_rows(r#"[{"Name":"a"},{"Name":"b"}]"#).unwrap();
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn empty_output_is_no_rows() {
        assert!(parse_rows("  \n").unwrap().is_empty());
        assert!(parse_rows("").unwrap().is_empty());
    }

    #[test]
    fn null_and_an_empty_list_are_no_rows() {
        assert!(parse_rows("null").unwrap().is_empty());
        assert!(parse_rows("[]").unwrap().is_empty());
        assert!(parse_rows("[null]").unwrap().is_empty());
    }

    #[test]
    fn a_byte_order_mark_is_ignored() {
        let rows = parse_rows("\u{feff}[{\"Name\":\"a\"}]\r\n").unwrap();
        assert_eq!(rows.len(), 1);
        assert!(parse_rows("\u{feff}").unwrap().is_empty());
    }

    #[test]
    fn crlf_line_endings_are_whitespace() {
        let rows = parse_rows("[\r\n  {\"Name\": \"a\"},\r\n  {\"Name\": \"b\"}\r\n]\r\n").unwrap();
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn non_ascii_names_come_through_as_written() {
        let rows = parse_rows(r#"[{"Name":"Café Ñandú 中文 é"}]"#).unwrap();
        assert_eq!(
            row_string(&rows[0], "Name").as_deref(),
            Some("Café Ñandú 中文 é")
        );
    }

    #[test]
    fn broken_output_is_an_error_not_a_panic() {
        assert!(matches!(
            parse_rows("{not json"),
            Err(QueryError::Failed(_))
        ));
    }

    #[test]
    fn blank_strings_count_as_missing() {
        let row = json!({"Name": "  ", "Model": "Disk"});
        assert_eq!(row_string(&row, "Name"), None);
        assert_eq!(row_string(&row, "Model").as_deref(), Some("Disk"));
        assert_eq!(row_string(&row, "Missing"), None);
    }

    #[test]
    fn timeouts_have_a_readable_message() {
        assert_eq!(
            QueryError::Timeout(20).to_string(),
            "the query took longer than 20 seconds"
        );
    }

    #[test]
    fn stderr_is_sorted_into_gaps_and_failures() {
        assert_eq!(
            error_from_stderr("Get-CimInstance : Access is denied.\r\n"),
            QueryError::AccessDenied
        );
        assert_eq!(
            error_from_stderr("Get-CimInstance : Invalid class\r\nAt line:1"),
            QueryError::Unsupported
        );
        assert_eq!(
            error_from_stderr("first problem\nsecond line"),
            QueryError::Failed("first problem".to_string())
        );
        assert_eq!(
            error_from_stderr("  \n"),
            QueryError::Failed("the query failed".to_string())
        );
    }

    #[test]
    fn a_failed_query_is_failed_and_a_gap_is_unavailable() {
        assert_eq!(
            field_from_error::<u8>(&QueryError::Failed("boom".to_string())),
            Field::failed("boom")
        );
        assert_eq!(
            field_from_error::<u8>(&QueryError::Unsupported),
            Field::unavailable("not supported on this system")
        );
    }
}
