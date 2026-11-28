//! Installed drivers from Win32_PnPSignedDriver. Read only.

use crate::model::{Driver, Field};
use crate::platform::{self, QUERY_TIMEOUT, QueryError, row_string};
use serde_json::Value;

const DRIVER_QUERY: &str = "Get-CimInstance Win32_PnPSignedDriver | Select-Object DeviceName, DriverProviderName, DriverVersion, DriverDate, DeviceClass, InfName";

pub fn collect() -> Field<Vec<Driver>> {
    from_query(platform::query_rows(DRIVER_QUERY, QUERY_TIMEOUT))
}

fn from_query(result: Result<Vec<Value>, QueryError>) -> Field<Vec<Driver>> {
    match result {
        Ok(rows) => Field::available(rows.iter().map(to_driver).collect()),
        Err(err @ QueryError::Failed(_)) => Field::failed(err.to_string()),
        Err(err) => Field::unavailable(err.to_string()),
    }
}

fn to_driver(row: &Value) -> Driver {
    Driver {
        device_name: row_string(row, "DeviceName"),
        provider: or_missing(row, "DriverProviderName"),
        version: or_missing(row, "DriverVersion"),
        date: match row_string(row, "DriverDate") {
            Some(text) => Field::available(plain_date(text)),
            None => Field::unavailable("not reported by windows"),
        },
        device_class: row_string(row, "DeviceClass"),
        inf_name: row_string(row, "InfName"),
    }
}

/// Windows sends dates as milliseconds since 1970 inside "/Date(...)/". They're shown as a
/// plain day. Text in any other form is kept as it was written.
fn plain_date(text: String) -> String {
    let millis = text
        .strip_prefix("/Date(")
        .and_then(|rest| rest.strip_suffix(")/"))
        .and_then(|digits| digits.parse::<i64>().ok());
    match millis.and_then(chrono::DateTime::from_timestamp_millis) {
        Some(when) => when.format("%Y-%m-%d").to_string(),
        None => text,
    }
}

fn or_missing(row: &Value, key: &str) -> Field<String> {
    match row_string(row, key) {
        Some(text) => Field::available(text),
        None => Field::unavailable("not reported by windows"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn empty_query_gives_an_empty_list() {
        assert_eq!(from_query(Ok(Vec::new())), Field::available(Vec::new()));
    }

    #[test]
    fn missing_fields_are_unavailable() {
        let driver = to_driver(&json!({"DeviceName": "Test Device"}));
        assert_eq!(driver.device_name.as_deref(), Some("Test Device"));
        assert_eq!(
            driver.provider,
            Field::unavailable("not reported by windows")
        );
        assert_eq!(
            driver.version,
            Field::unavailable("not reported by windows")
        );
        assert_eq!(driver.date, Field::unavailable("not reported by windows"));
        assert_eq!(driver.device_class, None);
        assert_eq!(driver.inf_name, None);
    }

    #[test]
    fn driver_without_a_device_name_is_still_listed() {
        let rows = vec![json!({"DriverVersion": "1.0.0", "InfName": "test.inf"})];
        let drivers = from_query(Ok(rows));
        assert_eq!(drivers.value().map(Vec::len), Some(1));
    }

    #[test]
    fn windows_dates_become_a_plain_day() {
        let driver = to_driver(&json!({"DriverDate": "/Date(1700000000000)/"}));
        assert_eq!(driver.date, Field::available("2023-11-14".to_string()));
    }

    #[test]
    fn other_date_text_is_kept_as_written() {
        let driver = to_driver(&json!({"DriverDate": "2019-03-01"}));
        assert_eq!(driver.date, Field::available("2019-03-01".to_string()));
    }

    #[test]
    fn query_errors_map_to_their_field_state() {
        assert_eq!(
            from_query(Err(QueryError::Timeout(20))),
            Field::unavailable("the query took longer than 20 seconds")
        );
        assert_eq!(
            from_query(Err(QueryError::Failed("boom".to_string()))),
            Field::failed("boom")
        );
    }
}
