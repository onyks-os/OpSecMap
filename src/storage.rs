// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! Reading and writing map files on disk, shared by every frontend.
//!
//! Reading refuses any file larger than [`MAX_FILE_BYTES`]. Writing goes through
//! a temporary file in the same folder, so an interrupted save never leaves a
//! half-written map. These functions move bytes only: whether they are plain
//! JSON or an encrypted map is decided by the caller.

use std::fmt;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// The largest map file that [`read_map_file`] accepts: 1 MiB.
///
/// The limit stops a huge file, chosen by mistake, from filling memory before
/// it is even parsed.
pub const MAX_FILE_BYTES: u64 = 1_048_576; // 1MiB

/// Reads the whole file at `path` as bytes; [`into_text`] turns them into text.
///
/// The bytes are not checked: an encrypted map file is not text.
///
/// # Errors
///
/// Returns [`StorageError::Io`] if the file cannot be opened or read, and
/// [`StorageError::TooLarge`] if it is larger than [`MAX_FILE_BYTES`].
pub fn read_map_file(path: &Path) -> Result<Vec<u8>, StorageError> {
    let file = File::open(path).map_err(StorageError::Io)?;
    let mut reader = file.take(MAX_FILE_BYTES + 1);
    let mut buffer: Vec<u8> = Vec::new();
    reader.read_to_end(&mut buffer).map_err(StorageError::Io)?;
    if buffer.len() as u64 > MAX_FILE_BYTES {
        return Err(StorageError::TooLarge);
    }
    Ok(buffer)
}

/// Writes `contents` to `path`, replacing any existing file in a single step.
///
/// The text is first written to `path` with `.tmp` appended and flushed to disk;
/// the temporary file is then renamed over `path`. If a step fails, the
/// temporary file is removed and the previous file at `path`, if any, is left
/// unchanged.
///
/// # Errors
///
/// Returns [`StorageError::Io`] if the temporary file cannot be created,
/// written, flushed or renamed.
pub fn write_map_file(path: &Path, contents: &[u8]) -> Result<(), StorageError> {
    let tmp = temporary_path(path);
    if let Err(error) = write_then_rename(&tmp, path, contents) {
        let _ = fs::remove_file(&tmp);
        return Err(StorageError::Io(error));
    }
    Ok(())
}

/// Checks that [`write_map_file`] can create its temporary file next to `path`,
/// by creating that file and removing it at once.
///
/// A frontend calls it before asking for a password, so a missing folder or a
/// denied permission is reported before the user types anything. The check can
/// still be overtaken by a change on disk before the real write, which then
/// fails normally.
///
/// # Errors
///
/// Returns [`StorageError::Io`] if the temporary file cannot be created.
pub fn check_writable(path: &Path) -> Result<(), StorageError> {
    let tmp = temporary_path(path);
    File::create(&tmp).map_err(StorageError::Io)?;
    let _ = fs::remove_file(&tmp);
    Ok(())
}

/// The temporary file used while writing `path`: `path` with `.tmp` appended.
fn temporary_path(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    PathBuf::from(tmp)
}

/// Creates `tmp`, writes `contents` to it, flushes it to disk and renames it
/// to `path`.
///
/// # Errors
///
/// Returns the first I/O error. It does not remove `tmp`; [`write_map_file`]
/// does that.
fn write_then_rename(tmp: &Path, path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut file = File::create(tmp)?;
    file.write_all(contents)?;
    file.sync_all()?;
    fs::rename(tmp, path)?;
    Ok(())
}

/// Reads the bytes of a map file as UTF-8 text, without copying them.
///
/// The returned text borrows from `bytes`, so it stays valid only as long as
/// `bytes` does.
///
/// # Errors
///
/// Returns [`StorageError::Io`] with [`std::io::ErrorKind::InvalidData`] if
/// `bytes` is not valid UTF-8.
pub fn into_text(bytes: &[u8]) -> Result<&str, StorageError> {
    std::str::from_utf8(bytes).map_err(|error| {
        StorageError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, error))
    })
}

/// An error while reading or writing a map file.
#[derive(Debug)]
#[non_exhaustive]
pub enum StorageError {
    /// The operating system reported an error, such as a missing file or a
    /// denied permission.
    Io(std::io::Error),
    /// The file is larger than [`MAX_FILE_BYTES`].
    TooLarge,
}

/// Describes the error in one lowercase line, for error output.
impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StorageError::Io(error) => write!(f, "cannot access the map file: {error}"),
            StorageError::TooLarge => {
                write!(f, "map file is larger than {MAX_FILE_BYTES} bytes")
            }
        }
    }
}

impl std::error::Error for StorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StorageError::Io(error) => Some(error),
            StorageError::TooLarge => None,
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::{read_map_file, write_map_file, StorageError, MAX_FILE_BYTES};
    use std::fs;
    use std::path::PathBuf;

    /// A fresh folder for one test, removed by the test when it passes.
    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("opsecmap-storage-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).expect("test folder must be created");
        dir
    }

    #[test]
    fn written_bytes_read_back_and_no_temporary_file_remains() {
        let dir = folder("round-trip");
        let path = dir.join("map.opsecmap");

        write_map_file(&path, b"first").expect("write must succeed");
        write_map_file(&path, b"second").expect("overwrite must succeed");

        assert_eq!(read_map_file(&path).expect("read must succeed"), b"second");
        assert_eq!(fs::read_dir(&dir).expect("folder must list").count(), 1);
        fs::remove_dir_all(&dir).expect("test folder must be removed");
    }

    #[test]
    fn a_file_over_the_limit_is_refused() {
        let dir = folder("too-large");
        let path = dir.join("map.json");
        let size = usize::try_from(MAX_FILE_BYTES).expect("limit fits in usize");
        fs::write(&path, vec![b' '; size + 1]).expect("fixture must be written");

        assert!(matches!(read_map_file(&path), Err(StorageError::TooLarge)));
        fs::remove_dir_all(&dir).expect("test folder must be removed");
    }
}
