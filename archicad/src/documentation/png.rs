//! A small PNG writer for captured windows: 8 bit RGB, compressing runs, which drawings are
//! mostly made of. And a reader for the pictures Archicad saves.

/// Whether every pixel has the color of the first one.
pub(super) fn is_blank(rgb: &[u8]) -> bool {
    let mut pixels = rgb.chunks_exact(3);
    let first = pixels.next();
    pixels.all(|p| Some(p) == first)
}

/// Encodes rows of RGB pixels, top row first. `None` when the size does not fit the data.
pub(super) fn encode(width: u32, height: u32, rgb: &[u8]) -> Option<Vec<u8>> {
    let row = usize::try_from(width).ok()?.checked_mul(3)?;
    let size = row.checked_mul(usize::try_from(height).ok()?)?;
    if size == 0 || rgb.len() != size {
        return None;
    }
    // Filter "up": a row equal to the one above becomes zeros.
    let mut raw = Vec::new();
    let mut above: &[u8] = &[];
    for line in rgb.chunks_exact(row) {
        raw.push(2);
        raw.extend(
            line.iter()
                .enumerate()
                .map(|(i, &byte)| byte.wrapping_sub(above.get(i).copied().unwrap_or(0))),
        );
        above = line;
    }

    let mut data = vec![0x78, 0x01];
    data.extend(deflate(&raw));
    data.extend(adler32(&raw).to_be_bytes());

    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    // Bit depth, color type RGB, compression, filter and interlace methods.
    header.extend([8, 2, 0, 0, 0]);

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut png, b"IHDR", &header);
    chunk(&mut png, b"IDAT", &data);
    chunk(&mut png, b"IEND", &[]);
    Some(png)
}

fn chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    // A captured window is far below the 4 GB a chunk can hold.
    png.extend((data.len() as u32).to_be_bytes());
    let start = png.len();
    png.extend_from_slice(kind);
    png.extend_from_slice(data);
    let crc = crc32(&png[start..]);
    png.extend(crc.to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |c, _| {
            (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())
        })
    })
}

fn adler32(data: &[u8]) -> u32 {
    let (a, b) = data.iter().fold((1u32, 0u32), |(a, b), &byte| {
        let a = (a + u32::from(byte)) % 65521;
        (a, (b + a) % 65521)
    });
    (b << 16) | a
}

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    pending: u32,
    count: u32,
}

impl Bits {
    /// Adds the `count` low bits of `value`, lowest first.
    fn put(&mut self, value: u32, count: u32) {
        self.pending |= value << self.count;
        self.count += count;
        while self.count >= 8 {
            self.out.push(self.pending as u8);
            self.pending >>= 8;
            self.count -= 8;
        }
    }

    /// Adds a symbol with deflate's fixed Huffman code, which is written highest bit first.
    fn symbol(&mut self, symbol: u32) {
        let (code, length) = match symbol {
            0..=143 => (0x30 + symbol, 8),
            144..=255 => (0x190 + symbol - 144, 9),
            256..=279 => (symbol - 256, 7),
            _ => (0xC0 + symbol - 280, 8),
        };
        self.put(code.reverse_bits() >> (32 - length), length);
    }

    /// Repeats the previous byte `length` times, from 3 to 258.
    fn repeat(&mut self, length: u32) {
        match length {
            3..=10 => self.symbol(254 + length),
            258 => self.symbol(285),
            _ => {
                let rest = length - 3;
                let extra = rest.ilog2() - 2;
                self.symbol(261 + 4 * extra + ((rest >> extra) & 3));
                self.put(rest & ((1 << extra) - 1), extra);
            }
        }
        // Distance 1 is code 0, of five bits.
        self.put(0, 5);
    }
}

/// One final block with the fixed codes, matching only runs of one byte.
fn deflate(data: &[u8]) -> Vec<u8> {
    let mut bits = Bits::default();
    bits.put(1, 1); // final block
    bits.put(1, 2); // fixed codes
    let mut rest = data;
    while let Some((&byte, tail)) = rest.split_first() {
        bits.symbol(u32::from(byte));
        rest = tail;
        loop {
            let run = rest.iter().take(258).take_while(|&&b| b == byte).count();
            if run < 3 {
                break;
            }
            bits.repeat(run as u32);
            rest = &rest[run..];
        }
    }
    bits.symbol(256); // end of block
    bits.put(0, 7); // flush the last byte
    bits.out
}

