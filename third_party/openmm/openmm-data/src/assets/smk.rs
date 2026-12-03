//! SMK video decoder — thin wrapper around the `smk` crate.

use ::smk::{FrameStatus, Smk};
use std::convert::TryInto;

pub use ::smk::SmkError;

/// Basic SMK header info extracted without a full decoder.
#[derive(Debug, Clone, Copy)]
pub struct SmkInfo {
    pub magic: [u8; 4],
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub frame_rate: i32,
}

impl SmkInfo {
    pub fn fps(&self) -> f32 {
        match self.frame_rate {
            0 => 10.0,
            r if r > 0 => 1000.0 / r as f32,
            r => 100_000.0 / (-r) as f32,
        }
    }
}

pub fn parse_smk_info(smk: &[u8]) -> Option<SmkInfo> {
    if smk.len() < 24 {
        return None;
    }
    let magic: [u8; 4] = smk[0..4].try_into().ok()?;
    if &magic != b"SMK2" && &magic != b"SMK4" {
        return None;
    }
    let width = u32::from_le_bytes(smk[4..8].try_into().ok()?);
    let height = u32::from_le_bytes(smk[8..12].try_into().ok()?);
    let frames = u32::from_le_bytes(smk[12..16].try_into().ok()?);
    let frame_rate = i32::from_le_bytes(smk[16..20].try_into().ok()?);
    Some(SmkInfo {
        magic,
        width,
        height,
        frames,
        frame_rate,
    })
}

/// Audio properties for the active track in an SMK file.
#[derive(Debug, Clone, Copy)]
pub struct SmkAudioInfo {
    pub track: u8,
    pub rate: u32,
    pub channels: u8,
    pub bitdepth: u8,
}

/// Decodes an SMK video frame by frame, yielding RGBA pixel data.
pub struct SmkDecoder {
    inner: Smk,
    pub width: u32,
    pub height: u32,
    pub frame_count: u32,
    /// Frames per second derived from the `usf` (microseconds per frame) field.
    pub fps: f32,
    /// First active audio track, retained for API compatibility.
    pub audio: Option<SmkAudioInfo>,
    /// All active audio tracks. SMK files can contain separate music and voice tracks.
    audio_tracks: Vec<SmkAudioInfo>,
    started: bool,
    done: bool,
}

impl SmkDecoder {
    /// Create a decoder from raw SMK bytes.
    pub fn new(data: Vec<u8>) -> Result<Self, SmkError> {
        let mut inner = Smk::open_memory(&data)?;

        let info = inner.info();
        let frame_count = info.frame_count;
        let fps = if info.microseconds_per_frame > 0.0 {
            1_000_000.0 / info.microseconds_per_frame as f32
        } else {
            10.0
        };

        let video = inner.info_video();
        let (width, height) = (video.width, video.height);

        let ai = inner.info_audio();
        let audio_tracks: Vec<SmkAudioInfo> = (0..7u8)
            .filter(|&t| ai.track_mask & (1 << t) != 0)
            .map(|t| SmkAudioInfo {
                track: t,
                rate: ai.rate[t as usize],
                channels: ai.channels[t as usize],
                bitdepth: ai.bitdepth[t as usize],
            })
            .collect();
        let audio = audio_tracks.first().copied();

        inner.enable_video(true);
        for t in 0..7u8 {
            inner.enable_audio(t, ai.track_mask & (1 << t) != 0);
        }

        Ok(Self {
            inner,
            width,
            height,
            frame_count,
            fps,
            audio,
            audio_tracks,
            started: false,
            done: false,
        })
    }

    /// Decode and return the next frame as RGBA pixels (`width * height * 4` bytes).
    /// Returns `None` when all frames are exhausted.
    pub fn next_frame(&mut self) -> Option<Vec<u8>> {
        if self.done {
            return None;
        }

        let result = if !self.started {
            self.started = true;
            self.inner.first_frame()
        } else {
            self.inner.next_frame()
        };

        match result {
            Err(_) | Ok(FrameStatus::Done) => {
                self.done = true;
                None
            }
            Ok(FrameStatus::Last) => {
                self.done = true;
                Some(self.decode_current_frame())
            }
            Ok(FrameStatus::More) => Some(self.decode_current_frame()),
        }
    }

    /// Return the current frame's audio, mixing every compatible active SMK track.
    /// This preserves separate music and narration tracks in the original video.
    pub fn decode_current_audio(&self) -> Vec<u8> {
        let Some(base) = self.audio else { return Vec::new() };
        let tracks: Vec<&[u8]> = self
            .audio_tracks
            .iter()
            .filter(|info| info.rate == base.rate && info.channels == base.channels && info.bitdepth == base.bitdepth)
            .filter_map(|info| self.inner.audio_data(info.track))
            .filter(|data| !data.is_empty())
            .collect();

        if tracks.is_empty() {
            return Vec::new();
        }
        if tracks.len() == 1 {
            return tracks[0].to_vec();
        }
        mix_pcm_tracks(&tracks, base.bitdepth)
    }

    fn decode_current_frame(&self) -> Vec<u8> {
        let pixels = self.width as usize * self.height as usize;
        let palette = self.inner.palette();
        let video = self.inner.video_data();
        let mut rgba = vec![0u8; pixels * 4];
        for i in 0..pixels {
            let [r, g, b] = palette[video[i] as usize];
            rgba[i * 4] = r;
            rgba[i * 4 + 1] = g;
            rgba[i * 4 + 2] = b;
            rgba[i * 4 + 3] = 255;
        }
        rgba
    }

