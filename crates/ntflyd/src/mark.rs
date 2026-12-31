//! Ntfly's icon in the colour of a rule, for the popups of messages that the rule highlights.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

/// The icon, 128 pixels wide, with a palette that only says how much of what a colour is. The first half
/// goes from nothing to the back of the icon, and the second half from there to the bubble on it.
const PICTURE: &[u8] = include_bytes!("../../../data/highlight.png");
/// Where the palette starts: behind the signature, the header (25 bytes) and the palette's own length.
const PALETTE: usize = 8 + 25 + 4;

/// A picture in a colour like `#e5a50a`, kept in `folder`.
pub fn picture(folder: &Path, color: &str) -> Result<PathBuf> {
    let rgb = color.strip_prefix('#').filter(|c| c.len() == 6).and_then(|c| u32::from_str_radix(c, 16).ok());
    let rgb = rgb.with_context(|| format!("a rule has the unknown colour {color:?}"))?;
    let (file, picture) = (folder.join(format!("{rgb:06x}.png")), paint(rgb));
    if fs::read(&file).ok().as_ref() != Some(&picture) {
        fs::create_dir_all(folder)?;
        fs::write(&file, picture).with_context(|| format!("cannot write {}", file.display()))?;
    }
    Ok(file)
}

fn paint(rgb: u32) -> Vec<u8> {
    let [_, r, g, b] = rgb.to_be_bytes().map(u32::from);
    // White cannot be seen on a light colour.
    let is_light = r * 299 + g * 587 + b * 114 > 170 * 1000;
    let ink = if is_light { [0x23, 0x26, 0x29] } else { [0xff; 3] };
    let mut picture = PICTURE.to_vec();
    let end = PALETTE + 4 + 256 * 3;
    for (i, color) in picture[PALETTE + 4..end].as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let much = (i as u32).saturating_sub(128);
        for ((byte, back), ink) in color.iter_mut().zip([r, g, b]).zip(ink) {
            *byte = ((back * (127 - much) + ink * much) / 127) as u8;
        }
    }
    let sum = checksum(&picture[PALETTE..end]);
    picture[end..end + 4].copy_from_slice(&sum.to_be_bytes());
    picture
}

/// CRC-32, which PNG files have behind each part.
fn checksum(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |sum, &byte| {
        (0..8).fold(sum ^ u32::from(byte), |sum, _| if sum & 1 == 1 { sum >> 1 ^ 0xedb8_8320 } else { sum >> 1 })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paints_the_icon() {
        assert_eq!(checksum(b"IEND"), 0xae42_6082);
        assert_eq!(&PICTURE[PALETTE..PALETTE + 4], b"PLTE");
        let color = |picture: &[u8], i: usize| picture[PALETTE + 4 + i * 3..][..3].to_vec();
        let red = paint(0xc01c28);
        assert_eq!((color(&red, 127), color(&red, 255)), (vec![0xc0, 0x1c, 0x28], vec![0xff; 3]));
        assert_eq!(color(&paint(0xffff00), 255), [0x23, 0x26, 0x29]);
    }

    #[test]
    fn refuses_what_is_no_colour() {
        for color in ["", "red", "#12345", "#../../x", "#1234567"] {
            assert!(picture(Path::new("/nowhere"), color).is_err(), "{color}");
        }
    }
}