/// Reads an 8 bit, not interlaced PNG (gray or color, with or without alpha) as rows of RGB
/// pixels, transparency laid over white. `None` for anything else.
pub(super) fn decode(data: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut rest = data.strip_prefix(b"\x89PNG\r\n\x1a\n".as_slice())?;
    let mut header: Option<(u32, u32, usize)> = None;
    let mut packed = Vec::new();
    loop {
        let length = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        let kind = rest.get(4..8)?;
        let body = rest.get(8..length.checked_add(8)?)?;
        match kind {
            b"IHDR" => {
                let width = u32::from_be_bytes(body.get(0..4)?.try_into().ok()?);
                let height = u32::from_be_bytes(body.get(4..8)?.try_into().ok()?);
                let &[8, color, 0, 0, 0] = body.get(8..13)? else {
                    return None;
                };
                let channels = match color {
                    0 => 1,
                    2 => 3,
                    4 => 2,
                    6 => 4,
                    _ => return None,
                };
                header = Some((width, height, channels));
            }
            b"IDAT" => packed.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        rest = rest.get(length.checked_add(12)?..)?;
    }
    let (width, height, channels) = header?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > 1 << 26 {
        return None;
    }
    let row = width as usize * channels;
    let size = (row + 1) * height as usize;
    // After the two bytes of the zlib header.
    let mut raw = inflate(packed.get(2..)?, size)?;
    if raw.len() != size {
        return None;
    }
    let mut above = vec![0u8; row];
    let mut rgb = Vec::with_capacity(pixels as usize * 3);
    for line in raw.chunks_exact_mut(row + 1) {
        let (filter, line) = line.split_first_mut()?;
        for i in 0..row {
            let left = if i >= channels { line[i - channels] } else { 0 };
            let up = above[i];
            let corner = if i >= channels {
                above[i - channels]
            } else {
                0
            };
            let guess = match *filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, corner),
                _ => return None,
            };
            line[i] = line[i].wrapping_add(guess);
        }
        above.copy_from_slice(line);
        for pixel in line.chunks_exact(channels) {
            let (color, alpha) = match *pixel {
                [g] => ([g, g, g], 255),
                [g, a] => ([g, g, g], a),
                [r, g, b] => ([r, g, b], 255),
                [r, g, b, a] => ([r, g, b], a),
                _ => return None,
            };
            let alpha = u32::from(alpha);
            rgb.extend(color.map(|c| ((u32::from(c) * alpha + 255 * (255 - alpha)) / 255) as u8));
        }
    }
    Some((width, height, rgb))
}

/// The neighbour closest to `left + up - corner`.
fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let guess = i16::from(left) + i16::from(up) - i16::from(corner);
    let distance = |v: u8| (guess - i16::from(v)).abs();
    if distance(left) <= distance(up) && distance(left) <= distance(corner) {
        left
    } else if distance(up) <= distance(corner) {
        up
    } else {
        corner
    }
}

/// Reads deflate's bits, lowest first.
struct Source<'a> {
    data: &'a [u8],
    at: usize,
}

impl Source<'_> {
    fn bits(&mut self, count: u32) -> Option<u32> {
        let mut value = 0;
        for i in 0..count {
            let byte = *self.data.get(self.at / 8)?;
            value |= u32::from((byte >> (self.at % 8)) & 1) << i;
            self.at += 1;
        }
        Some(value)
    }
}

