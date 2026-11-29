//! Drive health from WMI and the storage stack. Volumes come from sysinfo in the caller. Nothing
//! here changes the system.

use crate::model::{DriveHealth, Field, Storage};
use crate::platform::{QUERY_TIMEOUT, QueryError, field_from_error, query_rows, row_string};
use serde_json::Value;

const NO_HEALTH_DATA: &str = "this system reports no drive health data";
const NOT_REPORTED: &str = "not reported by windows";
const UNKNOWN_DRIVE: &str = "unknown drive";
const PREDICTION_SCRIPT: &str = "Get-CimInstance -Namespace root/wmi -ClassName MSStorageDriver_FailurePredictStatus | Select-Object InstanceName, PredictFailure";
const STATUS_SCRIPT: &str = "Get-PhysicalDisk | Select-Object FriendlyName, HealthStatus";

/// The rows from one query, or why it gave none.
type Rows = Result<Vec<Value>, QueryError>;

pub fn collect() -> Storage {
    Storage {
        volumes: Field::unavailable("set by the caller"),
        drive_health: drive_health(&read(PREDICTION_SCRIPT), &read(STATUS_SCRIPT)),
    }
}

fn read(script: &str) -> Rows {
    query_rows(script, QUERY_TIMEOUT)
}

/// One entry per disk from the physical disk list. Failure predictions are matched to a disk by
/// name, and any prediction that matches no disk is still listed so it is never hidden.
fn drive_health(predictions: &Rows, statuses: &Rows) -> Field<Vec<DriveHealth>> {
    let empty = Vec::new();
    let prediction_rows = predictions.as_ref().unwrap_or(&empty);
    let status_rows = statuses.as_ref().unwrap_or(&empty);
    if prediction_rows.is_empty() && status_rows.is_empty() {
        // Two empty answers mean the system reports no health data. A query that went wrong is
        // shown as failed instead, with its error.
        let failure = predictions
            .as_ref()
            .err()
            .into_iter()
            .chain(statuses.as_ref().err())
            .find(|err| matches!(err, QueryError::Failed(_)));
        return match failure {
            Some(err) => field_from_error(err),
            None => Field::unavailable(NO_HEALTH_DATA),
        };
    }

    let mut drives: Vec<DriveHealth> = status_rows
        .iter()
        .map(|status| {
            let model = disk_model(status);
            let prediction = prediction_rows.iter().find(|row| names_match(row, &model));
            DriveHealth {
                health_status: or_missing(row_string(status, "HealthStatus")),
                predicts_failure: predicts_failure(predictions, prediction),
                model,
            }
        })
        .collect();

    // A prediction with no matching disk has no status of its own. Its health is the status
    // query's reason, which is a failure when that query failed.
    let health_reason: Field<String> = match statuses {
        Err(err) => field_from_error(err),
        Ok(_) => Field::unavailable(NOT_REPORTED),
    };
    drives.extend(
        prediction_rows
            .iter()
            .filter(|row| {
                !status_rows
                    .iter()
                    .any(|status| names_match(row, &disk_model(status)))
            })
            .map(|row| DriveHealth {
                model: device_name(row),
                health_status: health_reason.clone(),
                predicts_failure: predicts_failure(predictions, Some(row)),
            }),
    );
    Field::available(drives)
}

fn predicts_failure(predictions: &Rows, prediction: Option<&Value>) -> Field<bool> {
    match (predictions, prediction) {
        (Err(err), _) => field_from_error(err),
        (Ok(_), Some(row)) => or_missing(row.get("PredictFailure").and_then(Value::as_bool)),
        (Ok(_), None) => Field::unavailable(NOT_REPORTED),
    }
}

fn disk_model(status: &Value) -> String {
    row_string(status, "FriendlyName").unwrap_or_else(|| UNKNOWN_DRIVE.to_string())
}

fn device_name(prediction: &Value) -> String {
    row_string(prediction, "InstanceName").unwrap_or_else(|| UNKNOWN_DRIVE.to_string())
}

fn names_match(prediction: &Value, model: &str) -> bool {
    row_string(prediction, "InstanceName")
        .is_some_and(|name| device_key(&name).contains(&device_key(model)))
}

// Device paths write the spaces in a model name as underscores.
fn device_key(text: &str) -> String {
    text.trim().replace(' ', "_").to_lowercase()
}

