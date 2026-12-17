//! Explicit generation and read-only account requests. No key appears in a URL, profile, or log.
use crate::speech_protocol::{
    self, Catalog, GenerateRequest, HistoryPage, ModelSpec, ServiceError, Usage, VoicePage,
};
use anyhow::{Context, Result, bail, ensure};
use keyring::Entry;
use reqwest::{blocking::Client, header::HeaderValue, redirect::Policy};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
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

pub enum Task {
    Load,
    Generate {
        request: GenerateRequest,
        folder: PathBuf,
        scripts: PathBuf,
    },
    RefreshUsage,
    FetchHistory(Option<String>),
    Retrieve {
        item: String,
        text: Option<String>,
        folder: PathBuf,
        scripts: PathBuf,
    },
}
pub enum Response {
    Loaded(Catalog),
    Generated(PathBuf),
    Saved(PathBuf),
    History(HistoryPage),
    Usage(Option<Usage>),
    ScriptNotSaved(PathBuf, bool),
}
pub type Completion = (u64, Result<Response>);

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
pub fn ask_key(indonesian: bool) -> Result<bool> {
    unsafe extern "C" {
        fn siputar_prompt_api_key(buffer: *mut u8, capacity: usize, indonesian: bool) -> i32;
    }
    let mut buffer = [0u8; 1024];
    // SAFETY: AppKit runs on the UI thread. The prompt copies at most this many bytes;
    // the buffer is never exposed through arguments, environment, logs, or a file.
    let n = unsafe { siputar_prompt_api_key(buffer.as_mut_ptr(), buffer.len(), indonesian) };
    finish_key_prompt(&mut buffer, n, |key| {
        entry()?.set_password(key)?;
        Ok(())
    })
}

#[cfg(target_os = "macos")]
fn finish_key_prompt(
    buffer: &mut [u8],
    n: i32,
    save: impl FnOnce(&str) -> Result<()>,
) -> Result<bool> {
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
        save(key)?;
        Ok(true)
    })();
    for byte in buffer {
        // SAFETY: Each byte is in this uniquely borrowed stack buffer. Volatile
        // writes keep the wipe from being removed as a dead store.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    result
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn canceled_or_invalid_key_never_reaches_storage() {
        for (sample, length, canceled) in [
            (b"example-only".as_slice(), -1, true),
            (b"no spaces allowed".as_slice(), 17, false),
            (b" ".as_slice(), 1, false),
            (b"x".as_slice(), 5, false),
        ] {
            let mut data = sample.to_vec();
            let result = finish_key_prompt(&mut data, length, |_| panic!("Must not save"));
            if canceled {
                assert!(!result.unwrap());
            } else {
                assert!(result.is_err());
            }
            assert!(data.iter().all(|&byte| byte == 0));
        }
    }

    #[test]
    fn recording_source_is_local_exact_and_never_exposed_in_export_folder() {
        let root = tempfile::tempdir().unwrap();
        let audio = root.path().join("ExportedAudio");
        let recording = audio.join("SIPUTAR-fictional.mp3");
        let scripts = script_folder(&root.path().join("PrivateProfile"));
        std::fs::create_dir(&audio).unwrap();
        std::fs::write(&recording, b"fictional").unwrap();
        assert!(recording_excerpt(&recording, &scripts).is_none());
        assert!(matches!(
            saved_recording(
                recording.clone(),
                &scripts,
                Some("Buka perpustakaan.\nSelamat datang."),
                true
            ),
            Response::Generated(_)
        ));
        assert_eq!(
            recording_excerpt(&recording, &scripts).as_deref(),
            Some("Buka perpustakaan. Selamat datang.")
        );
        assert_eq!(std::fs::read_dir(&audio).unwrap().count(), 1);
        assert!(
            recording_excerpt(
                &root
                    .path()
                    .join("Other")
                    .join(recording.file_name().unwrap()),
                &scripts
            )
            .is_none()
        );
        assert!(matches!(
            saved_recording(recording.clone(), &scripts, Some("Do not overwrite"), false),
            Response::ScriptNotSaved(_, false)
        ));
        assert!(recording.is_file());
        assert_eq!(
            recording_excerpt(&recording, &scripts).as_deref(),
            Some("Buka perpustakaan. Selamat datang.")
        );
        std::fs::write(script_file(&recording, &scripts).unwrap(), b"{bad").unwrap();
        assert!(recording_excerpt(&recording, &scripts).is_none());
    }

    #[test]
    fn accepted_fictional_key_reaches_only_injected_storage_once() {
        let mut data = *b" demo-fixture-only ";
        let mut saved = 0;
        let len = data.len() as i32;
        assert!(
            finish_key_prompt(&mut data, len, |key| {
                assert!(key == "demo-fixture-only");
                saved += 1;
                Ok(())
            })
            .unwrap()
        );
        assert_eq!(saved, 1);
        assert!(data.iter().all(|&byte| byte == 0));
    }
}

