//! Hardware inspection through WMI. Every read goes through `query_rows`, and nothing here
//! changes the system.

use crate::model::{Cpu, Field, Gpu, Hardware, MemoryModule, Motherboard, PhysicalDrive};
use crate::platform::{QUERY_TIMEOUT, field_from_error, query_rows, row_string};
use serde_json::Value;

const NOT_REPORTED: &str = "not reported by windows";
const PLACEHOLDER: &str = "the firmware left a placeholder value";
const PLACEHOLDERS: [&str; 6] = [
    "to be filled by o.e.m.",
    "default string",
    "system product name",
    "not specified",
    "unknown",
    "base board",
];

pub fn collect() -> Hardware {
    Hardware {
        cpu: read(
            "Get-CimInstance Win32_Processor | Select-Object Name, NumberOfCores, NumberOfLogicalProcessors",
            cpu,
        ),
        motherboard: read(
            "Get-CimInstance Win32_BaseBoard | Select-Object Manufacturer, Product, Version",
            motherboard,
        ),
        memory_modules: read(
            "Get-CimInstance Win32_PhysicalMemory | Select-Object DeviceLocator, Manufacturer, PartNumber, Capacity, Speed",
            memory_modules,
        ),
        gpus: read(
            "Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion, VideoProcessor",
            gpus,
        ),
        drives: read(
            "Get-CimInstance Win32_DiskDrive | Select-Object Index, Model, InterfaceType, Size, MediaType",
            drives,
        ),
    }
}

fn read<T>(script: &str, map: fn(&[Value]) -> Field<T>) -> Field<T> {
    match query_rows(script, QUERY_TIMEOUT) {
        Ok(rows) => map(&rows),
        Err(err) => field_from_error(&err),
    }
}

fn cpu(rows: &[Value]) -> Field<Cpu> {
    match rows.first() {
        None => Field::unavailable("no processors were reported"),
        Some(row) => Field::available(Cpu {
            name: text(row, "Name"),
            physical_cores: number_field(row, "NumberOfCores"),
            logical_cores: number_field(row, "NumberOfLogicalProcessors"),
        }),
    }
}

fn motherboard(rows: &[Value]) -> Field<Motherboard> {
    match rows.first() {
        None => Field::unavailable("no baseboard was reported"),
        Some(row) => Field::available(Motherboard {
            manufacturer: board_text(row, "Manufacturer"),
            product: board_text(row, "Product"),
            version: board_text(row, "Version"),
        }),
    }
}

fn memory_modules(rows: &[Value]) -> Field<Vec<MemoryModule>> {
    list(rows, "no memory modules were reported", memory_module)
}

fn memory_module(row: &Value) -> MemoryModule {
    MemoryModule {
        slot: text(row, "DeviceLocator"),
        manufacturer: text(row, "Manufacturer"),
        part_number: text(row, "PartNumber"),
        capacity_bytes: number_field(row, "Capacity"),
        speed_mhz: number_field(row, "Speed"),
    }
}

fn gpus(rows: &[Value]) -> Field<Vec<Gpu>> {
    list(rows, "no video controllers were reported", gpu)
}

fn gpu(row: &Value) -> Gpu {
    Gpu {
        name: text(row, "Name"),
        driver_version: text(row, "DriverVersion"),
        processor: text(row, "VideoProcessor"),
    }
}

fn drives(rows: &[Value]) -> Field<Vec<PhysicalDrive>> {
    if rows.is_empty() {
        return Field::unavailable("no physical drives were reported");
    }
    Field::available(
        rows.iter()
            .enumerate()
            .map(|(position, row)| physical_drive(position, row))
            .collect(),
    )
}

// Windows lists drives in index order, so the position stands in when Index is missing.
fn physical_drive(position: usize, row: &Value) -> PhysicalDrive {
    let fallback = u32::try_from(position).unwrap_or(u32::MAX);
    PhysicalDrive {
        index: number(row, "Index")
            .and_then(|index| u32::try_from(index).ok())
            .unwrap_or(fallback),
        model: text(row, "Model"),
        interface: text(row, "InterfaceType"),
        size_bytes: number_field(row, "Size"),
        media_type: text(row, "MediaType"),
    }
}

fn list<T>(rows: &[Value], none: &str, item: fn(&Value) -> T) -> Field<Vec<T>> {
    if rows.is_empty() {
        return Field::unavailable(none);
    }
    Field::available(rows.iter().map(item).collect())
}

