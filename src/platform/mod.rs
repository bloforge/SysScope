//! The platform layer. All calls to Windows live here, so the collectors and the window never
//! touch PowerShell, the registry, or WMI directly. Other systems get stubs that report the
//! query as unsupported.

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

/// The two registry roots the startup collector reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryRoot {
    CurrentUser,
    LocalMachine,
}

/// Quotes a value for a PowerShell single-quoted string. Use it for every value that goes into
/// a script, such as a file path.
pub fn ps_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// Parses the JSON that `query_rows` prints. PowerShell prints a single object without brackets
/// and a list with them, so both come back as a list of rows.
pub fn parse_rows(json: &str) -> Result<Vec<serde_json::Value>, QueryError> {
    let trimmed = json.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let value: serde_json::Value = serde_json::from_str(trimmed)
        .map_err(|err| QueryError::Failed(format!("bad query output: {err}")))?;
    Ok(match value {
        serde_json::Value::Array(rows) => rows,
        other => vec![other],
    })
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

    #[test]
    fn quotes_single_quotes_for_powershell() {
        assert_eq!(ps_quote("C:\\Users\\it's me"), "'C:\\Users\\it''s me'");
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
        let row = serde_json::json!({"Name": "  ", "Model": "Disk"});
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
}
