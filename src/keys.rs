//! Key codes. The pet brain speaks Windows virtual-key codes (they are
//! compact and describe physical keys well). Other platforms translate their
//! own codes here, so `pet.rs` stays platform independent.

/// macOS virtual key code (`kVK_*`, US ANSI positions) to Windows
/// virtual-key code. Returns `None` for keys the pet does not care about.
pub fn vk_from_mac(code: u16) -> Option<u32> {
    let vk = match code {
        // Letters.
        0x00 => b'A',
        0x0B => b'B',
        0x08 => b'C',
        0x02 => b'D',
        0x0E => b'E',
        0x03 => b'F',
        0x05 => b'G',
        0x04 => b'H',
        0x22 => b'I',
        0x26 => b'J',
        0x28 => b'K',
        0x25 => b'L',
        0x2E => b'M',
        0x2D => b'N',
        0x1F => b'O',
        0x23 => b'P',
        0x0C => b'Q',
        0x0F => b'R',
        0x01 => b'S',
        0x11 => b'T',
        0x20 => b'U',
        0x09 => b'V',
        0x0D => b'W',
        0x07 => b'X',
        0x10 => b'Y',
        0x06 => b'Z',
        // Digits.
        0x1D => b'0',
        0x12 => b'1',
        0x13 => b'2',
        0x14 => b'3',
        0x15 => b'4',
        0x17 => b'5',
        0x16 => b'6',
        0x1A => b'7',
        0x1C => b'8',
        0x19 => b'9',
        _ => {
            return Some(match code {
                // Punctuation (VK_OEM_*).
                0x29 => 0xBA, // ;
                0x18 => 0xBB, // =
                0x2B => 0xBC, // ,
                0x1B => 0xBD, // -
                0x2F => 0xBE, // .
                0x2C => 0xBF, // /
                0x32 => 0xC0, // `
                0x21 => 0xDB, // [
                0x2A => 0xDC, // \
                0x1E => 0xDD, // ]
                0x27 => 0xDE, // '
                0x0A => 0xE2, // § / < on ISO keyboards
                // Editing and navigation.
                0x24 | 0x4C => 0x0D, // Return, keypad Enter
                0x33 => 0x08,        // Delete (backspace)
                0x75 => 0x2E,        // Forward delete
                0x30 => 0x09,        // Tab
                0x31 => 0x20,        // Space
                0x35 => 0x1B,        // Escape
                0x7B => 0x25,        // Left
                0x7C => 0x27,        // Right
                0x7D => 0x28,        // Down
                0x7E => 0x26,        // Up
                0x73 => 0x24,        // Home
                0x77 => 0x23,        // End
                0x74 => 0x21,        // Page up
                0x79 => 0x22,        // Page down
                // Modifiers.
                0x38 | 0x3C => 0x10, // Shift
                0x3B | 0x3E => 0x11, // Control
                0x3A | 0x3D => 0x12, // Option
                0x37 | 0x36 => 0x5B, // Command
                0x39 => 0x14,        // Caps Lock
                // Function keys.
                0x7A => 0x70,
                0x78 => 0x71,
                0x63 => 0x72,
                0x76 => 0x73,
                0x60 => 0x74,
                0x61 => 0x75,
                0x62 => 0x76,
                0x64 => 0x77,
                0x65 => 0x78,
                0x6D => 0x79,
                0x67 => 0x7A,
                0x6F => 0x7B,
                // Keypad digits.
                0x52 => 0x60,
                0x53 => 0x61,
                0x54 => 0x62,
                0x55 => 0x63,
                0x56 => 0x64,
                0x57 => 0x65,
                0x58 => 0x66,
                0x59 => 0x67,
                0x5B => 0x68,
                0x5C => 0x69,
                _ => return None,
            });
        }
    };
    Some(vk as u32)
}

/// Bit of the modifier flags (`CGEventFlags`) that a modifier key sets,
/// used to tell a modifier press from its release on macOS.
pub fn mac_modifier_flag(code: u16) -> Option<u64> {
    match code {
        0x38 | 0x3C => Some(0x0002_0000), // Shift
        0x3B | 0x3E => Some(0x0004_0000), // Control
        0x3A | 0x3D => Some(0x0008_0000), // Option
        0x37 | 0x36 => Some(0x0010_0000), // Command
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::key_cell;

    #[test]
    fn mac_letters_and_specials() {
        assert_eq!(vk_from_mac(0x00), Some(b'A' as u32));
        assert_eq!(vk_from_mac(0x01), Some(b'S' as u32));
        assert_eq!(vk_from_mac(0x24), Some(0x0D));
        assert_eq!(vk_from_mac(0x33), Some(0x08));
        assert_eq!(vk_from_mac(0x39), Some(0x14));
        assert_eq!(vk_from_mac(0x31), Some(0x20));
        assert_eq!(vk_from_mac(0x3F), None); // Fn
    }

    #[test]
    fn every_mac_letter_is_unique_and_lands_on_the_board() {
        let mut seen = std::collections::HashSet::new();
        for code in 0u16..0x80 {
            if let Some(vk) = vk_from_mac(code) {
                if (0x41..=0x5A).contains(&vk) || (0x30..=0x39).contains(&vk) {
                    assert!(seen.insert(vk), "duplicate {vk:#x}");
                }
                let _ = key_cell(vk);
            }
        }
        assert_eq!(seen.len(), 36);
    }

    #[test]
    fn modifier_flags() {
        assert_eq!(mac_modifier_flag(0x38), Some(0x2_0000));
        assert_eq!(mac_modifier_flag(0x37), Some(0x10_0000));
        assert_eq!(mac_modifier_flag(0x00), None);
    }
}
