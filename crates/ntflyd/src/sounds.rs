//! The sounds that popups can make. Ours are worked out from a few tones when they are first needed.

use std::{
    f32::consts::TAU,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};

const RATE: u32 = 44_100;

struct Tone {
    /// In seconds.
    start: f32,
    /// In hertz, at the start and at the end.
    pitch: (f32, f32),
    /// Seconds until it is almost silent.
    length: f32,
    volume: f32,
}

const fn tone(start: f32, from: f32, to: f32, length: f32, volume: f32) -> Tone {
    Tone { start, pitch: (from, to), length, volume }
}

/// The window has the same names, with a capital letter.
const OURS: &[(&str, &[Tone])] = &[
    ("ding", &[tone(0.0, 1318.5, 1318.5, 0.9, 0.5), tone(0.0, 2637.0, 2637.0, 0.45, 0.16)]),
    (
        "chime",
        &[
            tone(0.0, 784.0, 784.0, 0.7, 0.35),
            tone(0.12, 988.0, 988.0, 0.7, 0.35),
            tone(0.24, 1318.5, 1318.5, 0.9, 0.35),
        ],
    ),
    ("pop", &[tone(0.0, 420.0, 980.0, 0.11, 0.7)]),
    ("drop", &[tone(0.0, 1250.0, 520.0, 0.2, 0.5), tone(0.13, 1500.0, 700.0, 0.22, 0.3)]),
    ("beep", &[tone(0.0, 1046.5, 1046.5, 0.16, 0.5), tone(0.2, 1046.5, 1046.5, 0.16, 0.5)]),
    ("knock", &[tone(0.0, 210.0, 130.0, 0.12, 0.9), tone(0.17, 210.0, 130.0, 0.12, 0.9)]),
];

/// The file of a sound, or None for the desktop's own one. `dir` is where ours are kept.
pub fn file(sound: &str, dir: &Path) -> Result<Option<PathBuf>> {
    if sound == "desktop" {
        return Ok(None);
    }
    if Path::new(sound).is_absolute() {
        return Ok(Some(sound.into()));
    }
    let Some((name, tones)) = OURS.iter().find(|(name, _)| *name == sound) else {
        bail!("there is no sound {sound:?}")
    };
    let path = dir.join(format!("{name}.wav"));
    if !path.exists() {
        fs::create_dir_all(dir)?;
        fs::write(&path, wave(tones)).with_context(|| format!("cannot write {}", path.display()))?;
    }
    Ok(Some(path))
}

#[cfg(windows)]
pub async fn play(file: Option<&Path>) -> Result<()> {
    let file = file.map(|file| file.to_str().context("the sound file has an unusual name")).transpose()?;
    if !crate::desktop::help(&["play"].into_iter().chain(file).collect::<Vec<_>>()).await? {
        bail!("Windows cannot play it");
    }
    Ok(())
}

/// Plays a sound where the desktop's notification service cannot.
#[cfg(unix)]
pub async fn play(file: Option<&Path>) -> Result<()> {
    let ways: Vec<Vec<&str>> = match file {
        None => vec![vec!["canberra-gtk-play", "-i", "message-new-instant"]],
        Some(file) => {
            let file = file.to_str().context("the sound file has an unusual name")?;
            [&["pw-play"][..], &["paplay"], &["canberra-gtk-play", "-f"], &["aplay", "-q"]]
                .map(|way| [way, &[file]].concat())
                .into()
        }
    };
    for way in ways {
        let mut command = tokio::process::Command::new(way[0]);
        use std::process::Stdio;
        command.args(&way[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        if command.status().await.is_ok_and(|status| status.success()) {
            return Ok(());
        }
    }
    bail!("no program here can play it")
}

/// The tones together, as a WAV file.
fn wave(tones: &[Tone]) -> Vec<u8> {
    let seconds = tones.iter().map(|t| t.start + t.length).fold(0.0, f32::max);
    let count = (seconds * RATE as f32) as u32;
    let mut file = Vec::with_capacity(44 + 2 * count as usize);
    file.extend(b"RIFF");
    file.extend((36 + 2 * count).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    // Whole numbers, one channel.
    file.extend([1u8, 0, 1, 0]);
    file.extend(RATE.to_le_bytes());
    file.extend((2 * RATE).to_le_bytes());
    file.extend([2u8, 0, 16, 0]);
    file.extend(b"data");
    file.extend((2 * count).to_le_bytes());
    let mut phases = vec![0.0f32; tones.len()];
    for i in 0..count {
        let now = i as f32 / RATE as f32;
        let mut level = 0.0;
        for (tone, phase) in tones.iter().zip(&mut phases) {
            let at = now - tone.start;
            if at < 0.0 || at > tone.length {
                continue;
            }
            let share = at / tone.length;
            *phase += (tone.pitch.0 + (tone.pitch.1 - tone.pitch.0) * share) / RATE as f32;
            // Starts within 4 ms, so that it does not click, and fades out.
            level += (*phase * TAU).sin() * tone.volume * (at / 0.004).min(1.0) * (-5.0 * share).exp() * (1.0 - share);
        }
        file.extend(((level.clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes());
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_wave_files() {
        for (name, tones) in OURS {
            let file = wave(tones);
            let size = u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize;
            assert_eq!(size + 8, file.len(), "{name}");
            let loudest = file[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs()).max().unwrap();
            assert!((6_000..32_000).contains(&loudest), "{name}: {loudest}");
        }
        assert!(file("../../etc/passwd", Path::new("/nowhere")).is_err());
    }
}
