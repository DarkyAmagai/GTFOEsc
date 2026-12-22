//! The local copy of the data, so it is not downloaded on every query and works offline.

use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Context as _;
use etcetera::BaseStrategy as _;
use gtfoesc_logic::is_fresh;
use reqwest::Url;

use crate::gtfo_client::BASE_URL;

const ONE_DAY: u64 = 24 * 60 * 60;
const MAX_AGE: u64 = 7 * ONE_DAY;

pub struct Cache {
    path: PathBuf,
}

pub struct Saved {
    pub json: Vec<u8>,
    seconds: u64,
}

impl Cache {
    /// Each address has its own copy, so a mirror is never mistaken for GTFOBins.
    pub fn for_url(base_url: &Url) -> anyhow::Result<Self> {
        let folder = etcetera::choose_base_strategy()
            .context("could not find your home directory")?
            .cache_dir()
            .join("gtfoesc");
        let file = if base_url.as_str().trim_end_matches('/') == BASE_URL {
            "api.json".to_string()
        } else {
            let mut file = String::from("api-");
            for b in base_url.as_str().bytes() {
                if b.is_ascii_alphanumeric() {
                    file.push(b.into());
                } else {
                    file += &format!("_{b:02x}");
                }
            }
            file + ".json"
        };
        Ok(Self {
            path: folder.join(file),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// `None` if there is no copy yet.
    pub fn read(&self) -> anyhow::Result<Option<Saved>> {
        let json = match std::fs::read(&self.path) {
            Ok(json) => json,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                return Err(e).with_context(|| format!("could not read {}", self.path.display()));
            }
        };
        let seconds = to_seconds(std::fs::metadata(&self.path)?.modified()?);
        Ok(Some(Saved { json, seconds }))
    }

    /// Writes to a separate file and swaps it in one step: there is never a half-written copy.
    pub fn write(&self, json: &[u8]) -> anyhow::Result<()> {
        let folder = self
            .path
            .parent()
            .context("the local copy has no folder to be saved in")?;
        std::fs::create_dir_all(folder)?;
        let mut temporary = tempfile::NamedTempFile::new_in(folder)?;
        temporary.write_all(json)?;
        temporary.persist(&self.path)?;
        Ok(())
    }
}

impl Saved {
    pub fn is_fresh(&self) -> bool {
        is_fresh(self.seconds, to_seconds(SystemTime::now()), MAX_AGE)
    }

    pub fn age_in_days(&self) -> u64 {
        to_seconds(SystemTime::now()).saturating_sub(self.seconds) / ONE_DAY
    }
}

fn to_seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