fn or_missing<T>(value: Option<T>) -> Field<T> {
    value.map_or_else(|| Field::unavailable(NOT_REPORTED), Field::available)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn predicted_failure_is_matched_to_its_disk() {
        let statuses = Ok(vec![
            json!({"FriendlyName": "WDC WD10EZEX-00BN5A0", "HealthStatus": "Warning"}),
        ]);
        let predictions = Ok(vec![json!({
            "InstanceName": "SCSI\\DISK&VEN_WDC&PROD_WD10EZEX\\WDC_WD10EZEX-00BN5A0_____\\4&1&0",
            "PredictFailure": true
        })]);
        assert_eq!(
            drive_health(&predictions, &statuses),
            Field::available(vec![DriveHealth {
                model: "WDC WD10EZEX-00BN5A0".to_string(),
                health_status: Field::available("Warning".to_string()),
                predicts_failure: Field::available(true),
            }])
        );
    }

    #[test]
    fn no_rows_from_either_query_is_unavailable() {
        assert_eq!(
            drive_health(&Ok(Vec::new()), &Ok(Vec::new())),
            Field::unavailable(NO_HEALTH_DATA)
        );
    }

    #[test]
    fn denied_prediction_query_keeps_the_disk_unavailable_not_failed() {
        let predictions = Err(QueryError::AccessDenied);
        let statuses = Ok(vec![
            json!({"FriendlyName": "Samsung SSD 980", "HealthStatus": "Healthy"}),
        ]);
        assert_eq!(
            drive_health(&predictions, &statuses),
            Field::available(vec![DriveHealth {
                model: "Samsung SSD 980".to_string(),
                health_status: Field::available("Healthy".to_string()),
                predicts_failure: Field::unavailable(QueryError::AccessDenied.to_string()),
            }])
        );
    }

    #[test]
    fn a_missing_wmi_class_is_unavailable() {
        let predictions = Err(QueryError::Unsupported);
        let statuses = Ok(vec![
            json!({"FriendlyName": "Disk A", "HealthStatus": "Healthy"}),
        ]);
        let Field::Available { value } = drive_health(&predictions, &statuses) else {
            panic!("the disk should stay in the list");
        };
        assert_eq!(
            value[0].predicts_failure,
            Field::unavailable(QueryError::Unsupported.to_string())
        );
    }

    #[test]
    fn a_failed_prediction_query_is_failed() {
        let predictions = Err(QueryError::Failed("boom".to_string()));
        let statuses = Ok(vec![
            json!({"FriendlyName": "Disk A", "HealthStatus": "Healthy"}),
        ]);
        let Field::Available { value } = drive_health(&predictions, &statuses) else {
            panic!("the disk should stay in the list");
        };
        assert_eq!(value[0].predicts_failure, Field::failed("boom"));
        assert_eq!(
            value[0].health_status,
            Field::available("Healthy".to_string())
        );
    }

    #[test]
    fn a_failed_status_query_with_no_predictions_is_failed() {
        assert_eq!(
            drive_health(
                &Ok(Vec::new()),
                &Err(QueryError::Failed("boom".to_string()))
            ),
            Field::failed("boom")
        );
    }

    #[test]
    fn drive_without_health_data_stays_listed_as_unavailable() {
        let statuses = Ok(vec![json!({"FriendlyName": "Disk A"})]);
        let predictions = Ok(Vec::new());
        let Field::Available { value } = drive_health(&predictions, &statuses) else {
            panic!("the disk should stay in the list");
        };
        assert_eq!(value[0].health_status, Field::unavailable(NOT_REPORTED));
        assert_eq!(value[0].predicts_failure, Field::unavailable(NOT_REPORTED));
    }

    #[test]
    fn unmatched_predicted_failure_is_still_listed() {
        let statuses = Ok(Vec::new());
        let predictions = Ok(vec![
            json!({"InstanceName": "IDE\\DISK_OTHER", "PredictFailure": true}),
        ]);
        assert_eq!(
            drive_health(&predictions, &statuses),
            Field::available(vec![DriveHealth {
                model: "IDE\\DISK_OTHER".to_string(),
                health_status: Field::unavailable(NOT_REPORTED),
                predicts_failure: Field::available(true),
            }])
        );
    }
}
