//! ElevenLabs catalog validation, credit estimates and wire shapes. No I/O or credentials.
use anyhow::{Context as _, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

pub const V3: &str = "eleven_v3";
pub const FLASH: &str = "eleven_flash_v2_5";
pub const MULTILINGUAL: &str = "eleven_multilingual_v2";
pub const TURBO: &str = "eleven_turbo_v2_5";
pub const MODELS: &[(&str, &str)] = &[
    (V3, "Eleven v3"),
    (FLASH, "Flash v2.5"),
    (MULTILINGUAL, "Multilingual v2"),
    (TURBO, "Turbo v2.5"),
];
pub const OUTPUT: &str = "mp3_44100_128";

pub fn model_label(id: &str) -> Option<&'static str> {
    MODELS
        .iter()
        .find_map(|&(key, label)| (id == key).then_some(label))
}

pub fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

#[derive(Clone, Debug, Deserialize)]
pub struct Voice {
    pub voice_id: String,
    pub name: String,
    pub category: Option<String>,
    sharing: Option<VoiceSharing>,
}

#[derive(Clone, Debug, Deserialize)]
struct VoiceSharing {
    rate: Option<f64>,
    fiat_rate: Option<f64>,
    financial_rewards_enabled: Option<bool>,
}

impl Voice {
    fn has_nonstandard_rates(&self) -> bool {
        self.sharing.as_ref().is_some_and(|s| {
            s.financial_rewards_enabled == Some(true)
                || s.rate.is_some_and(|n| n != 0.0)
                || s.fiat_rate.is_some_and(|n| n != 0.0)
        })
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct ModelSpec {
    pub model_id: String,
    can_do_text_to_speech: Option<bool>,
    requires_alpha_access: Option<bool>,
    serves_pro_voices: Option<bool>,
    maximum_text_length_per_request: Option<usize>,
    languages: Option<Vec<Language>>,
    token_cost_factor: Option<f64>,
    model_rates: Option<Rates>,
}

#[derive(Clone, Debug, Deserialize)]
struct Language {
    language_id: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Rates {
    character_cost_multiplier: f64,
    cost_discount_multiplier: Option<f64>,
}

impl ModelSpec {
    pub fn offered(&self) -> bool {
        model_label(&self.model_id).is_some()
            && self.can_do_text_to_speech == Some(true)
            && self.requires_alpha_access != Some(true)
    }

    pub fn limit(&self) -> usize {
        let documented = match self.model_id.as_str() {
            FLASH | TURBO => 40_000,
            MULTILINGUAL => 10_000,
            _ => 5_000,
        };
        self.maximum_text_length_per_request
            .filter(|&n| n > 0)
            .map_or(documented, |n| n.min(documented))
    }

    pub fn supports_language(&self, lang: &str) -> bool {
        matches!(lang, "id" | "en")
            && self
                .languages
                .as_ref()
                .is_none_or(|languages| languages.iter().any(|l| l.language_id == lang))
    }

    pub fn supports_voice(&self, voice: &Voice) -> bool {
        valid_id(&voice.voice_id)
            && !(self.serves_pro_voices == Some(false)
                && voice.category.as_deref() == Some("professional"))
    }

    pub fn can_tune(&self) -> bool {
        matches!(self.model_id.as_str(), FLASH | TURBO | MULTILINGUAL)
    }

    pub fn estimate(&self, chars: usize, voice: &Voice) -> Option<u64> {
        if !self.offered() || !self.supports_voice(voice) || voice.has_nonstandard_rates() {
            return None;
        }
        let factor = if let Some(rates) = &self.model_rates {
            rates.character_cost_multiplier * rates.cost_discount_multiplier.unwrap_or(1.)
        } else {
            self.token_cost_factor
                .unwrap_or(match self.model_id.as_str() {
                    FLASH | TURBO => 0.5,
                    _ => 1.,
                })
        };
        if !factor.is_finite() || factor <= 0. || factor > 100. {
            return None;
        }
        let cost = chars as f64 * factor;
        // Round the estimate up to a whole credit, avoiding binary roundoff
        // such as 100 * 1.1 yielding 110.00000000000001.
        Some((cost - 1e-9).ceil().max(if chars > 0 { 1. } else { 0. }) as u64)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Usage {
    pub character_count: u64,
    pub character_limit: u64,
}

impl Usage {
    pub fn remaining(&self) -> u64 {
        self.character_limit.saturating_sub(self.character_count)
    }

    pub fn remaining_percent(&self) -> u8 {
        let remaining = self.remaining();
        if remaining == 0 {
            return 0;
        }
        // Never round a nonempty balance to 0% (or a partially used one to 100%).
        ((u128::from(remaining) * 100 / u128::from(self.character_limit)).max(1)) as u8
    }

    pub fn is_low(&self) -> bool {
        self.remaining_percent() <= 15
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Catalog {
    pub models: Vec<ModelSpec>,
    pub voices: Vec<Voice>,
    pub usage: Option<Usage>,
}

#[derive(Deserialize)]
pub struct VoicePage {
    voices: Vec<Voice>,
    has_more: bool,
    next_page_token: Option<String>,
}

// Bound total work against a broken cursor or an unexpectedly huge catalog.
pub fn paged_voices(
    mut fetch: impl FnMut(Option<&str>) -> Result<VoicePage>,
) -> Result<Vec<Voice>> {
    let mut voices = Vec::new();
    let mut tokens = HashSet::new();
    let mut ids = HashSet::new();
    let mut token: Option<String> = None;
    for _ in 0..40 {
        let page = fetch(token.as_deref())?;
        voices.extend(page.voices.into_iter().filter(|v| {
            valid_id(&v.voice_id) && !v.name.trim().is_empty() && ids.insert(v.voice_id.clone())
        }));
        if !page.has_more {
            return Ok(voices);
        }
        token = page
            .next_page_token
            .filter(|t| !t.is_empty() && t.len() <= 4096 && tokens.insert(t.clone()));
        ensure!(
            token.is_some(),
            "Voice catalog returned an invalid page token"
        );
    }
    bail!("Voice catalog exceeded the supported number of pages")
}

pub const HISTORY_PAGE_SIZE: usize = 25;

/// A history item must have a path-safe ID; display metadata is optional.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoryItem {
    pub id: String,
    pub text: Option<String>,
    pub voice_name: Option<String>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct HistoryPage {
    pub items: Vec<HistoryItem>,
    pub skipped: usize,
    pub next: Option<String>,
}

impl HistoryPage {
    pub fn decode(reader: impl std::io::Read) -> Result<Self> {
        #[derive(Deserialize)]
        struct Envelope {
            // Required: missing, null or non-array history is a protocol error.
            history: Vec<serde_json::Value>,
            #[serde(default)]
            has_more: bool,
            last_history_item_id: Option<String>,
        }
        let envelope: Envelope =
            serde_json::from_reader(reader).map_err(|_| ServiceError::InvalidHistory)?;
        let next = if envelope.has_more {
            Some(
                envelope
                    .last_history_item_id
                    .filter(|id| valid_id(id))
                    .ok_or(ServiceError::InvalidHistory)?,
            )
        } else {
            None
        };
        if envelope.history.len() > HISTORY_PAGE_SIZE {
            return Err(ServiceError::InvalidHistory.into());
        }
        let mut seen = HashSet::new();
        let mut items = Vec::with_capacity(envelope.history.len());
        let mut skipped = 0;
        for row in envelope.history {
            let Some(id) = row["history_item_id"].as_str().filter(|id| valid_id(id)) else {
                skipped += 1;
                continue;
            };
            if !seen.insert(id.to_owned()) {
                continue;
            }
            items.push(HistoryItem {
                id: id.to_owned(),
                text: history_label(row["text"].as_str(), 220),
                voice_name: history_label(row["voice_name"].as_str(), 100),
            });
        }
        Ok(Self {
            items,
            skipped,
            next,
        })
    }
}

pub fn history_label(value: Option<&str>, max: usize) -> Option<String> {
    let value = value?.trim();
    if value.is_empty() {
        return None;
    }
    // The history list shows excerpts, not a copy of entire private scripts.
    let mut characters = value.chars();
    let mut label = characters.by_ref().take(max).collect::<String>();
    if characters.next().is_some() {
        label.push('…');
    }
    Some(label.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    pub stability: f64,
    pub similarity_boost: f64,
    pub speed: f64,
}

#[derive(Serialize)]
struct VoiceSettings {
    stability: f64,
    similarity_boost: f64,
    speed: f64,
}

#[derive(Serialize)]
struct SpeechBody<'a> {
    text: &'a str,
    model_id: &'a str,
    language_code: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    voice_settings: Option<VoiceSettings>,
}

pub struct GenerateRequest {
    pub path: String,
    pub body: serde_json::Value,
}

pub fn generation_request(
    spec: &ModelSpec,
    voice: &Voice,
    text: &str,
    language: &str,
    tuning: Tuning,
) -> Result<GenerateRequest> {
    ensure!(
        spec.offered(),
        "Selected model is not available in the catalog"
    );
    ensure!(
        spec.supports_voice(voice),
        "Selected voice is not supported by this model"
    );
    ensure!(
        spec.supports_language(language),
        "Selected language is not supported by this model"
    );
    ensure!(
        !text.trim().is_empty() && text.chars().count() <= spec.limit(),
        "Enter between 1 and {} characters",
        spec.limit()
    );
    let settings = if spec.can_tune() {
        ensure!(
            (0. ..=1.).contains(&tuning.stability)
                && (0. ..=1.).contains(&tuning.similarity_boost)
                && (0.7..=1.2).contains(&tuning.speed),
            "Invalid voice settings"
        );
        Some(VoiceSettings {
            stability: tuning.stability,
            similarity_boost: tuning.similarity_boost,
            speed: tuning.speed,
        })
    } else {
        // Eleven v3 uses its native defaults. The v2 speed and similarity
        // settings are not supported and v2's continuous stability is not reused.
        None
    };
    Ok(GenerateRequest {
        path: format!(
            "/v1/text-to-speech/{}?output_format={OUTPUT}",
            voice.voice_id
        ),
        body: serde_json::to_value(SpeechBody {
            text,
            model_id: &spec.model_id,
            language_code: language,
            voice_settings: settings,
        })?,
    })
}

// Reserve the exact temp file used for the response before sending text or
// spending credits. An invalid or unwritable destination cannot cost a credit.
pub fn prepare_audio(root: &Path) -> Result<tempfile::NamedTempFile> {
    ensure!(root.is_absolute(), "Select an absolute recordings folder");
    std::fs::create_dir_all(root).context("Create recordings folder")?;
    tempfile::NamedTempFile::new_in(root).context("Open a recording in this folder")
}

pub fn with_audio_output<T>(
    root: &Path,
    send_once: impl FnOnce(tempfile::NamedTempFile) -> Result<T>,
) -> Result<T> {
    send_once(prepare_audio(root)?)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceError {
    Authentication,
    Credits,
    Permission,
    ModelAccess,
    VoiceAccess,
    Rate,
    Concurrency,
    Busy,
    TextTooLong,
    Uncertain,
    AudioSave,
    InvalidHistory,
    Other(u16),
}

impl std::fmt::Display for ServiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ElevenLabs request failed: {self:?}")
    }
}
impl std::error::Error for ServiceError {}

impl ServiceError {
    pub fn classify(status: u16, bytes: &[u8]) -> Self {
        let body: serde_json::Value = serde_json::from_slice(bytes).unwrap_or_default();
        let detail = &body["detail"];
        // Never surface or log the raw provider message, which may contain input text.
        for code in [detail["code"].as_str(), detail["status"].as_str()]
            .into_iter()
            .flatten()
        {
            match code {
                "invalid_api_key" | "missing_api_key" => return Self::Authentication,
                "quota_exceeded" | "insufficient_credits" => return Self::Credits,
                "model_access_denied" | "model_not_found" | "model_not_allowed" => {
                    return Self::ModelAccess;
                }
                "voice_not_found" | "voice_access_denied" | "voice_not_allowed" => {
                    return Self::VoiceAccess;
                }
                "missing_permissions"
                | "permission_denied"
                | "insufficient_scope"
                | "paid_plan_required" => return Self::Permission,
                "rate_limit_exceeded" => return Self::Rate,
                "concurrent_limit_exceeded" | "too_many_concurrent_requests" => {
                    return Self::Concurrency;
                }
                "system_busy" => return Self::Busy,
                "text_too_long" | "max_character_limit_exceeded" => return Self::TextTooLong,
                _ => {}
            }
        }
        match status {
            401 => Self::Authentication,
            402 => Self::Credits,
            403 => Self::Permission,
            429 => Self::Rate,
            503 => Self::Busy,
            n => Self::Other(n),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json};

    #[test]
    fn credit_percent_is_bounded_and_does_not_hide_the_last_credit() {
        for (used, limit, remaining, percent, low) in [
            (0, 0, 0, 0, true),
            (11, 10, 0, 0, true),
            (9_999, 10_000, 1, 1, true),
            (8_500, 10_000, 1_500, 15, true),
            (8_400, 10_000, 1_600, 16, false),
            (1, 10_000, 9_999, 99, false),
            (0, u64::MAX, u64::MAX, 100, false),
        ] {
            let usage = Usage {
                character_count: used,
                character_limit: limit,
            };
            assert_eq!(
                (usage.remaining(), usage.remaining_percent(), usage.is_low()),
                (remaining, percent, low)
            );
        }
    }

    #[test]
    fn history_rejects_oversized_pages_and_requires_an_usable_continuation() {
        let rows: Vec<_> = (0..HISTORY_PAGE_SIZE + 1)
            .map(|n| json!({"history_item_id": format!("item-{n}")}))
            .collect();
        let too_large = json!({"history": rows, "has_more": false});
        assert!(HistoryPage::decode(too_large.to_string().as_bytes()).is_err());
        for cursor in [serde_json::Value::Null, json!(""), json!("../bad")] {
            let invalid = json!({"history": [], "has_more": true, "last_history_item_id": cursor});
            assert!(HistoryPage::decode(invalid.to_string().as_bytes()).is_err());
        }
        let empty_but_more =
            json!({"history": [], "has_more": true, "last_history_item_id": "continue"});
        assert_eq!(
            HistoryPage::decode(empty_but_more.to_string().as_bytes())
                .unwrap()
                .next
                .as_deref(),
            Some("continue")
        );
    }

    #[test]
    fn history_allows_nullable_and_missing_display_metadata() {
        let page = HistoryPage::decode(
            r#"{
          "history": [
            {"history_item_id":"fixture-A", "date_unix":1714650306,
             "voice_name":"Demo Narrator", "text":"  Library opens at eight.  ",
             "source":"TTS", "state":null, "model_id":null},
            {"history_item_id":"fixture-B", "voice_name":null, "text":null,
             "dialogue":[{"voice_id":"fixture-voice", "text":"Synthetic dialogue"}]},
            {"history_item_id":"fixture-C"},
            {"history_item_id":"fixture-D", "text":"   ", "voice_name":" "}
          ], "has_more":true, "last_history_item_id":"fixture-D", "scanned_until":null
        }"#
            .as_bytes(),
        )
        .unwrap();
        assert_eq!(page.skipped, 0);
        assert_eq!(page.next.as_deref(), Some("fixture-D"));
        assert_eq!(page.items.len(), 4);
        assert_eq!(
            page.items[0].text.as_deref(),
            Some("Library opens at eight.")
        );
        assert_eq!(page.items[0].voice_name.as_deref(), Some("Demo Narrator"));
        for (item, expected) in page.items[1..]
            .iter()
            .zip(["fixture-B", "fixture-C", "fixture-D"])
        {
            assert_eq!(item.id, expected);
            assert_eq!(
                (item.text.as_deref(), item.voice_name.as_deref()),
                (None, None)
            );
        }
    }

    #[test]
    fn history_skips_bad_ids_retains_valid_neighbors_and_deduplicates() {
        let page = HistoryPage::decode(
            r#"{"history":[
          {"history_item_id": "valid-before", "text": 99}, null, 3,
          {"history_item_id": "../not-a-route", "text":"ignore"},
          {"history_item_id": ""}, {"history_item_id": null}, {},
          {"history_item_id": 2}, {"history_item_id": "valid-before", "text": "repeat"},
          {"history_item_id": "valid-after", "text":"line one\nline two", "voice_name":[]}
        ]}"#
            .as_bytes(),
        )
        .unwrap();
        assert_eq!(page.skipped, 7);
        assert_eq!(
            page.items
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>(),
            ["valid-before", "valid-after"]
        );
        assert_eq!(page.items[0].text, None);
        assert_eq!(page.items[1].text.as_deref(), Some("line one line two"));
        assert_eq!(page.items[1].voice_name, None);
    }

    #[test]
    fn invalid_history_envelope_is_not_an_empty_history_or_raw_provider_message() {
        for invalid in [
            "null",
            "[]",
            "{}",
            r#"{"history":null}"#,
            r#"{"history":"private fixture response"}"#,
            "{broken",
        ] {
            let error = HistoryPage::decode(invalid.as_bytes()).unwrap_err();
            assert_eq!(
                error.downcast_ref::<ServiceError>(),
                Some(&ServiceError::InvalidHistory)
            );
            assert!(!format!("{error:#}").contains("private fixture response"));
        }
        assert_eq!(
            HistoryPage::decode(br#"{"history":[], "last_history_item_id":null}"#.as_slice())
                .unwrap(),
            HistoryPage {
                items: vec![],
                skipped: 0,
                next: None,
            }
        );
    }

    fn model(id: &str, rate: Option<f64>) -> ModelSpec {
        from_value(json!({
            "model_id": id, "can_do_text_to_speech": true,
            "maximum_text_length_per_request": 5_001,
            "languages": [{"language_id":"id"},{"language_id":"en"}],
            "token_cost_factor": rate,
        }))
        .unwrap()
    }
    fn voice() -> Voice {
        from_value(json!({"voice_id":"fixture-voice", "name":"Synthetic Voice"})).unwrap()
    }
    const TUNE: Tuning = Tuning {
        stability: 0.32,
        similarity_boost: 0.75,
        speed: 1.1,
    };

    #[test]
    fn v3_request_identity_format_language_and_defaults_survive() {
        let spec = model(V3, None);
        let r = generation_request(&spec, &voice(), "Selamat pagi!", "id", TUNE).unwrap();
        assert_eq!(
            r.path,
            "/v1/text-to-speech/fixture-voice?output_format=mp3_44100_128"
        );
        assert_eq!(
            r.body,
            json!({"text":"Selamat pagi!","model_id":"eleven_v3","language_code":"id"})
        );
        assert!(generation_request(&spec, &voice(), "a", "fr", TUNE).is_err());
        assert!(generation_request(&spec, &voice(), &"é".repeat(5_001), "en", TUNE).is_err());
        assert!(generation_request(&spec, &voice(), &"é".repeat(5_000), "en", TUNE).is_ok());
        assert!(generation_request(&spec, &voice(), "  ", "en", TUNE).is_err());
    }

    #[test]
    fn versioned_preferences_round_trip_without_reinterpreting_the_saved_id() {
        for model_id in [V3, FLASH, MULTILINGUAL, TURBO, "unknown_saved_model"] {
            let settings = siputar_desktop::Settings {
                last_selected_model_id: model_id.into(),
                last_selected_voice_id: "fixture-voice".into(),
                ..Default::default()
            };
            let restored: siputar_desktop::Settings =
                serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
            assert_eq!(restored.last_selected_model_id, model_id);
            assert_eq!(restored.last_selected_voice_id, "fixture-voice");
        }
    }

    #[test]
    fn v2_keeps_tuning_and_uses_catalog_limits_and_languages() {
        let spec = model(FLASH, None);
        let r = generation_request(&spec, &voice(), "Hello", "en", TUNE).unwrap();
        assert_eq!(r.body["model_id"], FLASH);
        assert_eq!(
            r.body["voice_settings"],
            json!({"stability":0.32,"similarity_boost":0.75,"speed":1.1})
        );
        assert_eq!(spec.limit(), 5_001);
        let catalog: Catalog = from_value(json!({
            "models":[{"model_id":V3,"can_do_text_to_speech":true}],
            "voices":[{"voice_id":"fixture-voice","name":"Synthetic Voice"}],
            "usage":null
        }))
        .unwrap();
        assert_eq!(catalog.models[0].model_id, V3);
        assert_eq!(catalog.voices[0].voice_id, "fixture-voice");
        assert!(catalog.usage.is_none());
        assert_eq!(MODELS[0].1, "Eleven v3");
        assert!(!model("eleven_future", None).offered());
        assert!(
            !from_value::<ModelSpec>(json!({
                "model_id": V3, "can_do_text_to_speech":true, "requires_alpha_access":true
            }))
            .unwrap()
            .offered()
        );
    }

    #[test]
    fn estimates_catalog_rates_fallback_and_unknown_voice_cost() {
        let spec: ModelSpec = from_value(json!({
            "model_id": V3, "can_do_text_to_speech":true,
            "token_cost_factor": 1.2,
            "model_rates":{"character_cost_multiplier": 1.5, "cost_discount_multiplier":0.8}
        }))
        .unwrap();
        assert_eq!(spec.estimate(100, &voice()), Some(120));
        assert_eq!(model(V3, None).estimate(100, &voice()), Some(100));
        assert_eq!(model(FLASH, None).estimate(101, &voice()), Some(51));
        assert_eq!(model(V3, Some(0.)).estimate(100, &voice()), None);
        let premium: Voice = from_value(json!({
            "voice_id":"special","name":"Special", "sharing":{"fiat_rate":0.2}
        }))
        .unwrap();
        assert_eq!(spec.estimate(100, &premium), None);
        assert_eq!(
            Usage {
                character_count: 1001,
                character_limit: 1000
            }
            .remaining(),
            0
        );
    }

    #[test]
    fn voice_pagination_uses_has_more_rejects_loops_and_deduplicates() {
        let mut idx = 0;
        let list = paged_voices(|token| {
            idx += 1;
            match token {
                None => Ok(from_value(json!({"voices":[{"voice_id":"ok","name":"A"}],"has_more":true,"next_page_token":"NEXT"}))?),
                Some("NEXT") => Ok(from_value(json!({"voices":[{"voice_id":"ok","name":"A"},{"voice_id":"next","name":"B"},{"voice_id":"../","name":"bad"}],"has_more":false}))?),
                _ => panic!("unexpected token"),
            }
        }).unwrap();
        assert_eq!(idx, 2);
        assert_eq!(list[1].voice_id, "next");
        assert!(
            paged_voices(|_| Ok(from_value(
                json!({"voices":[],"has_more":true,"next_page_token":"LOOP"})
            )?))
            .is_err()
        );
    }

    #[test]
    fn output_preflight_rejects_relative_and_file_paths() {
        let temp = tempfile::tempdir().unwrap();
        let blocked = temp.path().join("existing-file");
        std::fs::write(&blocked, b"existing bytes").unwrap();
        assert!(prepare_audio(&blocked).is_err());
        assert!(prepare_audio(Path::new("relative")).is_err());
        let base = temp.path().join("audio");
        let _: ServiceError = ServiceError::AudioSave;
        let mut requests = 0;
        assert!(
            with_audio_output(&blocked, |_| {
                requests += 1;
                Ok(())
            })
            .is_err()
        );
        assert_eq!(requests, 0);
        assert!(
            with_audio_output(&base, |reserved| {
                assert_eq!(reserved.path().parent(), Some(base.as_path()));
                requests += 1;
                Err::<(), _>(ServiceError::Uncertain.into())
            })
            .is_err()
        );
        assert_eq!(requests, 1);
    }

    #[test]
    fn structured_errors_normalize_without_echoing_content() {
        for (status, payload, expected) in [
            (
                401,
                r#"{"detail":{"status":"quota_exceeded","message":"private text"}}"#,
                ServiceError::Credits,
            ),
            (402, "", ServiceError::Credits),
            (401, "", ServiceError::Authentication),
            (
                403,
                r#"{"detail":{"code":"model_access_denied"}}"#,
                ServiceError::ModelAccess,
            ),
            (403, "", ServiceError::Permission),
            (
                429,
                r#"{"detail":{"status":"too_many_concurrent_requests"}}"#,
                ServiceError::Concurrency,
            ),
            (
                429,
                r#"{"detail":{"code":"system_busy"}}"#,
                ServiceError::Busy,
            ),
            (429, "", ServiceError::Rate),
            (503, "", ServiceError::Busy),
        ] {
            let error = ServiceError::classify(status, payload.as_bytes());
            assert_eq!(error, expected);
            assert!(!error.to_string().contains("private text"));
        }
    }
}
