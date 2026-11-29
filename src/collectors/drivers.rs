//! Installed drivers from Win32_PnPSignedDriver. Read only.

use crate::model::{Driver, Field};
use crate::platform::{self, QUERY_TIMEOUT, QueryError, field_from_error, row_string};
use chrono::{DateTime, Local, TimeZone};
use serde_json::Value;

const DRIVER_QUERY: &str = "Get-CimInstance Win32_PnPSignedDriver | Select-Object DeviceName, DriverProviderName, DriverVersion, DriverDate, DeviceClass, InfName";

pub fn collect() -> Field<Vec<Driver>> {
    from_query(platform::query_rows(DRIVER_QUERY, QUERY_TIMEOUT))
}

fn from_query(result: Result<Vec<Value>, QueryError>) -> Field<Vec<Driver>> {
    match result {
        Ok(rows) => Field::available(rows.iter().map(to_driver).collect()),
        Err(err) => field_from_error(&err),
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

/// Windows sends dates as milliseconds since 1970 inside "/Date(...)/". They're shown as the day
/// on this computer, which is the day Windows shows. Text in any other form is kept as written.
fn plain_date(text: String) -> String {
    plain_date_in(text, &Local)
}

fn plain_date_in<Z: TimeZone>(text: String, zone: &Z) -> String {
    let millis = text
        .strip_prefix("/Date(")
        .and_then(|rest| rest.strip_suffix(")/"))
        .and_then(|digits| digits.parse::<i64>().ok());
    match millis.and_then(DateTime::from_timestamp_millis) {
        Some(when) => when.with_timezone(zone).date_naive().to_string(),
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
    use chrono::{FixedOffset, Utc};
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
        assert_eq!(
            plain_date_in("/Date(1700000000000)/".to_string(), &Utc),
            "2023-11-14"
        );
    }

    #[test]
    fn windows_dates_show_the_day_on_this_computer() {
        // 2023-11-13 22:00 UTC is already 2023-11-14 in a zone two hours ahead of UTC.
        let text = "/Date(1699912800000)/".to_string();
        let ahead = FixedOffset::east_opt(2 * 3600).unwrap();
        assert_eq!(plain_date_in(text.clone(), &Utc), "2023-11-13");
        assert_eq!(plain_date_in(text, &ahead), "2023-11-14");
    }

    #[test]
    fn a_date_that_cannot_be_converted_is_kept_as_written() {
        let text = "/Date(not-a-number)/".to_string();
        assert_eq!(plain_date_in(text.clone(), &Utc), text);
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
