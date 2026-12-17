//! Explicit requests only. No key appears in a URL, JSON profile, or log.
use anyhow::{Context, Result, bail, ensure};
use keyring::Entry;
use reqwest::{blocking::Client, header::HeaderValue, redirect::Policy};
use serde::Deserialize;
use siputar_desktop::Settings;
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
#[cfg(windows)]
use windows_sys::Win32::Security::Credentials::*;
const BASE: &str = "https://api.elevenlabs.io";
#[cfg(target_os = "macos")]
const SERVICE: &str = "com.disperpusip.siputar.gpui.mac-test";
#[cfg(windows)]
const SERVICE: &str = "com.disperpusip.siputar.gpui";
const ACCOUNT: &str = "elevenlabs-api-key";
const MAX_AUDIO: u64 = 48 * 1024 * 1024;

#[derive(Deserialize, Clone, Debug)]
pub struct Voice {
    pub voice_id: String,
    pub name: String,
}
#[derive(Deserialize)]
struct Catalog {
    voices: Vec<Voice>,
}
#[derive(Deserialize)]
pub struct Usage {
    pub character_count: u64,
    pub character_limit: u64,
}
pub enum Task {
    Voices,
    Generate {
        text: String,
        voice: String,
        model: String,
        language: String,
        folder: PathBuf,
        stability: f64,
        similarity: f64,
        speed: f64,
    },
    FetchHistory,
    Retrieve {
        item: String,
        folder: PathBuf,
    },
}
#[derive(Clone, Deserialize)]
pub struct HistoryItem {
    pub history_item_id: String,
    pub text: String,
    pub voice_name: String,
}
#[derive(Deserialize)]
struct History {
    history: Vec<HistoryItem>,
}
pub enum Response {
    Loaded(Vec<Voice>, Option<Usage>),
    Saved(PathBuf),
    History(Vec<HistoryItem>),
}

