//! Console settings (cvars), read and changed by name.
//!
//! A cvar's value lives in a field of the game's own struct. The cvar reaches it through an
//! accessor function, so the game reads its settings as plain fields.

use std::fmt;

use crate::command::quote;

pub enum Kind<T> {
    Bool { get: fn(&mut T) -> &mut bool, default: bool },
    /// A choice from 0 to count - 1. The count can change at run time. A count of 0 means
    /// there is nothing to choose.
    Int { get: fn(&mut T) -> &mut usize, count: fn(&T) -> usize, default: usize },
    /// A finite number up to max. It must be above min, or equal to it if min_open is false.
    Float { get: fn(&mut T) -> &mut f32, min: f32, max: f32, min_open: bool, default: f32 },
}

pub struct Cvar<T> {
    pub name: &'static str,
    pub description: &'static str,
    // Saved to the config file
    pub archived: bool,
    pub kind: Kind<T>,
    // Runs after the value changes. It can return a line to show.
    pub hook: Option<fn(&mut T) -> Option<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CvarId(u16);

/// A cvar value. Cvars::set checks it before storing it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(usize),
    Float(f32),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Bool(v) => write!(f, "{}", *v as u8),
            Value::Int(v) => write!(f, "{v}"),
            Value::Float(v) => write!(f, "{v}"),
        }
    }
}

impl<T> Cvar<T> {
    pub fn bool(name: &'static str, description: &'static str, default: bool, get: fn(&mut T) -> &mut bool) -> Self {
        Cvar { name, description, archived: false, kind: Kind::Bool { get, default }, hook: None }
    }

    pub fn int(name: &'static str, description: &'static str, default: usize, count: fn(&T) -> usize, get: fn(&mut T) -> &mut usize) -> Self {
        Cvar { name, description, archived: false, kind: Kind::Int { get, count, default }, hook: None }
    }

    pub fn float(name: &'static str, description: &'static str, default: f32, range: (f32, f32), min_open: bool, get: fn(&mut T) -> &mut f32) -> Self {
        Cvar { name, description, archived: false, kind: Kind::Float { get, min: range.0, max: range.1, min_open, default }, hook: None }
    }

    pub fn archived(mut self) -> Self {
        self.archived = true;
        self
    }

    pub fn on_change(mut self, hook: fn(&mut T) -> Option<String>) -> Self {
        self.hook = Some(hook);
        self
    }

    pub fn current(&self, t: &mut T) -> Value {
        match &self.kind {
            Kind::Bool { get, .. } => Value::Bool(*get(t)),
            Kind::Int { get, .. } => Value::Int(*get(t)),
            Kind::Float { get, .. } => Value::Float(*get(t)),
        }
    }

    pub fn default(&self) -> Value {
        match self.kind {
            Kind::Bool { default, .. } => Value::Bool(default),
            Kind::Int { default, .. } => Value::Int(default),
            Kind::Float { default, .. } => Value::Float(default),
        }
    }

    // The accepted values, for error messages
    pub fn accepts(&self, t: &T) -> String {
        match &self.kind {
            Kind::Bool { .. } => "0 or 1".to_string(),
            Kind::Int { count, .. } => match count(t) {
                0 => "nothing, as there is nothing to choose".to_string(),
                1 => "0".to_string(),
                n => format!("a whole number from 0 to {}", n - 1),
            },
            Kind::Float { min, max, min_open: true, .. } => format!("a number above {min} and up to {max}"),
            Kind::Float { min, max, .. } => format!("a number from {min} to {max}"),
        }
    }

    fn refuse(&self, t: &T, text: &str) -> String {
        format!("\"{}\" cannot be {}: it accepts {}", self.name, quote(text), self.accepts(t))
    }
}

fn fits<T>(kind: &Kind<T>, t: &T, value: Value) -> bool {
    match (kind, value) {
        (Kind::Bool { .. }, Value::Bool(_)) => true,
        (Kind::Int { count, .. }, Value::Int(v)) => v < count(t),
        (Kind::Float { min, max, min_open, .. }, Value::Float(v)) => v.is_finite() && v <= *max && (v > *min || (!min_open && v == *min)),
        _ => false,
    }
}

pub struct Cvars<T> {
    list: Vec<Cvar<T>>,
}

impl<T> Default for Cvars<T> {
    fn default() -> Self {
        Cvars { list: Vec::new() }
    }
}