#[cfg(windows)]
pub fn ask_key(_indonesian: bool) -> Result<bool> {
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
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(75))
            .build()?,
        value,
    ))
}
fn status(mut response: reqwest::blocking::Response) -> Result<reqwest::blocking::Response> {
    let http = response.status();
    if http.is_success() {
        return Ok(response);
    }
    let mut bytes = Vec::new();
    let _ = (&mut response).take(16 * 1024).read_to_end(&mut bytes);
    Err(ServiceError::classify(http.as_u16(), &bytes).into())
}

fn decode<T: DeserializeOwned>(response: reqwest::blocking::Response) -> Result<T> {
    let bytes = status(response)?.take(8 * 1024 * 1024);
    serde_json::from_reader(bytes).context("Invalid ElevenLabs response")
}

fn store_audio(
    response: reqwest::blocking::Response,
    root: PathBuf,
    mut temp: tempfile::NamedTempFile,
) -> Result<PathBuf> {
    let mime = response
        .headers()
        .get("content-type")
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    ensure!(
        mime.starts_with("audio/") || mime.starts_with("application/octet-stream"),
        "The response wasn’t audio"
    );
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
    Ok(file)
}
fn fetch_usage(client: &Client, key: HeaderValue) -> Option<Usage> {
    client
        .get(format!("{BASE}/v1/user/subscription"))
        .header("xi-api-key", key)
        .timeout(Duration::from_secs(8))
        .send()
        .ok()
        .and_then(|response| decode::<Usage>(response).ok())
}

