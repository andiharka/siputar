//! Only confirmed media boundaries are treated as successful seeks.
use anyhow::Result;
use rodio::source::SeekError;
use siputar_desktop::{Track, chime};
use std::{
    borrow::Cow,
    fs::File,
    io::{Cursor, ErrorKind, Read},
    time::Duration,
};
use symphonia::core::{
    codecs::CODEC_TYPE_MP3,
    errors::Error as DemuxError,
    formats::FormatOptions,
    io::{MediaSourceStream, MediaSourceStreamOptions},
    meta::MetadataOptions,
    probe::Hint,
};

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum SeekOutcome {
    Within,
    End(Duration),
}

pub(crate) fn target(position: Duration, delta: i32) -> Duration {
    let amount = Duration::from_secs(u64::from(delta.unsigned_abs()));
    if delta < 0 {
        position.saturating_sub(amount)
    } else {
        position.saturating_add(amount)
    }
}

pub(crate) fn known_end(
    duration: Option<Duration>,
    target: Duration,
    delta: i32,
) -> Option<Duration> {
    duration.filter(|end| delta > 0 && target >= *end)
}

pub(crate) fn seek(
    track: &Track,
    duration: Option<Duration>,
    position: Duration,
    delta: i32,
    perform: impl FnOnce(Duration) -> std::result::Result<(), SeekError>,
) -> Result<SeekOutcome> {
    let target = target(position, delta);
    if let Some(end) = known_end(duration, target, delta) {
        return Ok(SeekOutcome::End(end));
    }
    match perform(target) {
        Ok(()) => Ok(SeekOutcome::Within),
        Err(error) => {
            if delta > 0
                && let SeekError::SymphoniaDecoder(rodio::decoder::symphonia::SeekError::Demuxer(
                    source,
                )) = &error
            {
                // MPEG decoders use the same UnexpectedEof for a clean EOF and a
                // truncated frame. Accept it only after proving that full MP3
                // packets cover the source and the requested position is past them.
                if matches!(source, DemuxError::IoError(io) if io.kind() == ErrorKind::UnexpectedEof)
                    && let Some(end) = verified_mp3_end(track, target)
                {
                    return Ok(SeekOutcome::End(end));
                }
            }
            Err(anyhow::anyhow!("Seek: {error}"))
        }
    }
}

