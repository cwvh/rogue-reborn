//! Key names, held actions, and which actions are held.

macro_rules! inputs {
    ($($v:ident => $n:expr,)*) => {
        /// A key or mouse button, named by its position, not by the character it types. The
        /// declaration order is the order of bindlist and the saved config.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u8)]
        pub enum Input { $($v,)* }

        impl Input {
            pub const ALL: &'static [Input] = &[$(Input::$v,)*];
            pub const COUNT: usize = Input::ALL.len();

            pub fn name(self) -> &'static str {
                match self { $(Input::$v => $n,)* }
            }
        }
    };
}

inputs! {
    A => "A", B => "B", C => "C", D => "D", E => "E", F => "F", G => "G", H => "H", I => "I",
    J => "J", K => "K", L => "L", M => "M", N => "N", O => "O", P => "P", Q => "Q", R => "R",
    S => "S", T => "T", U => "U", V => "V", W => "W", X => "X", Y => "Y", Z => "Z",
    Num0 => "0", Num1 => "1", Num2 => "2", Num3 => "3", Num4 => "4",
    Num5 => "5", Num6 => "6", Num7 => "7", Num8 => "8", Num9 => "9",
    Minus => "MINUS", Equals => "EQUALS", LeftBracket => "LEFTBRACKET", RightBracket => "RIGHTBRACKET",
    Backslash => "BACKSLASH", Semicolon => "SEMICOLON", Apostrophe => "APOSTROPHE", Comma => "COMMA",
    Period => "PERIOD", Slash => "SLASH", Grave => "GRAVE",
    Space => "SPACE", Enter => "ENTER", Tab => "TAB", Backspace => "BACKSPACE", Escape => "ESCAPE",
    Insert => "INSERT", Delete => "DELETE", Home => "HOME", End => "END", PageUp => "PAGEUP", PageDown => "PAGEDOWN",
    UpArrow => "UPARROW", DownArrow => "DOWNARROW", LeftArrow => "LEFTARROW", RightArrow => "RIGHTARROW",
    LeftShift => "LEFTSHIFT", RightShift => "RIGHTSHIFT", LeftCtrl => "LEFTCTRL", RightCtrl => "RIGHTCTRL",
    LeftAlt => "LEFTALT", RightAlt => "RIGHTALT", LeftSuper => "LEFTSUPER", RightSuper => "RIGHTSUPER",
    Menu => "MENU", CapsLock => "CAPSLOCK", NumLock => "NUMLOCK", ScrollLock => "SCROLLLOCK",
    PrintScreen => "PRINTSCREEN", Pause => "PAUSE", World1 => "WORLD1", World2 => "WORLD2",
    F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6", F7 => "F7",
    F8 => "F8", F9 => "F9", F10 => "F10", F11 => "F11", F12 => "F12", F13 => "F13",
    F14 => "F14", F15 => "F15", F16 => "F16", F17 => "F17", F18 => "F18", F19 => "F19",
    F20 => "F20", F21 => "F21", F22 => "F22", F23 => "F23", F24 => "F24", F25 => "F25",
    Kp0 => "KP0", Kp1 => "KP1", Kp2 => "KP2", Kp3 => "KP3", Kp4 => "KP4",
    Kp5 => "KP5", Kp6 => "KP6", Kp7 => "KP7", Kp8 => "KP8", Kp9 => "KP9",
    KpEnter => "KPENTER", KpPlus => "KPPLUS", KpMinus => "KPMINUS", KpStar => "KPSTAR", KpSlash => "KPSLASH", KpPeriod => "KPPERIOD",
    KpEquals => "KPEQUALS",
    Mouse1 => "MOUSE1", Mouse2 => "MOUSE2", Mouse3 => "MOUSE3", Mouse4 => "MOUSE4",
    Mouse5 => "MOUSE5", Mouse6 => "MOUSE6", Mouse7 => "MOUSE7", Mouse8 => "MOUSE8",
    WheelUp => "MWHEELUP", WheelDown => "MWHEELDOWN",
}

impl Input {
    pub fn from_name(name: &str) -> Option<Input> {
        Input::ALL.iter().copied().find(|i| i.name().eq_ignore_ascii_case(name))
    }