pub fn run(task: Task) -> Result<Response> {
    let (client, key) = web()?;
    match task {
        Task::Load => {
            let models: Vec<ModelSpec> = decode(
                client
                    .get(format!("{BASE}/v1/models"))
                    .header("xi-api-key", key.clone())
                    .send()?,
            )?;
            let voices = speech_protocol::paged_voices(|token| {
                let mut url = reqwest::Url::parse(&format!("{BASE}/v2/voices"))?;
                {
                    let mut query = url.query_pairs_mut();
                    query
                        .append_pair("page_size", "100")
                        .append_pair("include_custom_rates", "false")
                        .append_pair("include_total_count", "false");
                    if let Some(token) = token {
                        query.append_pair("next_page_token", token);
                    }
                }
                decode::<VoicePage>(client.get(url).header("xi-api-key", key.clone()).send()?)
            })?;
            // An optional User/Subscription read scope must not stop a working
            // Voices + Text to Speech key. Missing balance is always unknown.
            let usage = fetch_usage(&client, key);
            Ok(Response::Loaded(Catalog {
                models,
                voices,
                usage,
            }))
        }
        Task::Generate {
            request,
            folder,
            scripts,
        } => speech_protocol::with_audio_output(&folder, |temp| {
            let result = status(
                client
                    .post(format!("{BASE}{}", request.path))
                    .header("xi-api-key", key)
                    .json(&request.body)
                    .send()
                    .map_err(|_| ServiceError::Uncertain)?,
            )?;
            let path =
                store_audio(result, folder.clone(), temp).map_err(|_| ServiceError::AudioSave)?;
            Ok(saved_recording(
                path,
                &scripts,
                request.body["text"].as_str(),
                true,
            ))
        }),
        Task::RefreshUsage => Ok(Response::Usage(fetch_usage(&client, key))),
        Task::FetchHistory(cursor) => {
            let mut url = reqwest::Url::parse(&format!("{BASE}/v1/history"))?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("page_size", &speech_protocol::HISTORY_PAGE_SIZE.to_string())
                    .append_pair("sort_direction", "desc");
                if let Some(id) = &cursor {
                    ensure!(speech_protocol::valid_id(id), "Invalid history cursor");
                    q.append_pair("start_after_history_item_id", id);
                }
            }
            let response = status(client.get(url).header("xi-api-key", key).send()?)?;
            let mut page = HistoryPage::decode(response.take(8 * 1024 * 1024))?;
            if page.next == cursor {
                page.next = None;
            }
            Ok(Response::History(page))
        }
        Task::Retrieve {
            item,
            text,
            folder,
            scripts,
        } => {
            if !speech_protocol::valid_id(&item) {
                bail!("Invalid history item");
            }
            let temp = speech_protocol::prepare_audio(&folder)?;
            let response = status(
                client
                    .get(format!("{BASE}/v1/history/{item}/audio"))
                    .header("xi-api-key", key)
                    .send()?,
            )?;
            let path = store_audio(response, folder, temp)?;
            Ok(saved_recording(path, &scripts, text.as_deref(), false))
        }
    }
}
// Keep scripts in the app profile, not beside exported audio in a folder
// that might be shared. Older recordings without a match stay playable.
const MAX_SCRIPT_BYTES: u64 = 512 * 1024;
const MAX_SCRIPT_JSON: u64 = MAX_SCRIPT_BYTES * 6 + 64 * 1024;

#[derive(Serialize, Deserialize)]
struct RecordingScript {
    recording: PathBuf,
    text: String,
}

pub fn script_folder(root: &Path) -> PathBuf {
    root.join("RecordingScripts")
}

fn script_file(recording: &Path, scripts: &Path) -> Option<PathBuf> {
    let mut name = recording.file_name()?.to_os_string();
    name.push(".json");
    Some(scripts.join(name))
}

fn saved_recording(
    path: PathBuf,
    scripts: &Path,
    source: Option<&str>,
    generated: bool,
) -> Response {
    if let Some(text) = source.filter(|s| !s.trim().is_empty())
        && write_script(&path, scripts, text).is_err()
    {
        return Response::ScriptNotSaved(path, generated);
    }
    if generated {
        Response::Generated(path)
    } else {
        Response::Saved(path)
    }
}

fn write_script(recording: &Path, scripts: &Path, text: &str) -> Result<()> {
    ensure!(text.len() as u64 <= MAX_SCRIPT_BYTES, "Script is too large");
    let path = script_file(recording, scripts).context("Invalid recording path")?;
    std::fs::create_dir_all(scripts)?;
    let mut temp = tempfile::NamedTempFile::new_in(scripts)?;
    serde_json::to_writer(
        &mut temp,
        &RecordingScript {
            recording: recording.to_path_buf(),
            text: text.into(),
        },
    )?;
    temp.flush()?;
    temp.persist_noclobber(&path).map_err(|e| e.error)?;
    Ok(())
}

pub fn recording_excerpt(recording: &Path, scripts: &Path) -> Option<String> {
    let script = script_file(recording, scripts)?;
    let metadata = std::fs::symlink_metadata(&script).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_SCRIPT_JSON {
        return None;
    }
    let body: RecordingScript =
        serde_json::from_reader(std::fs::File::open(script).ok()?.take(MAX_SCRIPT_JSON + 1))
            .ok()?;
    if body.recording != recording || body.text.len() as u64 > MAX_SCRIPT_BYTES {
        return None;
    }
    speech_protocol::history_label(Some(&body.text), 220)
}

/// Only MP3s are indexed as playable recordings. Scripts are local metadata.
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
