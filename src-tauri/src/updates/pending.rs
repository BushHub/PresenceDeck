//! An update downloaded in advance, kept on disk until the next start.
//!
//! The package lies next to the release data it came with. The data is not
//! trusted: the updater checks the package against the built-in key, and the
//! version inside the signature, before it installs anything.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const DIR: &str = "updates";
const PACKAGE: &str = "package";
const RELEASE: &str = "release.json";

pub struct Pending {
    dir: PathBuf,
}

impl Pending {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join(DIR),
        }
    }

    /// Saves a package. The release data goes last, so a package cut short
    /// by a crash is never picked up.
    pub fn save(&self, release: &serde_json::Value, package: &[u8]) -> io::Result<()> {
        self.clear()?;
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join(PACKAGE), package)?;
        fs::write(self.dir.join(RELEASE), release.to_string())
    }

    pub fn package(&self) -> io::Result<Vec<u8>> {
        fs::read(self.dir.join(PACKAGE))
    }

    /// Takes the package off the disk: whatever happens to it next, the
    /// start after this one does not try it again.
    pub fn take(&self) -> Option<(serde_json::Value, Vec<u8>)> {
        let release = fs::read(self.dir.join(RELEASE))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok());
        let package = self.package().ok();
        if let Err(err) = self.clear() {
            // A package that cannot be removed would come back every start.
            eprintln!("PresenceDeck: downloaded update not removed: {err}");
            return None;
        }
        release.zip(package)
    }

    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_dir_all(&self.dir) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::TempDir;
    use serde_json::json;

    #[test]
    fn package_is_taken_once() -> io::Result<()> {
        let dir = TempDir::new("pending");
        let pending = Pending::new(&dir.0);
        assert!(pending.take().is_none());
        pending.save(&json!({"version": "1.0.1"}), b"package")?;
        assert_eq!(pending.package()?, b"package");
        assert_eq!(
            pending.take(),
            Some((json!({"version": "1.0.1"}), b"package".to_vec()))
        );
        assert!(pending.take().is_none());
        Ok(())
    }

    #[test]
    fn package_without_release_data_is_dropped() -> io::Result<()> {
        let dir = TempDir::new("pending-half");
        let pending = Pending::new(&dir.0);
        pending.save(&json!({}), b"package")?;
        fs::remove_file(dir.0.join(DIR).join(RELEASE))?;
        assert!(pending.take().is_none());
        assert!(!dir.0.join(DIR).exists());
        Ok(())
    }

    #[test]
    fn broken_release_data_is_dropped() -> io::Result<()> {
        let dir = TempDir::new("pending-broken");
        let pending = Pending::new(&dir.0);
        pending.save(&json!({}), b"package")?;
        fs::write(dir.0.join(DIR).join(RELEASE), "{ not json")?;
        assert!(pending.take().is_none());
        assert!(!dir.0.join(DIR).exists());
        Ok(())
    }
}
