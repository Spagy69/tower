//! One running instance per data folder. Two would both want the dongle (which only one program
//! can open) and would overwrite each other's settings. Short CLI commands (`tower nodes`, `tower
//! net`) take no lock: they talk to the running instance's broker.
//!
//! The lock is an OS file lock on `tower.lock` ([`Paths::lock`](tower_host::paths::Paths::lock)),
//! so it goes away with the process, also after a crash. The file names the holder for messages.
//! Locks work on read-only files too: a lock file created by another user still guards the
//! folder. Lifted from tower-bridge's `lock.rs`.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, Write};
use std::path::Path;

/// Held while the instance runs; dropping it releases the folder.
#[derive(Debug)]
pub struct InstanceLock {
    _file: File,
}

/// Who holds the lock, as far as the file says (`None` where the platform does not let others
/// read a locked file, as on Windows).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    pub program: Option<String>,
    pub pid: Option<u32>,
}

impl std::fmt::Display for Holder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.program, self.pid) {
            (Some(program), Some(pid)) => write!(f, "{program} (process {pid})"),
            (Some(program), None) => write!(f, "{program}"),
            _ => write!(f, "another TOWER program"),
        }
    }
}

impl InstanceLock {
    /// Take the lock for `program` (one word: the file holds `program pid`), or say who has it.
    pub fn acquire(path: &Path, program: &str) -> std::io::Result<Result<Self, Holder>> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Not truncated before the lock is ours: it names the holder.
        let opened = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path);
        let (mut file, writable) = match opened {
            Ok(file) => (file, true),
            // Someone else's file: it can still be locked, only not named.
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => (File::open(path)?, false),
            Err(e) => return Err(e),
        };
        // `holder()` takes the lock for an instant to probe it: try again a few times before
        // calling the folder taken.
        let mut tries = 0;
        let locked = loop {
            match file.try_lock() {
                Err(TryLockError::WouldBlock) if tries < 10 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
                other => break other,
            }
        };
        match locked {
            Ok(()) => {
                if writable {
                    file.set_len(0)?;
                    file.rewind()?;
                    writeln!(file, "{program} {}", std::process::id())?;
                    file.flush()?;
                }
                Ok(Ok(Self { _file: file }))
            }
            Err(TryLockError::WouldBlock) => Ok(Err(read_holder(&mut file))),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }

    /// Who runs now, without taking the lock; `None` when nobody does.
    pub fn holder(path: &Path) -> Option<Holder> {
        let mut file = File::open(path).ok()?;
        match file.try_lock() {
            // Free: released again when `file` closes.
            Ok(()) => None,
            Err(TryLockError::WouldBlock) => Some(read_holder(&mut file)),
            Err(TryLockError::Error(_)) => None,
        }
    }
}

fn read_holder(file: &mut File) -> Holder {
    let mut text = String::new();
    let _ = file.read_to_string(&mut text);
    let mut words = text.split_whitespace();
    Holder {
        program: words.next().map(str::to_string),
        pid: words.next().and_then(|p| p.parse().ok()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_instance_learns_who_runs() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("tower.lock");
        assert_eq!(InstanceLock::holder(&path), None, "no file yet");
        let first = InstanceLock::acquire(&path, "tower-gui")?;
        assert!(first.is_ok());
        let second = InstanceLock::acquire(&path, "tower")?;
        let holder = second.err();
        assert!(holder.is_some(), "locked");
        if cfg!(unix) {
            let pid = std::process::id();
            assert_eq!(
                holder,
                Some(Holder {
                    program: Some("tower-gui".into()),
                    pid: Some(pid)
                })
            );
            assert_eq!(InstanceLock::holder(&path).and_then(|h| h.pid), Some(pid));
        }
        drop(first);
        assert_eq!(InstanceLock::holder(&path), None, "released");
        assert!(InstanceLock::acquire(&path, "tower")?.is_ok());
        Ok(())
    }

    #[test]
    fn the_folder_is_created_for_the_lock() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("a/b/tower.lock");
        assert!(InstanceLock::acquire(&path, "tower-gui")?.is_ok());
        Ok(())
    }
}