/// Firmware fills the baseboard strings with placeholders, so those count as no value.
fn board_text(row: &Value, key: &str) -> Field<String> {
    match row.get(key).and_then(Value::as_str).map(str::trim) {
        None => Field::unavailable(NOT_REPORTED),
        Some(text)
            if text.is_empty() || PLACEHOLDERS.iter().any(|p| text.eq_ignore_ascii_case(p)) =>
        {
            Field::unavailable(PLACEHOLDER)
        }
        Some(text) => Field::available(text.to_string()),
    }
}

fn text(row: &Value, key: &str) -> Field<String> {
    or_missing(row_string(row, key))
}

fn number_field<T: TryFrom<u64>>(row: &Value, key: &str) -> Field<T> {
    or_missing(number(row, key).and_then(|value| T::try_from(value).ok()))
}

/// WMI sends big numbers as JSON numbers, but a string is accepted too.
fn number(row: &Value, key: &str) -> Option<u64> {
    match row.get(key)? {
        Value::Number(value) => value.as_u64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn or_missing<T>(value: Option<T>) -> Field<T> {
    value.map_or_else(|| Field::unavailable(NOT_REPORTED), Field::available)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::QueryError;
    use serde_json::json;

    #[test]
    fn placeholder_board_text_is_unavailable() {
        let row = json!({
            "Manufacturer": "To Be Filled By O.E.M.",
            "Product": "Default string",
            "Version": "  "
        });
        let board = motherboard(&[row]);
        assert_eq!(
            board,
            Field::available(Motherboard {
                manufacturer: Field::unavailable(PLACEHOLDER),
                product: Field::unavailable(PLACEHOLDER),
                version: Field::unavailable(PLACEHOLDER),
            })
        );
    }

    #[test]
    fn real_board_text_is_available() {
        let row = json!({"Manufacturer": "ASUSTeK COMPUTER INC.", "Product": "PRIME B550M-A", "Version": "Rev 1.xx"});
        let board = motherboard(&[row]);
        assert_eq!(
            board.value().map(|b| b.product.clone()),
            Some(Field::available("PRIME B550M-A".to_string()))
        );
    }

    #[test]
    fn missing_board_field_is_not_reported() {
        let row = json!({"Manufacturer": "ASUSTeK COMPUTER INC.", "Product": "PRIME B550M-A"});
        let board = motherboard(&[row]);
        assert_eq!(
            board.value().map(|b| b.version.clone()),
            Some(Field::unavailable(NOT_REPORTED))
        );
    }

    #[test]
    fn empty_query_is_unavailable() {
        assert!(matches!(cpu(&[]), Field::Unavailable { .. }));
        assert!(matches!(memory_modules(&[]), Field::Unavailable { .. }));
        assert!(matches!(gpus(&[]), Field::Unavailable { .. }));
        assert!(matches!(drives(&[]), Field::Unavailable { .. }));
    }

    #[test]
    fn memory_capacity_is_bytes_and_speed_is_mhz() {
        let row = json!({"DeviceLocator": "DIMM A", "Capacity": 8589934592u64, "Speed": "3200"});
        let module = memory_module(&row);
        assert_eq!(module.slot, Field::available("DIMM A".to_string()));
        assert_eq!(module.capacity_bytes, Field::available(8_589_934_592));
        assert_eq!(module.speed_mhz, Field::available(3200));
    }

    #[test]
    fn serial_numbers_are_never_copied() {
        let memory = json!({"DeviceLocator": "DIMM A", "SerialNumber": "MEM-SN-70411"});
        let disk = json!({"Index": 0, "Model": "Disk", "SerialNumber": "DSK-SN-30922"});
        assert!(!format!("{:?}", memory_module(&memory)).contains("MEM-SN-70411"));
        assert!(!format!("{:?}", physical_drive(0, &disk)).contains("DSK-SN-30922"));
    }

    #[test]
    fn query_errors_map_to_unavailable_or_failed() {
        let denied: Field<u8> = field_from_error(&QueryError::AccessDenied);
        assert_eq!(
            denied,
            Field::unavailable(QueryError::AccessDenied.to_string())
        );
        let broken: Field<u8> = field_from_error(&QueryError::Failed("boom".to_string()));
        assert_eq!(broken, Field::failed("boom"));
    }

    #[test]
    fn drive_index_comes_from_windows_when_it_is_there() {
        let disk = json!({"Index": 3, "Model": "Disk"});
        assert_eq!(physical_drive(0, &disk).index, 3);
        let no_index = json!({"Model": "Disk"});
        assert_eq!(physical_drive(2, &no_index).index, 2);
    }
}