// Used only after an ambiguous decoder EOF, never on the audio callback or in
// the ordinary seek path. Bound local I/O, memory and work. Unproved inputs
// retain the original error (including malformed, truncated and other formats).
const PROBE_BYTES: usize = 8 * 1024 * 1024;
const PROBE_PREFIX: usize = 256 * 1024;
fn verified_mp3_end(track: &Track, target: Duration) -> Option<Duration> {
    let bytes = if let Some(bytes) = chime(&track.path) {
        Cow::Borrowed(bytes)
    } else {
        let file = File::open(&track.path).ok()?;
        let len = file.metadata().ok()?.len();
        if len > PROBE_BYTES as u64 {
            return None;
        }
        let mut bytes = Vec::new();
        file.take(PROBE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() as u64 != len {
            return None;
        }
        Cow::Owned(bytes)
    };
    mp3_end(&bytes, target)
}
fn mp3_end(bytes: &[u8], target: Duration) -> Option<Duration> {
    let media = MediaSourceStream::new(
        Box::new(Cursor::new(bytes.to_vec())),
        MediaSourceStreamOptions::default(),
    );
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let mut format = symphonia::default::get_probe()
        .format(
            &hint,
            media,
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &MetadataOptions::default(),
        )
        .ok()?
        .format;
    let track = format.default_track()?;
    if track.codec_params.codec != CODEC_TYPE_MP3 {
        return None;
    }
    let time_base = track.codec_params.time_base?;
    let first = format.next_packet().ok()?;
    if first.buf().is_empty() {
        return None;
    }
    let mut cursor = bytes[..bytes.len().min(PROBE_PREFIX)]
        .windows(first.buf().len())
        .position(|frame| frame == first.buf())?;
    let mut packet = first;
    loop {
        let end_offset = cursor.checked_add(packet.buf().len())?;
        if bytes.get(cursor..end_offset)? != packet.buf() {
            return None;
        }
        cursor = end_offset;
        let time = time_base.calc_time(packet.ts().checked_add(packet.dur())?);
        let end = Duration::try_from_secs_f64(time.seconds as f64 + time.frac).ok()?;
        if end > target {
            return None;
        }
        let tail = bytes.get(cursor..)?;
        if tail.is_empty() || (tail.len() == 128 && tail.starts_with(b"TAG")) {
            return Some(end);
        }
        // A partial packet or unknown trailing data does not prove clean EOF.
        packet = format.next_packet().ok()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::{Decoder, Source};
    fn marker(kind: ErrorKind) -> SeekError {
        SeekError::SymphoniaDecoder(rodio::decoder::symphonia::SeekError::Demuxer(
            DemuxError::IoError(std::io::Error::new(kind, "end of stream")),
        ))
    }

    // A synthetic MPEG frame: MPEG-1 layer III, 128 kb/s, 44.1 kHz, stereo.
    // A leading Xing frame intentionally has no frame count (or an overestimate).
    pub(crate) fn mp3_fixture(frame_count: Option<u32>) -> Vec<u8> {
        let mut frame = [0; 417];
        frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]);
        let mut meta = frame;
        meta[36..40].copy_from_slice(b"Xing");
        if let Some(n) = frame_count {
            meta[43] = 1;
            meta[44..48].copy_from_slice(&n.to_be_bytes());
        }
        let mut bytes = meta.to_vec();
        for _ in 0..32 {
            bytes.extend(frame);
        }
        bytes
    }

    #[test]
    fn known_end_completes_without_decoder_call() {
        let track = Track::new("irrelevant.wav");
        let end = Duration::from_millis(650);
        assert_eq!(
            seek(&track, Some(end), Duration::from_millis(200), 5, |_| {
                panic!("must not call the decoder beyond the track")
            })
            .unwrap(),
            SeekOutcome::End(end)
        );
        assert_eq!(target(Duration::from_millis(250), i32::MIN), Duration::ZERO);
        assert_eq!(target(Duration::MAX, i32::MAX), Duration::MAX);
    }

    #[test]
    fn real_unknown_or_overestimated_mp3_eof_completes() {
        for metadata in [None, Some(400)] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("fixture.mp3");
            let bytes = mp3_fixture(metadata);
            std::fs::write(&path, &bytes).unwrap();
            let track = Track::new(path.to_str().unwrap());
            let mut decoder = Decoder::try_from(File::open(&path).unwrap()).unwrap();
            let duration = decoder.total_duration();
            assert_eq!(duration.is_some(), metadata.is_some());
            assert!(duration.is_none_or(|t| t > Duration::from_secs(5)));
            let old_target = Duration::from_secs(5)
                .min(duration.unwrap_or(Duration::MAX) - Duration::from_millis(1));
            assert!(matches!(decoder.try_seek(old_target),
                Err(SeekError::SymphoniaDecoder(rodio::decoder::symphonia::SeekError::Demuxer(
                    DemuxError::IoError(error),
                ))) if error.kind() == ErrorKind::UnexpectedEof));

            let mut decoder = Decoder::try_from(File::open(&path).unwrap()).unwrap();
            assert!(matches!(
                seek(&track, duration, Duration::ZERO, 5, |t| decoder.try_seek(t)).unwrap(),
                SeekOutcome::End(end) if end > Duration::from_millis(750)
                    && end < Duration::from_secs(1)
            ));
        }
    }

    #[test]
    fn truncated_in_range_backward_and_other_io_errors_stay_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.mp3");
        let mut fixture = mp3_fixture(None);
        fixture.truncate(fixture.len() - 7);
        std::fs::write(&path, &fixture).unwrap();
        let track = Track::new(path.to_str().unwrap());
        assert!(
            seek(&track, None, Duration::ZERO, 5, |_| {
                Err(marker(ErrorKind::UnexpectedEof))
            })
            .is_err()
        );
        std::fs::write(&path, mp3_fixture(None)).unwrap();
        assert!(
            seek(&track, None, Duration::from_secs(5), -5, |_| {
                Err(marker(ErrorKind::UnexpectedEof))
            })
            .is_err()
        );
        assert!(
            seek(&track, None, Duration::ZERO, 5, |_| {
                Err(marker(ErrorKind::PermissionDenied))
            })
            .is_err()
        );
        assert_eq!(verified_mp3_end(&track, Duration::from_millis(250)), None);
    }
}