/// A canonical Huffman code: how many codes of each length, and the symbols in code order.
struct Huffman {
    counts: [u32; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Self {
        let mut counts = [0; 16];
        let mut symbols = Vec::new();
        for length in 1..16u8 {
            for (symbol, &l) in lengths.iter().enumerate() {
                if l == length {
                    counts[usize::from(length)] += 1;
                    symbols.push(symbol as u16);
                }
            }
        }
        Self { counts, symbols }
    }

    fn read(&self, source: &mut Source) -> Option<u16> {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for &count in &self.counts[1..] {
            code |= source.bits(1)?;
            if code < first + count {
                return self.symbols.get((index + code - first) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

/// The codes of a block with its own tables.
fn tables(source: &mut Source) -> Option<(Huffman, Huffman)> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let literals = source.bits(5)? as usize + 257;
    let distances = source.bits(5)? as usize + 1;
    let used = source.bits(4)? as usize + 4;
    let mut lengths = [0u8; 19];
    for &i in &ORDER[..used] {
        lengths[i] = source.bits(3)? as u8;
    }
    let code = Huffman::new(&lengths);
    let mut all = Vec::new();
    while all.len() < literals + distances {
        let (value, times) = match code.read(source)? {
            symbol @ 0..=15 => (symbol as u8, 1),
            16 => (*all.last()?, 3 + source.bits(2)?),
            17 => (0, 3 + source.bits(3)?),
            _ => (0, 11 + source.bits(7)?),
        };
        all.extend(std::iter::repeat_n(value, times as usize));
    }
    if all.len() != literals + distances {
        return None;
    }
    Some((
        Huffman::new(&all[..literals]),
        Huffman::new(&all[literals..]),
    ))
}

/// Unpacks a deflate stream of at most `limit` bytes.
fn inflate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    const LENGTHS: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const DISTANCES: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    let mut source = Source { data, at: 0 };
    let mut out = Vec::new();
    loop {
        let last = source.bits(1)? == 1;
        let kind = source.bits(2)?;
        if kind == 0 {
            source.at = source.at.div_ceil(8) * 8;
            let length = source.bits(16)?;
            source.bits(16)?;
            for _ in 0..length {
                out.push(source.bits(8)? as u8);
            }
        } else {
            let (literals, distances) = match kind {
                1 => {
                    let mut lengths = [8u8; 288];
                    lengths[144..256].fill(9);
                    lengths[256..280].fill(7);
                    (Huffman::new(&lengths), Huffman::new(&[5; 30]))
                }
                2 => tables(&mut source)?,
                _ => return None,
            };
            loop {
                let symbol = usize::from(literals.read(&mut source)?);
                if symbol < 256 {
                    out.push(symbol as u8);
                } else if symbol == 256 {
                    break;
                } else {
                    let i = symbol - 257;
                    let extra = if i < 8 || i == 28 {
                        0
                    } else {
                        i as u32 / 4 - 1
                    };
                    let length = usize::from(*LENGTHS.get(i)?) + source.bits(extra)? as usize;
                    let i = usize::from(distances.read(&mut source)?);
                    let extra = if i < 4 { 0 } else { i as u32 / 2 - 1 };
                    let distance = usize::from(*DISTANCES.get(i)?) + source.bits(extra)? as usize;
                    let from = out.len().checked_sub(distance)?;
                    for k in from..from + length {
                        let byte = out[k];
                        out.push(byte);
                    }
                }
                if out.len() > limit {
                    return None;
                }
            }
        }
        if out.len() > limit {
            return None;
        }
        if last {
            return Some(out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn runs_are_matched() {
        // A zero, then four more copied from distance 1.
        assert_eq!(deflate(&[0; 5]), [0x63, 0x00, 0x01, 0x00]);
        assert!(deflate(&[7; 10_000]).len() < 100);
    }

    #[test]
    fn pictures() {
        let png = encode(2, 1, &[255, 0, 0, 0, 0, 255]).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.ends_with(&[b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]));
        assert!(encode(2, 2, &[0; 6]).is_none());
        let pixels: Vec<u8> = (0..300u32 * 3 * 3).map(|i| (i / 700) as u8).collect();
        let back = decode(&encode(300, 3, &pixels).unwrap());
        assert_eq!(back, Some((300, 3, pixels)));
        assert_eq!(decode(b"not a picture"), None);
        assert!(is_blank(&[1, 2, 3, 1, 2, 3]));
        assert!(!is_blank(&[1, 2, 3, 3, 2, 1]));
    }
}
