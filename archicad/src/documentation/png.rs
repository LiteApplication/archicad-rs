//! A small PNG writer for captured windows: 8 bit RGB, compressing runs, which drawings are
//! mostly made of.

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
        assert!(is_blank(&[1, 2, 3, 1, 2, 3]));
        assert!(!is_blank(&[1, 2, 3, 3, 2, 1]));
    }
}