fn entry() -> Result<Entry> {
    Ok(Entry::new(SERVICE, ACCOUNT)?)
}
pub fn clear_key() -> Result<()> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.into()),
    }
}
pub fn copy_old() -> Result<()> {
    let existing = Entry::new("com.disperpusip.siputar", ACCOUNT)?
        .get_password()
        .context("No saved SIPUTAR key")?;
    entry()?.set_password(&existing)?;
    Ok(())
}
#[cfg(target_os = "macos")]
pub fn ask_key() -> Result<bool> {
    unsafe extern "C" {
        fn siputar_prompt_api_key(buffer: *mut u8, capacity: usize) -> i32;
    }
    let mut buffer = [0u8; 1024];
    // SAFETY: AppKit runs on the UI thread. The prompt copies at most this many bytes;
    // the buffer is never exposed through arguments, environment, logs, or a file.
    let n = unsafe { siputar_prompt_api_key(buffer.as_mut_ptr(), buffer.len()) };
    let result = (|| {
        if n == -1 {
            return Ok(false);
        }
        ensure!(n > 0 && n as usize <= buffer.len(), "Enter a valid API key");
        let key = std::str::from_utf8(&buffer[..n as usize])?.trim();
        ensure!(
            !key.is_empty() && key.bytes().all(|b| b.is_ascii_graphic()),
            "Enter a valid API key"
        );
        entry()?.set_password(key)?;
        Ok(true)
    })();
    buffer.fill(0);
    result
}
#[cfg(windows)]
pub fn ask_key() -> Result<bool> {
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    let caption = wide("SIPUTAR · ElevenLabs");
    let message = wide(
        "Enter your ElevenLabs API key in the password field. Stored in Windows Credential Manager for SIPUTAR Native only.",
    );
    let target = wide(SERVICE);
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        pszCaptionText: caption.as_ptr(),
        pszMessageText: message.as_ptr(),
        ..Default::default()
    };
    let mut username = wide("ElevenLabs");
    username.resize(514, 0);
    let mut password = vec![0u16; 256];
    let mut save = 0;
    // SAFETY: All strings are terminated and live through the synchronous prompt.
    // DO_NOT_PERSIST keeps the credential dialog from saving its own copy.
    let err = unsafe {
        CredUIPromptForCredentialsW(
            &info,
            target.as_ptr(),
            std::ptr::null(),
            0,
            username.as_mut_ptr(),
            username.len() as _,
            password.as_mut_ptr(),
            password.len() as _,
            &mut save,
            CREDUI_FLAGS_GENERIC_CREDENTIALS
                | CREDUI_FLAGS_ALWAYS_SHOW_UI
                | CREDUI_FLAGS_DO_NOT_PERSIST
                | CREDUI_FLAGS_KEEP_USERNAME,
        )
    };
    let key = String::from_utf16(
        &password[..password
            .iter()
            .position(|v| *v == 0)
            .unwrap_or(password.len())],
    );
    password.fill(0);
    if err == 1223 {
        return Ok(false);
    }
    ensure!(
        err == 0,
        "Windows could not open the credential prompt ({err})"
    );
    let key = key?;
    let key = key.trim();
    ensure!(
        !key.is_empty() && key.bytes().all(|c| c.is_ascii_graphic()),
        "Enter a valid API key"
    );
    entry()?.set_password(key)?;
    Ok(true)
}
pub fn folder(settings: &Settings, root: &Path) -> PathBuf {
    if settings.tts_audio_folder.trim().is_empty() {
        root.join("Audio")
    } else {
        PathBuf::from(&settings.tts_audio_folder)
    }
}
fn web() -> Result<(Client, HeaderValue)> {
    let mut value = HeaderValue::from_str(
        &entry()?
            .get_password()
            .context("Set your ElevenLabs API key first")?,
    )?;
    value.set_sensitive(true);
    Ok((
        Client::builder()
            .https_only(true)
            .redirect(Policy::none())
            .timeout(Duration::from_secs(75))
            .build()?,
        value,
    ))
}
fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|v| v.is_ascii_alphanumeric() || v == b'-' || v == b'_')
}
fn store_audio(response: reqwest::blocking::Response, root: PathBuf) -> Result<Response> {
    let response = response.error_for_status()?;
    let mime = response
        .headers()
        .get("content-type")
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    ensure!(
        mime.starts_with("audio/") || mime.starts_with("application/octet-stream"),
        "The response wasn’t audio"
    );
    ensure!(root.is_absolute(), "Select a local audio folder");
    std::fs::create_dir_all(&root).context("Create audio folder")?;
    let mut temp = tempfile::NamedTempFile::new_in(&root)?;
    let bytes = std::io::copy(&mut response.take(MAX_AUDIO + 1), &mut temp)?;
    ensure!((128..=MAX_AUDIO).contains(&bytes), "Invalid audio size");
    temp.flush()?;
    temp.as_file_mut().sync_all()?;
    let mut sample = rodio::Decoder::try_from(std::fs::File::open(temp.path())?)
        .context("Invalid audio returned by service")?;
    ensure!(sample.next().is_some(), "Empty audio returned by service");
    drop(sample);
    let file = root.join(format!(
        "SIPUTAR-{}-{}.mp3",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        &uuid::Uuid::new_v4().to_string()[..8]
    ));
    temp.persist_noclobber(&file).map_err(|e| e.error)?;
    Ok(Response::Saved(file))
}
pub fn run(task: Task) -> Result<Response> {
    let (client, key) = web()?;
    match task {
        Task::Voices => {
            let list: Catalog = client
                .get(format!("{BASE}/v1/voices"))
                .header("xi-api-key", key.clone())
                .send()?
                .error_for_status()?
                .json()?;
            let usage = client
                .get(format!("{BASE}/v1/user/subscription"))
                .header("xi-api-key", key)
                .send()
                .ok()
                .and_then(|r| r.error_for_status().ok())
                .and_then(|r| r.json::<Usage>().ok());
            ensure!(!list.voices.is_empty(), "No ElevenLabs voices available");
            Ok(Response::Loaded(list.voices, usage))
        }
        Task::Generate {
            text,
            voice,
            model,
            language,
            folder,
            stability,
            similarity,
            speed,
        } => {
            ensure!(
                valid_id(&voice) && valid_id(&model),
                "Select a voice and a model"
            );
            ensure!(
                !text.trim().is_empty() && text.chars().count() <= 5000,
                "Enter 1–5000 characters"
            );
            ensure!(
                ["id", "en"].contains(&language.as_str()),
                "Choose Indonesian or English"
            );
            let body = serde_json::json!({"text":text,"model_id":model,"language_code":language,"voice_settings":{"stability":stability,"similarity_boost":similarity,"speed":speed}});
            let result = client
                .post(format!(
                    "{BASE}/v1/text-to-speech/{voice}?output_format=mp3_44100_128"
                ))
                .header("xi-api-key", key)
                .json(&body)
                .send()?;
            store_audio(result, folder)
        }
        Task::FetchHistory => {
            let history: History = client
                .get(format!("{BASE}/v1/history?page_size=50"))
                .header("xi-api-key", key)
                .send()?
                .error_for_status()?
                .json()?;
            Ok(Response::History(history.history))
        }
        Task::Retrieve { item, folder } => {
            if !valid_id(&item) {
                bail!("Invalid history item");
            }
            let response = client
                .get(format!("{BASE}/v1/history/{item}/audio"))
                .header("xi-api-key", key)
                .send()?;
            store_audio(response, folder)
        }
    }
}
/// Only the filenames are indexed. Text and credentials are not copied to logs.
pub fn recordings(folder: &Path) -> Vec<PathBuf> {
    let Ok(dir) = std::fs::read_dir(folder) else {
        return vec![];
    };
    let mut files: Vec<_> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|v| v.eq_ignore_ascii_case("mp3")))
        .collect();
    files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    files
}