    pub fn is_wheel(self) -> bool {
        matches!(self, Input::WheelUp | Input::WheelDown)
    }

    /// The keys that chat and the console use for typing. WORLD1 and WORLD2 type characters
    /// on non-US keyboards.
    pub fn types_text(self) -> bool {
        (Input::A..=Input::Grave).contains(&self) || (Input::Kp0..=Input::KpEquals).contains(&self)
            || matches!(self, Input::Space | Input::Enter | Input::Backspace | Input::World1 | Input::World2)
    }

    /// Why ESCAPE and GRAVE cannot be bound
    pub fn reserved(self) -> Option<&'static str> {
        match self {
            Input::Escape => Some("ESCAPE is reserved: it quits the game, or closes the console"),
            Input::Grave => Some("GRAVE is reserved: it opens and closes the console"),
            _ => None,
        }
    }
}

/// An action that lasts while its key is held
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Action {
    Forward,
    Back,
    MoveLeft,
    MoveRight,
    PeekLeft,
    PeekRight,
    Attack,
    Walk,
    Speed,
}

impl Action {
    pub const COUNT: usize = Action::ALL.len();
    pub const ALL: [Action; 9] = [Action::Forward, Action::Back, Action::MoveLeft, Action::MoveRight, Action::PeekLeft, Action::PeekRight, Action::Attack, Action::Walk, Action::Speed];

    pub fn name(self) -> &'static str {
        match self {
            Action::Forward => "+forward",
            Action::Back => "+back",
            Action::MoveLeft => "+moveleft",
            Action::MoveRight => "+moveright",
            Action::PeekLeft => "+peekleft",
            Action::PeekRight => "+peekright",
            Action::Attack => "+attack",
            Action::Walk => "+walk",
            Action::Speed => "+speed",
        }
    }

    pub fn from_name(name: &str) -> Option<Action> {
        Action::ALL.iter().copied().find(|a| a.name().eq_ignore_ascii_case(name))
    }
}

/// The default bindings, as console lines
pub const DEFAULT_BINDS: &[&str] = &[
    "bind W +forward",
    "bind S +back",
    "bind A +moveleft",
    "bind D +moveright",
    "bind Q +peekleft",
    "bind E +peekright",
    "bind MOUSE1 +attack",
    "bind MOUSE2 +walk",
    "bind LEFTSHIFT +speed",
    "bind LEFTCTRL togglecrouch",
    "bind SPACE use",
    "bind BACKSPACE use",
    "bind R reload",
    "bind 1 gun",
    "bind 3 grenade",
    "bind V cull",
    "bind F view",
    "bind T \"toggle r_textured\"",
    "bind K \"toggle r_sky\"",
    "bind L \"toggle cl_lagmeter\"",
    "bind P \"toggle r_portals\"",
    "bind H \"toggle r_spritemode\"",
    "bind G \"toggle r_rooms\"",
    "bind C \"toggle r_collisions\"",
    "bind B \"toggle r_hitboxes\"",
    "bind N \"toggle r_blink\"",
    "bind F1 freefly",
    "bind F2 dump",
    "bind F3 restart",
    "bind F4 clip",
    "bind M mark",
];

/// Which actions are held. Each key holds at most one action, and scripts hold actions
/// directly. An action is down while any key or script holds it.
pub struct Holds {
    by_input: [Option<Action>; Input::COUNT],
    holders: [u8; Action::COUNT],
    // Script holds, one bit per action
    script: u16,
}

const _: () = assert!(Action::COUNT <= 16, "script holds are bits of a u16");

impl Default for Holds {
    fn default() -> Self {
        Holds { by_input: [None; Input::COUNT], holders: [0; Action::COUNT], script: 0 }
    }
}

impl Holds {
    // A second press of a key that already holds an action is ignored
    pub fn press(&mut self, input: Input, action: Action) {
        let slot = &mut self.by_input[input as usize];
        if slot.is_none() {
            *slot = Some(action);
            self.holders[action as usize] += 1;
        }
    }