    /// Decode all audio from raw SMK bytes into a WAV buffer.
    ///
    /// Creates a temporary decoder, iterates every frame to collect PCM samples,
    /// and wraps the result in a minimal RIFF/WAV header.  Returns `None` if the
    /// SMK has no audio track or decoding fails.
    pub fn extract_audio_wav(smk_bytes: &[u8]) -> Option<Vec<u8>> {
        let mut dec = Self::new(smk_bytes.to_vec()).ok()?;
        let info = dec.audio?;
        let mut pcm: Vec<u8> = Vec::new();
        while dec.next_frame().is_some() {
            pcm.extend_from_slice(&dec.decode_current_audio());
        }
        if pcm.is_empty() {
            return None;
        }
        Some(build_wav(&pcm, info.channels, info.rate, info.bitdepth))
    }
}

/// Mix compatible PCM tracks with equal gain, avoiding clipping where possible.
/// SMK's 8-bit PCM is unsigned; wider PCM samples are signed little-endian.
fn mix_pcm_tracks(tracks: &[&[u8]], bitdepth: u8) -> Vec<u8> {
    let bytes_per_sample = (bitdepth / 8) as usize;
    if bytes_per_sample == 0 || !matches!(bytes_per_sample, 1 | 2 | 3 | 4) {
        return tracks[0].to_vec();
    }

    let sample_count = tracks.iter().map(|t| t.len() / bytes_per_sample).max().unwrap_or(0);
    let mut output = vec![if bitdepth == 8 { 128 } else { 0 }; sample_count * bytes_per_sample];

    for sample_index in 0..sample_count {
        let offset = sample_index * bytes_per_sample;
        let mut sum: i64 = 0;
        let mut contributors = 0i64;

        for track in tracks {
            if offset + bytes_per_sample > track.len() {
                continue;
            }
            let bytes = &track[offset..offset + bytes_per_sample];
            let value = if bitdepth == 8 {
                bytes[0] as i64 - 128
            } else {
                let mut raw = 0i64;
                for (i, byte) in bytes.iter().enumerate() {
                    raw |= (*byte as i64) << (i * 8);
                }
                let bits = bytes_per_sample * 8;
                if raw & (1i64 << (bits - 1)) != 0 {
                    raw - (1i64 << bits)
                } else {
                    raw
                }
            };
            sum += value;
            contributors += 1;
        }

        if contributors == 0 {
            continue;
        }
        let mixed = sum / contributors;
        if bitdepth == 8 {
            output[offset] = (mixed + 128).clamp(0, 255) as u8;
        } else {
            let bits = bytes_per_sample * 8;
            let min_value = -(1i64 << (bits - 1));
            let max_value = (1i64 << (bits - 1)) - 1;
            let raw = mixed.clamp(min_value, max_value) as u64;
            for i in 0..bytes_per_sample {
                output[offset + i] = (raw >> (i * 8)) as u8;
            }
        }
    }
    output
}

/// Build a minimal RIFF/WAV from raw PCM bytes.
fn build_wav(pcm: &[u8], channels: u8, sample_rate: u32, bitdepth: u8) -> Vec<u8> {
    let data_len = pcm.len() as u32;
    let block_align = (channels as u32) * (bitdepth as u32 / 8);
    let byte_rate = sample_rate * block_align;
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&(channels as u16).to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&(block_align as u16).to_le_bytes());
    wav.extend_from_slice(&(bitdepth as u16).to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(pcm);
    wav
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::provider::archive::Archive;
    use crate::assets::provider::archive::smk::SmkArchive;

    #[test]
    fn smk_decoder_checks_original_intro_videos_and_audio() {
        let data_path = crate::get_data_path();

        let videos = [
            ("Anims2.vid", "3dologo"),
            ("Anims2.vid", "jvc"),
        ];

        for (archive_name, entry_name) in videos {
            let vid_path = std::path::Path::new(&data_path)
                .parent().expect("data directory parent").join("Anims")
                .join(archive_name);

            assert!(vid_path.exists(), "Missing archive: {:?}", vid_path);

            let archive = SmkArchive::open(&vid_path)
                .unwrap_or_else(|e| panic!("Could not open {}: {}", archive_name, e));

            println!("Entries in {} matching intro names:", archive_name);
            for entry in archive.list_files() {
                if entry.name.to_lowercase().contains("logo")
                    || entry.name.to_lowercase().contains("jvc")
                {
                    println!("  [{}]", entry.name);
                }
            }

            let bytes = archive
                .list_files()
                .iter()
                .find(|e| e.name.eq_ignore_ascii_case(entry_name))
                .and_then(|e| archive.get_file(&e.name))
                .unwrap_or_else(|| panic!("{} not found in {}", entry_name, archive_name));

            let mut dec = SmkDecoder::new(bytes.clone())
                .unwrap_or_else(|e| panic!("Could not decode {}: {}", entry_name, e));

            println!("\nVIDEO: {}", entry_name);
            println!("Dimensions: {}x{}", dec.width, dec.height);
            println!("Frames: {}", dec.frame_count);
            println!("FPS: {}", dec.fps);
            println!("Audio tracks: {}", dec.audio_tracks.len());

            if let Some(audio) = dec.audio {
                println!(
                    "Audio: track {}, {} Hz, {} channels, {}-bit",
                    audio.track, audio.rate, audio.channels, audio.bitdepth
                );
            } else {
                println!("Audio: NO AUDIO TRACK DETECTED");
            }

            let frame = dec.next_frame()
                .expect("Video should contain at least one frame");
            assert_eq!(
                frame.len(),
                (dec.width * dec.height * 4) as usize
            );

            let wav = SmkDecoder::extract_audio_wav(&bytes);
            match wav {
                Some(wav) => {
                    println!("Extracted WAV: {} bytes", wav.len());
                    assert!(wav.len() > 44, "WAV contains no audio payload");
                }
                None => println!("WAV extraction: FAILED OR NO AUDIO"),
            }
        }
    }
}





