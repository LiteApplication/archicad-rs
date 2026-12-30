use std::fmt;

/// An Archicad GUID, with the same memory layout as `API_Guid`.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Guid {
    pub bytes: [u8; 16],
}

// SAFETY: `Guid` is repr(C) and matches `struct ArcGuid` in cpp/common.h byte for byte.
#[cfg(archicad_native)]
unsafe impl cxx::ExternType for Guid {
    type Id = cxx::type_id!("ArcGuid");
    type Kind = cxx::kind::Trivial;
}

impl Guid {
    pub const NULL: Guid = Guid { bytes: [0; 16] };
}

impl fmt::Display for Guid {
    /// The first three groups are stored little-endian, like a Windows GUID.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const ORDER: [usize; 16] = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];
        for (position, &index) in ORDER.iter().enumerate() {
            if matches!(position, 4 | 6 | 8 | 10) {
                f.write_str("-")?;
            }
            write!(f, "{:02X}", self.bytes[index])?;
        }
        Ok(())
    }
}

impl fmt::Debug for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_archicad() {
        let guid = Guid {
            bytes: std::array::from_fn(|i| i as u8),
        };
        assert_eq!(guid.to_string(), "03020100-0504-0706-0809-0A0B0C0D0E0F");
    }
}