    // Ends the action this key started, even if the key was rebound since
    pub fn release(&mut self, input: Input) -> Option<Action> {
        let action = self.by_input[input as usize].take()?;
        self.holders[action as usize] -= 1;
        Some(action)
    }

    pub fn script(&mut self, action: Action, on: bool) {
        let bit = 1 << action as u16;
        self.script = if on { self.script | bit } else { self.script & !bit };
    }

    pub fn down(&self, action: Action) -> bool {
        self.holders[action as usize] > 0 || self.script & (1 << action as u16) != 0
    }

    // Releases every key. Script holds stay.
    pub fn release_inputs(&mut self) {
        self.by_input = [None; Input::COUNT];
        self.holders = [0; Action::COUNT];
    }

    pub fn clear(&mut self) {
        self.release_inputs();
        self.script = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_in_any_case() {
        for &i in Input::ALL {
            assert_eq!(Input::from_name(i.name()), Some(i));
            assert_eq!(Input::from_name(&i.name().to_ascii_lowercase()), Some(i));
        }
        assert_eq!(Input::from_name("uparrow"), Some(Input::UpArrow));
        assert_eq!(Input::from_name("nokey"), None);
        assert_eq!(Input::from_name(""), None);
    }

    #[test]
    fn names_are_unique_and_indexes_follow_the_order() {
        let mut names: Vec<_> = Input::ALL.iter().map(|i| i.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Input::COUNT);
        assert!(Input::ALL.iter().enumerate().all(|(n, i)| *i as usize == n));
        assert!(Action::ALL.iter().enumerate().all(|(n, a)| *a as usize == n));
    }

    #[test]
    fn wheels_and_reserved() {
        assert!(Input::WheelUp.is_wheel() && Input::WheelDown.is_wheel());
        assert!(!Input::Mouse1.is_wheel());
        assert!(Input::Escape.reserved().is_some() && Input::Grave.reserved().is_some());
        assert!(Input::A.reserved().is_none());
    }

    #[test]
    fn text_keys() {
        for i in [Input::A, Input::Z, Input::Num0, Input::Grave, Input::Space, Input::Enter, Input::Backspace, Input::Kp0, Input::KpEnter, Input::KpEquals, Input::World1, Input::World2] {
            assert!(i.types_text(), "{i:?}");
        }
        for i in [Input::Tab, Input::Escape, Input::F2, Input::LeftShift, Input::UpArrow, Input::Mouse1, Input::WheelUp] {
            assert!(!i.types_text(), "{i:?}");
        }
    }

    #[test]
    fn action_names() {
        for a in Action::ALL {
            assert_eq!(Action::from_name(a.name()), Some(a));
            assert_eq!(Action::from_name(&a.name().to_ascii_uppercase()), Some(a));
        }
        assert_eq!(Action::from_name("forward"), None);
    }

    #[test]
    fn duplicate_press_and_stray_release() {
        let mut h = Holds::default();
        h.press(Input::W, Action::Forward);
        h.press(Input::W, Action::Back);
        assert!(!h.down(Action::Back));
        assert_eq!(h.release(Input::W), Some(Action::Forward));
        assert!(!h.down(Action::Forward));
        assert_eq!(h.release(Input::W), None);
        assert!(!h.down(Action::Forward));
    }

    #[test]
    fn two_keys_hold_one_action() {
        let mut h = Holds::default();
        h.press(Input::W, Action::Forward);
        h.press(Input::UpArrow, Action::Forward);
        h.release(Input::W);
        assert!(h.down(Action::Forward));
        h.release(Input::UpArrow);
        assert!(!h.down(Action::Forward));
    }

    #[test]
    fn script_holds_beside_keys() {
        let mut h = Holds::default();
        h.script(Action::Forward, true);
        h.script(Action::Attack, true);
        h.press(Input::W, Action::Forward);
        assert!(h.down(Action::Forward) && h.down(Action::Attack));
        h.release_inputs();
        assert!(h.down(Action::Forward));
        h.script(Action::Forward, false);
        assert!(!h.down(Action::Forward) && h.down(Action::Attack));
        h.clear();
        assert!(!h.down(Action::Attack));
        // Releasing W after clear() does nothing
        assert_eq!(h.release(Input::W), None);
    }
}
