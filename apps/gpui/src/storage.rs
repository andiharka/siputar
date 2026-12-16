use super::*;
use anyhow::{Context, bail};
use std::{
    fs::{self, File},
    io::{BufReader, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
const MAX_CONFIG: u64 = 16 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Document {
    #[serde(default)]
    schema: Option<u32>,
    config: Config,
}

fn read(path: &Path) -> Result<Document> {
    let file = File::open(path).with_context(|| format!("Open {}", path.display()))?;
    ensure!(
        file.metadata()?.len() <= MAX_CONFIG,
        "Configuration too large"
    );
    let document: Document =
        serde_json::from_reader(BufReader::new(file)).context("Invalid app-config.json")?;
    ensure!(
        matches!(document.schema, None | Some(1)),
        "Newer configuration format. Update SIPUTAR first."
    );
    Ok(document)
}
pub fn import_legacy(path: &Path) -> Result<Config> {
    let mut config = read(path)?.config;
    // Never silently arm the new player or enable a second startup entry.
    config.paused = true;
    config.settings.run_on_startup = false;
    // Do not save raw secrets, even if manually added to the old store.
    config
        .settings
        .extra
        .retain(|k, _| !k.to_lowercase().contains("apikey") && !k.to_lowercase().contains("token"));
    for s in &mut config.schedules {
        if s.active_days.is_empty() || s.media.is_empty() {
            s.enabled = false;
        }
    }
    config.validate()?;
    Ok(config)
}

fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("Invalid configuration path")?;
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    temp.as_file_mut().sync_all()?;
    temp.persist(path).map_err(|e| e.error)?;
    #[cfg(unix)]
    File::open(parent)?.sync_all()?;
    Ok(())
}

/// Keep the old Tauri data read-only. Lock only the native profile.
pub struct Profile {
    pub root: PathBuf,
    _guard: File,
}
impl Profile {
    pub fn open(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("instance.lock"))?;
        lock.try_lock()
            .context("The native SIPUTAR player is already running. Open it from the tray.")?;
        Ok(Self { root, _guard: lock })
    }
    pub fn file(&self) -> PathBuf {
        self.root.join("app-config.json")
    }
    pub fn load(&self) -> Result<Config> {
        if !self.file().try_exists()? {
            return Ok(Config::default());
        }
        let config = read(&self.file())?.config;
        config.validate()?;
        Ok(config)
    }
    pub fn save(&self, config: &Config) -> Result<()> {
        config.validate()?;
        let bytes = serde_json::to_vec_pretty(&Document {
            schema: Some(1),
            config: config.clone(),
        })?;
        ensure!(bytes.len() as u64 <= MAX_CONFIG, "Configuration too large");
        let path = self.file();
        if path.try_exists()? {
            // Never overwrite evidence of a corrupted or future configuration.
            self.load()?;
            replace(
                &self.root.join("app-config.previous.json"),
                &fs::read(&path)?,
            )?;
        }
        replace(&path, &bytes)
    }
    pub fn recover(&self) -> Result<Config> {
        let backup = self.root.join("app-config.previous.json");
        let config = read(&backup)?.config;
        config.validate()?;
        let damaged = self.file();
        if !damaged.is_file() {
            bail!("No configuration to recover");
        }
        let quarantine = self
            .root
            .join(format!("app-config.damaged-{}.json", Uuid::new_v4()));
        fs::copy(&damaged, quarantine)?;
        let mut safe = config;
        safe.paused = true;
        replace(
            &damaged,
            &serde_json::to_vec_pretty(&Document {
                schema: Some(1),
                config: safe.clone(),
            })?,
        )?;
        Ok(safe)
    }
}