impl<T> Cvars<T> {
    // Panics on a duplicate or malformed name. Names are lower case with no spaces.
    pub fn register(&mut self, cvar: Cvar<T>) -> CvarId {
        let name = cvar.name;
        assert!(!name.is_empty() && !name.starts_with('+') && !name.starts_with("//") && !name.contains(|c: char| c.is_whitespace() || c.is_ascii_uppercase() || c == '"' || c == '\\'), "bad cvar name {name:?}");
        assert!(self.find(name).is_none(), "cvar {name:?} registered twice");
        self.list.push(cvar);
        CvarId(u16::try_from(self.list.len() - 1).expect("too many cvars"))
    }

    pub fn find(&self, name: &str) -> Option<CvarId> {
        let at = self.list.iter().position(|c| c.name.eq_ignore_ascii_case(name))?;
        Some(CvarId(at as u16))
    }

    pub fn get(&self, id: CvarId) -> &Cvar<T> {
        &self.list[id.0 as usize]
    }

    // In the order registered
    pub fn iter(&self) -> impl Iterator<Item = &Cvar<T>> {
        self.list.iter()
    }

    pub fn query(&self, id: CvarId, t: &mut T) -> String {
        let c = self.get(id);
        format!("\"{}\" is \"{}\" (default \"{}\") - {}", c.name, c.current(t), c.default(), c.description)
    }

    pub fn parse(&self, id: CvarId, t: &T, text: &str) -> Result<Value, String> {
        let c = self.get(id);
        let value = match &c.kind {
            Kind::Bool { .. } => match text {
                "0" => Some(false),
                "1" => Some(true),
                _ if text.eq_ignore_ascii_case("false") => Some(false),
                _ if text.eq_ignore_ascii_case("true") => Some(true),
                _ => None,
            }
            .map(Value::Bool),
            // An int's range can depend on the map, so set checks it. A key bound on one map
            // then still works on another.
            Kind::Int { .. } => text.parse::<usize>().ok().map(Value::Int),
            Kind::Float { .. } => text.parse::<f32>().ok().map(Value::Float).filter(|v| fits(&c.kind, t, *v)),
        };
        value.ok_or_else(|| c.refuse(t, text))
    }

    // Checks the value's range, which parse leaves to it for an int. Runs the hook only if the
    // value changed.
    pub fn set(&self, id: CvarId, t: &mut T, value: Value, out: &mut Vec<String>) -> Result<(), String> {
        let c = self.get(id);
        if !fits(&c.kind, t, value) {
            return Err(c.refuse(t, &value.to_string()));
        }
        if c.current(t) == value {
            return Ok(());
        }
        match (&c.kind, value) {
            (Kind::Bool { get, .. }, Value::Bool(v)) => *get(t) = v,
            (Kind::Int { get, .. }, Value::Int(v)) => *get(t) = v,
            (Kind::Float { get, .. }, Value::Float(v)) => *get(t) = v,
            _ => unreachable!("fits refuses a value of another kind"),
        }
        out.extend(c.hook.and_then(|hook| hook(t)));
        Ok(())
    }

    pub fn check_toggle(&self, id: CvarId) -> Result<(), String> {
        match self.get(id).kind {
            Kind::Float { .. } => Err(format!("\"{}\" is a number and cannot be toggled", self.get(id).name)),
            _ => Ok(()),
        }
    }

