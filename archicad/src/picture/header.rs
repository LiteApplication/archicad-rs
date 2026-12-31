//! Just enough of each image format to know its size and that the file is whole, since a
//! damaged image must not reach Archicad.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Png,
    Jpeg,
    Gif,
    Bmp,
    Tiff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(archicad_native), allow(dead_code))]
pub(super) struct Image {
    pub format: Format,
    pub width: u32,
    pub height: u32,
}

pub(super) fn read(data: &[u8]) -> Option<Image> {
    let (format, (width, height)) = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        (Format::Png, png(data)?)
    } else if data.starts_with(&[0xff, 0xd8, 0xff]) {
        (Format::Jpeg, jpeg(data)?)
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        (Format::Gif, gif(data)?)
    } else if data.starts_with(b"BM") {
        (Format::Bmp, bmp(data)?)
    } else if data.starts_with(b"II*\0") || data.starts_with(b"MM\0*") {
        (Format::Tiff, tiff(data)?)
    } else {
        return None;
    };
    (width > 0 && height > 0 && width <= 100_000 && height <= 100_000).then_some(Image {
        format,
        width,
        height,
    })
}

fn bytes<const N: usize>(data: &[u8], at: usize) -> Option<[u8; N]> {
    data.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, entry) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *entry = c;
    }
    !data.iter().fold(!0u32, |c, &b| {
        table[((c ^ u32::from(b)) & 0xff) as usize] ^ (c >> 8)
    })
}

fn png(data: &[u8]) -> Option<(u32, u32)> {
    let mut at = 8;
    let (mut size, mut pixels) = (None, false);
    loop {
        let length = u32::from_be_bytes(bytes(data, at)?) as usize;
        let end = at.checked_add(8)?.checked_add(length)?;
        let chunk = data.get(at + 4..end)?;
        if u32::from_be_bytes(bytes(data, end)?) != crc32(chunk) {
            return None;
        }
        match &chunk[..4] {
            b"IHDR" if at == 8 && length == 13 => {
                size = Some((
                    u32::from_be_bytes(bytes(chunk, 4)?),
                    u32::from_be_bytes(bytes(chunk, 8)?),
                ));
            }
            b"IDAT" => pixels = true,
            b"IEND" => return if pixels { size } else { None },
            _ => {}
        }
        size?; // the header comes first
        at = end + 4;
    }
}

fn jpeg(data: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    let mut size = None;
    loop {
        if *data.get(at)? != 0xff {
            return None;
        }
        let marker = *data.get(at + 1)?;
        if marker == 0xff {
            at += 1; // fill byte
            continue;
        }
        let length = usize::from(u16::from_be_bytes(bytes(data, at + 2)?));
        if length < 2 || at + 2 + length > data.len() {
            return None;
        }
        // Start of frame, but not the tables that share its range.
        if (0xc0..=0xcf).contains(&marker) && ![0xc4, 0xc8, 0xcc].contains(&marker) {
            let height = u16::from_be_bytes(bytes(data, at + 5)?);
            let width = u16::from_be_bytes(bytes(data, at + 7)?);
            size = Some((u32::from(width), u32::from(height)));
        }
        at += 2 + length;
        if marker == 0xda {
            // The compressed data runs up to the end marker.
            let ended = data.get(at..)?.windows(2).any(|w| w == [0xff, 0xd9]);
            return if ended { size } else { None };
        }
    }
}

fn gif(data: &[u8]) -> Option<(u32, u32)> {
    let width = u16::from_le_bytes(bytes(data, 6)?);
    let height = u16::from_le_bytes(bytes(data, 8)?);
    let end = data.iter().rev().find(|&&b| b != 0)?;
    (*end == 0x3b).then_some((width.into(), height.into()))
}

fn bmp(data: &[u8]) -> Option<(u32, u32)> {
    let offset = u32::from_le_bytes(bytes(data, 10)?) as usize;
    let header = u32::from_le_bytes(bytes(data, 14)?);
    let (width, height, bits, compression) = if header == 12 {
        (
            u32::from(u16::from_le_bytes(bytes(data, 18)?)),
            u32::from(u16::from_le_bytes(bytes(data, 20)?)),
            u16::from_le_bytes(bytes(data, 24)?),
            0,
        )
    } else if header >= 40 {
        (
            u32::try_from(i32::from_le_bytes(bytes(data, 18)?)).ok()?,
            // Negative for rows stored top down.
            i32::from_le_bytes(bytes(data, 22)?).unsigned_abs(),
            u16::from_le_bytes(bytes(data, 28)?),
            u32::from_le_bytes(bytes(data, 30)?),
        )
    } else {
        return None;
    };
    if ![1, 4, 8, 16, 24, 32].contains(&bits) || offset > data.len() {
        return None;
    }
    // Uncompressed rows are padded to four bytes, so their size is known.
    if compression == 0 {
        let row = (u64::from(width) * u64::from(bits)).div_ceil(32) * 4;
        if row.checked_mul(u64::from(height))? > (data.len() - offset) as u64 {
            return None;
        }
    }
    Some((width, height))
}

fn tiff(data: &[u8]) -> Option<(u32, u32)> {
    let little = data[0] == b'I';
    let short = |at: usize| {
        let b = bytes(data, at)?;
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let long = |at: usize| {
        let b = bytes(data, at)?;
        Some(if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let directory = long(4)? as usize;
    let (mut width, mut height) = (None, None);
    for i in 0..usize::from(short(directory)?) {
        let entry = directory.checked_add(2 + 12 * i)?;
        let value = match short(entry + 2)? {
            3 => u32::from(short(entry + 8)?),
            4 => long(entry + 8)?,
            _ => continue,
        };
        match short(entry)? {
            256 => width = Some(value),
            257 => height = Some(value),
            _ => {}
        }
    }
    Some((width?, height?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_of_the_end_chunk() {
        assert_eq!(crc32(b"IEND"), 0xae42_6082);
    }

    #[test]
    fn bitmaps_must_be_whole() {
        // 2 by 1 pixels of 24 bits.
        let mut file = vec![0; 62];
        file[..2].copy_from_slice(b"BM");
        file[10] = 54;
        file[14] = 40;
        file[18] = 2;
        file[22] = 1;
        file[28] = 24;
        let image = read(&file).unwrap();
        assert_eq!(
            (image.format, image.width, image.height),
            (Format::Bmp, 2, 1)
        );
        file.truncate(60);
        assert!(read(&file).is_none());
        assert!(read(b"not an image").is_none());
    }
}
