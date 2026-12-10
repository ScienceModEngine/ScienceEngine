macro_rules! keyList {
    ($($Name:ident),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Key {
            $($Name),*
        }

        impl Key {
            pub const All: &'static [Key] = &[$(Key::$Name),*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Key::$Name => stringify!($Name)),*
                }
            }
        }
    };
}

keyList!(
    A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Zero, One, Two, Three, Four, Five, Six, Seven, Eight, Nine,
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    Escape, Tab, CapsLock, SpaceBar, Enter, BackSpace, Delete, Insert, Home, End, PageUp, PageDown,
    Left, Right, Up, Down,
    LeftShift, RightShift, LeftControl, RightControl, LeftAlt, RightAlt,
    Tilde, Hyphen, Equals, LeftBracket, RightBracket, Backslash, Semicolon, Apostrophe, Comma, Period, Slash,
    NumPadZero, NumPadOne, NumPadTwo, NumPadThree, NumPadFour, NumPadFive, NumPadSix, NumPadSeven, NumPadEight, NumPadNine,
    Multiply, Add, Subtract, Decimal, Divide,
    Pause, ScrollLock, NumLock,
    LeftMouseButton, RightMouseButton, MiddleMouseButton, ThumbMouseButton, ThumbMouseButton2, MouseScrollUp, MouseScrollDown,
);

impl Key {
    pub fn fromName(Name: &str) -> Option<Key> {
        let Wanted = Name.trim();
        Key::All.iter().copied().find(|Candidate| Candidate.name().eq_ignore_ascii_case(Wanted))
    }

    pub fn isMouse(self) -> bool {
        matches!(
            self,
            Key::LeftMouseButton | Key::RightMouseButton | Key::MiddleMouseButton | Key::ThumbMouseButton | Key::ThumbMouseButton2 | Key::MouseScrollUp | Key::MouseScrollDown
        )
    }
}
