use science::Key;

#[link(name = "user32")]
unsafe extern "system" {
    fn MapVirtualKeyW(Code: u32, MapType: u32) -> u32;
}

const VscToVkEx: u32 = 3;
const VkToVsc: u32 = 0;

pub fn keyFromVirtual(Virtual: u32, LParam: isize) -> Option<Key> {
    let Extended = (LParam >> 24) & 1 == 1;
    let Scan = ((LParam >> 16) & 0xFF) as u32;
    let Found = match Virtual {
        0x41..=0x5A => Key::All[(Virtual - 0x41) as usize],
        0x30..=0x39 => [Key::Zero, Key::One, Key::Two, Key::Three, Key::Four, Key::Five, Key::Six, Key::Seven, Key::Eight, Key::Nine][(Virtual - 0x30) as usize],
        0x70..=0x7B => [Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10, Key::F11, Key::F12][(Virtual - 0x70) as usize],
        0x60..=0x69 => [
            Key::NumPadZero,
            Key::NumPadOne,
            Key::NumPadTwo,
            Key::NumPadThree,
            Key::NumPadFour,
            Key::NumPadFive,
            Key::NumPadSix,
            Key::NumPadSeven,
            Key::NumPadEight,
            Key::NumPadNine,
        ][(Virtual - 0x60) as usize],
        0x6A => Key::Multiply,
        0x6B => Key::Add,
        0x6D => Key::Subtract,
        0x6E => Key::Decimal,
        0x6F => Key::Divide,
        0x08 => Key::BackSpace,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x13 => Key::Pause,
        0x14 => Key::CapsLock,
        0x1B => Key::Escape,
        0x20 => Key::SpaceBar,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x23 => Key::End,
        0x24 => Key::Home,
        0x25 => Key::Left,
        0x26 => Key::Up,
        0x27 => Key::Right,
        0x28 => Key::Down,
        0x2D => Key::Insert,
        0x2E => Key::Delete,
        0x90 => Key::NumLock,
        0x91 => Key::ScrollLock,
        0x10 => {
            if unsafe { MapVirtualKeyW(Scan, VscToVkEx) } == 0xA1 {
                Key::RightShift
            } else {
                Key::LeftShift
            }
        }
        0x11 => {
            if Extended {
                Key::RightControl
            } else {
                Key::LeftControl
            }
        }
        0x12 => {
            if Extended {
                Key::RightAlt
            } else {
                Key::LeftAlt
            }
        }
        0xA0 => Key::LeftShift,
        0xA1 => Key::RightShift,
        0xA2 => Key::LeftControl,
        0xA3 => Key::RightControl,
        0xA4 => Key::LeftAlt,
        0xA5 => Key::RightAlt,
        0xBA => Key::Semicolon,
        0xBB => Key::Equals,
        0xBC => Key::Comma,
        0xBD => Key::Hyphen,
        0xBE => Key::Period,
        0xBF => Key::Slash,
        0xC0 => Key::Tilde,
        0xDB => Key::LeftBracket,
        0xDC => Key::Backslash,
        0xDD => Key::RightBracket,
        0xDE => Key::Apostrophe,
        _ => return None,
    };
    Some(Found)
}

pub fn virtualFromKey(Wanted: Key) -> Option<u32> {
    let Index = Key::All.iter().position(|Candidate| *Candidate == Wanted)? as u32;
    if Index < 26 {
        return Some(0x41 + Index);
    }
    let Found = match Wanted {
        Key::Zero => 0x30,
        Key::One => 0x31,
        Key::Two => 0x32,
        Key::Three => 0x33,
        Key::Four => 0x34,
        Key::Five => 0x35,
        Key::Six => 0x36,
        Key::Seven => 0x37,
        Key::Eight => 0x38,
        Key::Nine => 0x39,
        Key::F1 => 0x70,
        Key::F2 => 0x71,
        Key::F3 => 0x72,
        Key::F4 => 0x73,
        Key::F5 => 0x74,
        Key::F6 => 0x75,
        Key::F7 => 0x76,
        Key::F8 => 0x77,
        Key::F9 => 0x78,
        Key::F10 => 0x79,
        Key::F11 => 0x7A,
        Key::F12 => 0x7B,
        Key::NumPadZero => 0x60,
        Key::NumPadOne => 0x61,
        Key::NumPadTwo => 0x62,
        Key::NumPadThree => 0x63,
        Key::NumPadFour => 0x64,
        Key::NumPadFive => 0x65,
        Key::NumPadSix => 0x66,
        Key::NumPadSeven => 0x67,
        Key::NumPadEight => 0x68,
        Key::NumPadNine => 0x69,
        Key::Multiply => 0x6A,
        Key::Add => 0x6B,
        Key::Subtract => 0x6D,
        Key::Decimal => 0x6E,
        Key::Divide => 0x6F,
        Key::BackSpace => 0x08,
        Key::Tab => 0x09,
        Key::Enter => 0x0D,
        Key::Pause => 0x13,
        Key::CapsLock => 0x14,
        Key::Escape => 0x1B,
        Key::SpaceBar => 0x20,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::End => 0x23,
        Key::Home => 0x24,
        Key::Left => 0x25,
        Key::Up => 0x26,
        Key::Right => 0x27,
        Key::Down => 0x28,
        Key::Insert => 0x2D,
        Key::Delete => 0x2E,
        Key::NumLock => 0x90,
        Key::ScrollLock => 0x91,
        Key::LeftShift => 0xA0,
        Key::RightShift => 0xA1,
        Key::LeftControl => 0xA2,
        Key::RightControl => 0xA3,
        Key::LeftAlt => 0xA4,
        Key::RightAlt => 0xA5,
        Key::Semicolon => 0xBA,
        Key::Equals => 0xBB,
        Key::Comma => 0xBC,
        Key::Hyphen => 0xBD,
        Key::Period => 0xBE,
        Key::Slash => 0xBF,
        Key::Tilde => 0xC0,
        Key::LeftBracket => 0xDB,
        Key::Backslash => 0xDC,
        Key::RightBracket => 0xDD,
        Key::Apostrophe => 0xDE,
        _ => return None,
    };
    Some(Found)
}

pub fn scanFromVirtual(Virtual: u32) -> u32 {
    unsafe { MapVirtualKeyW(Virtual, VkToVsc) }
}