    pub fn toggle(&self, id: CvarId, t: &mut T, out: &mut Vec<String>) -> Result<(), String> {
        self.check_toggle(id)?;
        let c = self.get(id);
        let next = match (&c.kind, c.current(t)) {
            (Kind::Int { count, .. }, Value::Int(v)) => match count(t) {
                0 => return Err(format!("\"{}\" has nothing to choose", c.name)),
                n => Value::Int((v + 1) % n),
            },
            (_, Value::Bool(v)) => Value::Bool(!v),
            _ => unreachable!("check_toggle refuses floats"),
        };
        self.set(id, t, next, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct S {
        flag: bool,
        pick: usize,
        picks: usize,
        speed: f32,
        changes: u32,
    }

    fn cvars() -> (Cvars<S>, [CvarId; 3]) {
        let mut c = Cvars::default();
        let flag = c.register(Cvar::bool("flag", "a flag", false, |s: &mut S| &mut s.flag).on_change(|s| {
            s.changes += 1;
            Some("flag changed".to_string())
        }));
        let pick = c.register(Cvar::int("pick", "a choice", 0, |s: &S| s.picks, |s: &mut S| &mut s.pick));
        let speed = c.register(Cvar::float("speed", "a speed", 0.1, (0.0, 10.0), true, |s: &mut S| &mut s.speed).archived());
        (c, [flag, pick, speed])
    }

    fn set(c: &Cvars<S>, id: CvarId, s: &mut S, text: &str) -> Result<Vec<String>, String> {
        let value = c.parse(id, s, text)?;
        let mut out = Vec::new();
        c.set(id, s, value, &mut out)?;
        Ok(out)
    }

    #[test]
    fn names_are_found_in_any_case() {
        let (c, [flag, _, speed]) = cvars();
        assert_eq!(c.find("FLAG"), Some(flag));
        assert_eq!(c.find("speed"), Some(speed));
        assert_eq!(c.find("nosuch"), None);
    }

    #[test]
    fn bool_accepts_words_and_prints_numbers() {
        let (c, [flag, ..]) = cvars();
        let mut s = S::default();
        assert_eq!(set(&c, flag, &mut s, "TRUE").unwrap(), ["flag changed"]);
        assert!(s.flag);
        assert!(c.query(flag, &mut s).contains("\"1\""));
        assert!(set(&c, flag, &mut s, "2").is_err());
        assert!(s.flag);
        assert_eq!(s.changes, 1);
    }

    #[test]
    fn int_stays_in_its_count() {
        let (c, [_, pick, _]) = cvars();
        let mut s = S { picks: 3, ..S::default() };
        set(&c, pick, &mut s, "2").unwrap();
        assert_eq!(s.pick, 2);
        assert!(set(&c, pick, &mut s, "3").is_err());
        assert!(set(&c, pick, &mut s, "-1").is_err());
        assert_eq!(s.pick, 2);
        c.toggle(pick, &mut s, &mut Vec::new()).unwrap();
        assert_eq!(s.pick, 0);
    }

    #[test]
    fn int_rechecks_a_value_kept_from_before() {
        let (c, [_, pick, _]) = cvars();
        let mut s = S { picks: 3, ..S::default() };
        let two = c.parse(pick, &s, "2").unwrap();
        s.picks = 2;
        assert!(c.set(pick, &mut s, two, &mut Vec::new()).is_err());
        assert_eq!(s.pick, 0);
    }

    #[test]
    fn int_with_no_count_refuses() {
        let (c, [_, pick, _]) = cvars();
        let mut s = S::default();
        assert!(set(&c, pick, &mut s, "0").unwrap_err().contains("nothing"));
        assert!(c.toggle(pick, &mut s, &mut Vec::new()).is_err());
    }

    #[test]
    fn float_must_be_finite_and_in_range() {
        let (c, [_, _, speed]) = cvars();
        let mut s = S { speed: 0.5, ..S::default() };
        for bad in ["NaN", "inf", "-inf", "infinity", "1e999", "0", "-1", "10.5", "x", ""] {
            assert!(set(&c, speed, &mut s, bad).is_err(), "{bad}");
            assert_eq!(s.speed, 0.5);
        }
        set(&c, speed, &mut s, "10").unwrap();
        assert_eq!(s.speed, 10.0);
        set(&c, speed, &mut s, "0.01").unwrap();
        assert!(c.toggle(speed, &mut s, &mut Vec::new()).is_err());
        assert!(c.check_toggle(speed).is_err());
    }

    #[test]
    fn set_checks_the_value_it_is_given() {
        let (c, [flag, _, speed]) = cvars();
        let mut s = S { speed: 0.5, ..S::default() };
        assert!(c.set(speed, &mut s, Value::Float(f32::NAN), &mut Vec::new()).is_err());
        assert!(c.set(speed, &mut s, Value::Bool(true), &mut Vec::new()).is_err());
        assert!(c.set(flag, &mut s, Value::Float(1.0), &mut Vec::new()).is_err());
        assert_eq!(s.speed, 0.5);
        assert!(!s.flag);
    }

    #[test]
    fn the_hook_runs_only_on_a_change() {
        let (c, [flag, ..]) = cvars();
        let mut s = S::default();
        assert_eq!(set(&c, flag, &mut s, "1").unwrap(), ["flag changed"]);
        assert!(set(&c, flag, &mut s, "1").unwrap().is_empty());
        assert_eq!(s.changes, 1);
    }

    #[test]
    #[should_panic]
    fn a_name_that_reads_as_a_comment_is_a_bug() {
        let (mut c, _) = cvars();
        c.register(Cvar::bool("//flag", "a comment", false, |s: &mut S| &mut s.flag));
    }

    #[test]
    fn values_print_as_they_parse() {
        let (c, [flag, _, speed]) = cvars();
        let s = S::default();
        for (id, text) in [(flag, "1"), (flag, "0"), (speed, "0.1"), (speed, "0.15"), (speed, "7.123457")] {
            assert_eq!(c.parse(id, &s, text).unwrap().to_string(), text);
        }
    }

    #[test]
    #[should_panic]
    fn duplicate_names_are_a_bug() {
        let (mut c, _) = cvars();
        c.register(Cvar::bool("flag", "again", false, |s: &mut S| &mut s.flag));
    }
}
