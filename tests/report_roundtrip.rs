use chrono::Utc;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use sysscope::model::{Cpu, Field, Hardware, Memory, Motherboard, Os, Snapshot, Storage, Volume};
use sysscope::reports::{self, Format};

fn snapshot() -> Snapshot {
    Snapshot {
        taken_at: Utc::now(),
        os: Os {
            name: "Test OS".into(),
            version: "1.0".into(),
            kernel: "1.0".into(),
            architecture: "x86_64".into(),
        },
        uptime_secs: 3_600,
        memory: Memory {
            total_bytes: 8_000_000_000,
            used_bytes: 4_000_000_000,
            available_bytes: 4_000_000_000,
        },
        hardware: Hardware {
            cpu: Field::available(Cpu {
                name: Field::available("Intel <Core> & Co".into()),
                physical_cores: Field::available(4),
                logical_cores: Field::available(8),
            }),
            motherboard: Field::available(Motherboard {
                manufacturer: Field::unavailable("not reported by firmware"),
                product: Field::available("Test Board".into()),
                version: Field::available("1.0".into()),
            }),
            memory_modules: Field::available(Vec::new()),
            gpus: Field::available(Vec::new()),
            drives: Field::available(Vec::new()),
        },
        storage: Storage {
            volumes: Field::available(vec![Volume {
                mount: "C:\\".into(),
                filesystem: Field::available("NTFS".into()),
                total_bytes: 100,
                available_bytes: 50,
                removable: false,
            }]),
            drive_health: Field::available(Vec::new()),
        },
        startup: Field::available(Vec::new()),
        drivers: Field::available(Vec::new()),
    }
}

/// A folder for this test run, inside the target folder. The real temp folder is not used.
fn test_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()))
}

#[test]
fn json_and_html_reports_are_written_and_readable() {
    let dir = test_dir("roundtrip");
    let report = reports::build(snapshot()).unwrap();
    let json_path = reports::write_report(Format::Json, &report, &dir).unwrap();
    let html_path = reports::write_report(Format::Html, &report, &dir).unwrap();

    let json_text = fs::read_to_string(&json_path).unwrap();
    let html = fs::read_to_string(&html_path).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    let json: Value = serde_json::from_str(&json_text).unwrap();
    assert_eq!(json["schema_version"], 1);
    let unavailable = json["unavailable"].as_array().unwrap();
    assert!(
        unavailable
            .iter()
            .any(|gap| gap["area"] == "hardware.motherboard.manufacturer")
    );
    assert!(html.contains("Intel &lt;Core&gt; &amp; Co"));
    assert!(!html.contains("Intel <Core>"));
}

#[test]
fn writing_creates_the_folder_and_reports_a_clear_error_when_it_cannot() {
    let report = reports::build(snapshot()).unwrap();

    // A folder that is created on the way.
    let nested = test_dir("nested").join("a").join("b");
    let path = reports::write_report(Format::Json, &report, &nested).unwrap();
    assert!(path.is_file());
    fs::remove_dir_all(test_dir("nested")).unwrap();

    // A file where the folder should be cannot become a folder.
    let blocker = test_dir("blocked");
    fs::create_dir_all(blocker.parent().unwrap()).unwrap();
    fs::write(&blocker, "not a folder").unwrap();
    let error = reports::write_report(Format::Html, &report, &blocker.join("out")).unwrap_err();
    let _ = fs::remove_file(&blocker);
    assert!(format!("{error:#}").contains("failed to create"));
}
