//! Empties the user's temp folder, after the person has seen how big it is. Only files inside
//! %TEMP% are touched. Links and junctions are never followed. A file that cannot be removed, such
//! as one another program has open, is skipped and counted.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Folders deeper than this are not walked. Temp folders are shallow, so this is only a guard.
const MAX_DEPTH: usize = 12;

/// What a scan found. Nothing is changed by a scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JunkScan {
    pub files: u64,
    pub bytes: u64,
}

/// What a clean removed, and what it could not remove.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JunkReport {
    pub removed_files: u64,
    pub freed_bytes: u64,
    /// Files that are still there because they could not be removed.
    pub locked: u64,
}

/// The folder cleaned: the user's temp folder.
pub fn temp_folder() -> PathBuf {
    std::env::temp_dir()
}

pub fn scan(root: &Path) -> JunkScan {
    let mut scan = JunkScan::default();
    scan_dir(root, 0, &mut scan);
    scan
}

pub fn clean(root: &Path) -> JunkReport {
    let mut report = JunkReport::default();
    clean_dir(root, 0, &mut report);
    report
}

fn scan_dir(dir: &Path, depth: usize, scan: &mut JunkScan) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Some((kind, meta)) = plain_entry(&entry) else {
            continue;
        };
        if kind.is_dir() {
            if depth < MAX_DEPTH {
                scan_dir(&entry.path(), depth + 1, scan);
            }
        } else if kind.is_file() {
            scan.files += 1;
            scan.bytes += meta.len();
        }
    }
}

fn clean_dir(dir: &Path, depth: usize, report: &mut JunkReport) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Some((kind, meta)) = plain_entry(&entry) else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            if depth < MAX_DEPTH {
                clean_dir(&path, depth + 1, report);
            }
            // Removed only when it is empty by now. A folder with anything left in it stays.
            let _ = fs::remove_dir(&path);
        } else if kind.is_file() {
            match fs::remove_file(&path) {
                Ok(()) => {
                    report.removed_files += 1;
                    report.freed_bytes += meta.len();
                }
                // Gone since the folder was listed, so it is neither removed nor locked.
                Err(err) if err.kind() == ErrorKind::NotFound => {}
                Err(_) => report.locked += 1,
            }
        }
    }
}

/// The type and size of an entry, when it is a plain file or folder. Links, junctions and entries
/// that cannot be read give None, so nothing is followed through them.
fn plain_entry(entry: &fs::DirEntry) -> Option<(fs::FileType, fs::Metadata)> {
    let kind = entry.file_type().ok()?;
    let meta = entry.metadata().ok()?;
    (!kind.is_symlink() && !is_reparse_point(&meta)).then_some((kind, meta))
}

/// Junctions and other reparse points look like folders. They are never walked, so a clean cannot
/// reach past the temp folder.
#[cfg(windows)]
fn is_reparse_point(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_meta: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder under the system temp folder, so a test never touches anything else.
    fn test_folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sysscope-junk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("nested")).unwrap();
        dir
    }

    /// One one-byte file in each folder of a chain `levels` folders deep. Returns the files, top first.
    fn nested_files(root: &Path, levels: usize) -> Vec<PathBuf> {
        let mut folder = root.to_path_buf();
        let mut files = Vec::new();
        for _ in 0..levels {
            fs::create_dir_all(&folder).unwrap();
            let file = folder.join("f.tmp");
            fs::write(&file, b"x").unwrap();
            files.push(file);
            folder = folder.join("d");
        }
        files
    }

    #[test]
    fn scan_counts_files_and_bytes_without_changing_them() {
        let dir = test_folder("scan");
        fs::write(dir.join("a.tmp"), vec![0u8; 100]).unwrap();
        fs::write(dir.join("nested").join("b.tmp"), vec![0u8; 50]).unwrap();

        let found = scan(&dir);
        assert_eq!(found.files, 2);
        assert_eq!(found.bytes, 150);
        assert!(dir.join("a.tmp").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_stops_at_the_depth_limit() {
        let dir = test_folder("depth-scan");
        nested_files(&dir, MAX_DEPTH + 3);

        // Files in the top MAX_DEPTH + 1 folders are counted. The ones below are not.
        assert_eq!(scan(&dir).files, (MAX_DEPTH + 1) as u64);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clean_removes_files_and_keeps_the_folder() {
        let dir = test_folder("clean");
        fs::write(dir.join("a.tmp"), vec![0u8; 100]).unwrap();
        fs::write(dir.join("nested").join("b.tmp"), vec![0u8; 50]).unwrap();

        let report = clean(&dir);
        assert_eq!(report.removed_files, 2);
        assert_eq!(report.freed_bytes, 150);
        assert_eq!(report.locked, 0);
        assert!(!dir.join("a.tmp").exists());
        assert!(dir.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clean_leaves_files_below_the_depth_limit() {
        let dir = test_folder("depth-clean");
        let files = nested_files(&dir, MAX_DEPTH + 3);

        let report = clean(&dir);
        assert_eq!(report.removed_files, (MAX_DEPTH + 1) as u64);
        assert!(!files[MAX_DEPTH].exists());
        assert!(files[MAX_DEPTH + 1].exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn clean_counts_a_file_in_use_as_locked() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = test_folder("locked");
        fs::write(dir.join("free.tmp"), vec![0u8; 10]).unwrap();
        fs::write(dir.join("busy.tmp"), vec![0u8; 20]).unwrap();
        // Without sharing, Windows refuses to delete the file while this handle is open.
        let busy = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(dir.join("busy.tmp"))
            .unwrap();

        let report = clean(&dir);
        drop(busy);
        assert_eq!(report.removed_files, 1);
        assert_eq!(report.freed_bytes, 10);
        assert_eq!(report.locked, 1);
        assert!(dir.join("busy.tmp").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn clean_does_not_follow_a_junction() {
        use std::os::windows::process::CommandExt;

        let base = test_folder("junction");
        let root = base.join("temp");
        let target = base.join("target");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("keep.tmp"), vec![0u8; 30]).unwrap();
        let link = root.join("link");
        let made = std::process::Command::new("cmd")
            .arg("/C")
            .raw_arg(format!(
                "mklink /J \"{}\" \"{}\"",
                link.display(),
                target.display()
            ))
            .status();
        assert!(made.is_ok_and(|status| status.success()));

        assert_eq!(scan(&root).files, 0);
        let report = clean(&root);
        assert_eq!(report.removed_files, 0);
        assert!(target.join("keep.tmp").exists());

        // Remove the junction itself first, so no cleanup can reach the target.
        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(&base);
    }
}
