//! Runs console commands, and holds the key bindings and settings.
//!
//! Each line is parsed once into what it does. A binding stores that parsed form, so a key
//! press is just a match. Commands that act on the game, such as reload or restart, come back
//! as a `ClientCommand` for the game to carry out.

use std::fmt::Write;

use crate::binds::{Action, DEFAULT_BINDS, Holds, Input};
use crate::command::{quote, tokenize};
use crate::cvar::{Cvar, CvarId, Cvars, Value};

/// A command the game carries out, not the console
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientCommand {
    ToggleCrouch,
    Use,
    Reload,
    Gun,
    Grenade,
    Cull,
    View,
    FreeFly,
    Dump,
    Restart,
    Clip,
    Mark,
    WriteConfig,
}

/// What a key does. It is resolved when the key is bound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Hold(Action),
    Client(ClientCommand),
    Toggle(CvarId),
    Set(CvarId, Value),
    Query(CvarId),
    BindList,
    CvarList,
    Help,
}

#[derive(Clone)]
pub struct Bindings {
    keys: [Option<Target>; Input::COUNT],
}

impl Default for Bindings {
    fn default() -> Self {
        Bindings { keys: [None; Input::COUNT] }
    }
}

impl Bindings {
    pub fn get(&self, input: Input) -> Option<Target> {
        self.keys[input as usize]
    }

    // In key order
    pub fn iter(&self) -> impl Iterator<Item = (Input, Target)> {
        Input::ALL.iter().filter_map(|&i| self.keys[i as usize].map(|t| (i, t)))
    }

    fn set(&mut self, input: Input, target: Target) -> Result<(), String> {
        if let Some(why) = input.reserved() {
            return Err(why.to_string());
        }
        if input.is_wheel() && matches!(target, Target::Hold(_)) {
            return Err(format!("{} cannot hold an action: a wheel has no release", input.name()));
        }
        self.keys[input as usize] = Some(target);
        Ok(())
    }

    // Returns whether the key was bound
    fn remove(&mut self, input: Input) -> Result<bool, String> {
        if let Some(why) = input.reserved() {
            return Err(why.to_string());
        }
        Ok(self.keys[input as usize].take().is_some())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Does {
    Bind,
    Unbind,
    BindDefaults,
    BindList,
    CvarList,
    Help,
    Toggle,
    Client(ClientCommand),
}

struct Command {
    name: &'static str,
    usage: &'static str,
    about: &'static str,
    does: Does,
}

const fn local(name: &'static str, usage: &'static str, about: &'static str, does: Does) -> Command {
    Command { name, usage, about, does }
}

const fn client(name: &'static str, about: &'static str, which: ClientCommand) -> Command {
    Command { name, usage: name, about, does: Does::Client(which) }
}

const COMMANDS: &[Command] = &[
    local("bind", "bind KEY [TARGET]", "bind a key to a held action or a command, or show its binding", Does::Bind),
    local("unbind", "unbind KEY", "remove a key's binding", Does::Unbind),
    local("bindlist", "bindlist", "list the bindings", Does::BindList),
    local("binddefaults", "binddefaults", "restore the built-in bindings and leave the settings alone", Does::BindDefaults),
    local("help", "help [NAME]", "list what there is, or describe one thing", Does::Help),
    local("cvarlist", "cvarlist", "list the settings and their values", Does::CvarList),
    local("toggle", "toggle NAME", "flip a 0/1 setting, or step a choice to the next value", Does::Toggle),
    client("writeconfig", "save the bindings and saved settings", ClientCommand::WriteConfig),
    client("togglecrouch", "crouch, or stand if crouched", ClientCommand::ToggleCrouch),
    client("use", "use the door or item in front", ClientCommand::Use),
    client("reload", "reload the weapon", ClientCommand::Reload),
    client("gun", "switch to the gun", ClientCommand::Gun),
    client("grenade", "switch to the grenade", ClientCommand::Grenade),
    client("cull", "turn visibility culling on or off", ClientCommand::Cull),
    client("view", "change the view: third person, or the watch view", ClientCommand::View),
    client("freefly", "switch between playing and free-fly", ClientCommand::FreeFly),
    client("dump", "dump debug state", ClientCommand::Dump),
    client("restart", "restart the client", ClientCommand::Restart),
    client("clip", "capture a clip", ClientCommand::Clip),
    client("mark", "mark the recording", ClientCommand::Mark),
];

fn find_command(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name.eq_ignore_ascii_case(name))
}

fn client_name(which: ClientCommand) -> &'static str {
    COMMANDS.iter().find(|c| c.does == Does::Client(which)).expect("every client command is in the table").name
}

// A parsed console line
enum Line<'a> {
    Run(Target),
    Bind(Input, Target),
    ShowBind(Input),
    Unbind(Input),
    BindDefaults,
    HelpOn(&'a str),
}

// The first lines of a saved config
const CONFIG_HEADER: &str = "// The bindings and settings that differ from the defaults.\n\
    // Saving rewrites this file, so comments added here are lost.\n";

pub struct Console<T> {
    cvars: Cvars<T>,
    binds: Bindings,
    // The bindings install_defaults made, to save only what differs from them
    defaults: Bindings,
    holds: Holds,
    // The keys that are down. A key only acts when freshly pressed.
    down: [bool; Input::COUNT],
}

impl<T> Default for Console<T> {
    fn default() -> Self {
        Console { cvars: Cvars::default(), binds: Bindings::default(), defaults: Bindings::default(), holds: Holds::default(), down: [false; Input::COUNT] }
    }
}

impl<T> Console<T> {
    // Panics if the name is already a command or an action
    pub fn add_cvar(&mut self, cvar: Cvar<T>) -> CvarId {
        assert!(find_command(cvar.name).is_none() && Action::from_name(cvar.name).is_none(), "cvar {:?} clashes with a command", cvar.name);
        self.cvars.register(cvar)
    }

    pub fn cvars(&self) -> &Cvars<T> {
        &self.cvars
    }

    pub fn bindings(&self) -> &Bindings {
        &self.binds
    }

    // Installs the default bindings. Register the cvars first, since some bindings use them.
    pub fn install_defaults(&mut self, t: &mut T, out: &mut Vec<String>) {
        self.binds = Bindings::default();
        self.holds.release_inputs();
        for line in DEFAULT_BINDS {
            let tokens = tokenize(line).expect("default binding lines are well formed");
            if let Err(e) = self.parse(t, &tokens).and_then(|l| self.perform(t, l, out)) {
                out.push(format!("default {line:?}: {e}"));
            }
        }
        self.defaults = self.binds.clone();
    }

    // Writes the bindings and saved settings that differ from their defaults, as lines that
    // load back to the same state. Bindings come in key order, then settings in the order they
    // were added.
    pub fn config(&self, t: &mut T) -> String {
        let mut text = String::from(CONFIG_HEADER);
        for &input in Input::ALL {
            let now = self.binds.get(input);
            if now == self.defaults.get(input) {
                continue;
            }
            // Writing to a String cannot fail
            let _ = match now {
                Some(target) => writeln!(text, "{}", self.bind_line(input, target)),
                None => writeln!(text, "unbind {}", input.name()),
            };
        }
        for c in self.cvars.iter().filter(|c| c.archived) {
            let now = c.current(t);
            if now != c.default() {
                let _ = writeln!(text, "{} {}", c.name, quote(&now.to_string()));
            }
        }
        text
    }

    // Runs a line typed at the prompt. Its output goes to out.
    pub fn run(&mut self, t: &mut T, line: &str, out: &mut Vec<String>) -> Option<ClientCommand> {
        let tokens = match tokenize(line) {
            Ok(tokens) if tokens.is_empty() => return None,
            Ok(tokens) => tokens,
            Err(e) => {
                out.push(e);
                return None;
            }
        };
        match self.parse(t, &tokens).and_then(|l| self.perform(t, l, out)) {
            Ok(client) => client,
            Err(e) => {
                out.push(e);
                None
            }
        }
    }

    // Runs a config file. It may only bind keys and set values. Each error goes to out with its
    // file and line. Loading goes on after an error.
    pub fn load(&mut self, t: &mut T, text: &str, file_name: &str, out: &mut Vec<String>) {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for (i, line) in text.lines().enumerate() {
            let result = tokenize(line).and_then(|tokens| {
                if tokens.is_empty() {
                    return Ok(());
                }
                match self.parse(t, &tokens)? {
                    l @ (Line::Bind(..) | Line::Unbind(_) | Line::BindDefaults | Line::Run(Target::Set(..))) => self.perform(t, l, out).map(|_| ()),
                    Line::ShowBind(_) => Err("bind needs a target in a config file".to_string()),
                    Line::Run(Target::Query(id)) => Err(format!("\"{}\" needs a value in a config file", self.cvars.get(id).name)),
                    Line::Run(Target::Hold(a)) => Err(format!("{} is a held action: use bind KEY {}", a.name(), a.name())),
                    _ => Err(format!("\"{}\" cannot be used in a config file", tokens[0])),
                }
            });
            if let Err(e) = result {
                out.push(format!("{file_name}:{}: {e}", i + 1));
            }
        }
    }

    // Runs the binding of a key that went down. A key already down does nothing. So a key
    // rebound while held needs a fresh press. Each wheel step counts, since the wheel has no
    // release.
    pub fn press(&mut self, t: &mut T, input: Input, out: &mut Vec<String>) -> Option<ClientCommand> {
        if !input.is_wheel() {
            if self.down[input as usize] {
                return None;
            }
            self.down[input as usize] = true;
        }
        match self.binds.get(input)? {
            Target::Hold(action) => {
                self.holds.press(input, action);
                None
            }
            target => self.run_target(t, target, out).unwrap_or_else(|e| {
                out.push(e);
                None
            }),
        }
    }

    pub fn release(&mut self, input: Input) {
        self.down[input as usize] = false;
        self.holds.release(input);
    }

    // Releases every key, as when the window loses focus. Each key then needs a fresh press.
    // Script holds stay.
    pub fn let_go(&mut self) {
        self.down = [false; Input::COUNT];
        self.holds.release_inputs();
    }

    pub fn down(&self, action: Action) -> bool {
        self.holds.down(action)
    }

    pub fn script(&mut self, action: Action, on: bool) {
        self.holds.script(action, on);
    }

    // The target as written in a bind line
    pub fn target_text(&self, target: Target) -> String {
        match target {
            Target::Hold(a) => a.name().to_string(),
            Target::Client(which) => client_name(which).to_string(),
            Target::Toggle(id) => format!("toggle {}", self.cvars.get(id).name),
            Target::Set(id, value) => format!("{} {value}", self.cvars.get(id).name),
            Target::Query(id) => self.cvars.get(id).name.to_string(),
            Target::BindList => "bindlist".to_string(),
            Target::CvarList => "cvarlist".to_string(),
            Target::Help => "help".to_string(),
        }
    }

    pub fn bind_line(&self, input: Input, target: Target) -> String {
        format!("bind {} {}", input.name(), quote(&self.target_text(target)))
    }

    // Parses and checks a line without changing anything
    fn parse<'a>(&self, t: &T, tokens: &'a [String]) -> Result<Line<'a>, String> {
        let (first, args) = (tokens[0].as_str(), &tokens[1..]);
        if let Some(cmd) = find_command(first) {
            let key = |text: &str| Input::from_name(text).ok_or_else(|| format!("unknown key \"{text}\": see help for the key names"));
            return Ok(match (cmd.does, args) {
                (Does::Bind, [k]) => Line::ShowBind(key(k)?),
                (Does::Bind, [k, target]) => Line::Bind(key(k)?, self.parse_target(t, target)?),
                (Does::Bind, [_, _, _, ..]) => return Err("too many arguments: put the command in quotes, as in bind K \"toggle r_sky\"".to_string()),
                (Does::Unbind, [k]) => Line::Unbind(key(k)?),
                (Does::BindDefaults, []) => Line::BindDefaults,
                (Does::BindList, []) => Line::Run(Target::BindList),
                (Does::CvarList, []) => Line::Run(Target::CvarList),
                (Does::Help, []) => Line::Run(Target::Help),
                (Does::Help, [name]) => Line::HelpOn(name),
                (Does::Toggle, [name]) => {
                    let id = self.cvars.find(name).ok_or_else(|| format!("unknown cvar \"{name}\""))?;
                    self.cvars.check_toggle(id)?;
                    Line::Run(Target::Toggle(id))
                }
                (Does::Client(which), []) => Line::Run(Target::Client(which)),
                _ => return Err(format!("usage: {}", cmd.usage)),
            });
        }
        if let Some(id) = self.cvars.find(first) {
            return match args {
                [] => Ok(Line::Run(Target::Query(id))),
                [value] => Ok(Line::Run(Target::Set(id, self.cvars.parse(id, t, value)?))),
                _ => Err(format!("usage: {} [VALUE]", self.cvars.get(id).name)),
            };
        }
        match Action::from_name(first) {
            Some(a) if args.is_empty() => Ok(Line::Run(Target::Hold(a))),
            Some(a) => Err(format!("{} takes no arguments", a.name())),
            None => Err(format!("unknown command \"{first}\"")),
        }
    }

    // A key can run any line except one that changes the bindings
    fn parse_target(&self, t: &T, text: &str) -> Result<Target, String> {
        let tokens = tokenize(text)?;
        if tokens.is_empty() {
            return Err("the target is empty".to_string());
        }
        match self.parse(t, &tokens)? {
            Line::Run(target) => Ok(target),
            _ => Err(format!("\"{}\" cannot be bound to a key", tokens[0])),
        }
    }

    fn perform(&mut self, t: &mut T, line: Line, out: &mut Vec<String>) -> Result<Option<ClientCommand>, String> {
        match line {
            Line::Run(target) => return self.run_target(t, target, out),
            Line::Bind(input, target) => {
                self.binds.set(input, target)?;
                // A held key's old action ends now. The new binding starts on the next press.
                self.holds.release(input);
            }
            Line::ShowBind(input) => out.push(match self.binds.get(input) {
                Some(target) => self.bind_line(input, target),
                None => format!("{} is not bound", input.name()),
            }),
            Line::Unbind(input) => {
                if !self.binds.remove(input)? {
                    out.push(format!("{} is not bound", input.name()));
                }
                self.holds.release(input);
            }
            Line::BindDefaults => self.install_defaults(t, out),
            Line::HelpOn(name) => self.help_on(t, name, out)?,
        }
        Ok(None)
    }

    fn run_target(&self, t: &mut T, target: Target, out: &mut Vec<String>) -> Result<Option<ClientCommand>, String> {
        match target {
            Target::Hold(a) => out.push(format!("{} is held while a key is down, so it needs a key: bind UPARROW {}", a.name(), a.name())),
            Target::Client(which) => return Ok(Some(which)),
            Target::Toggle(id) => self.cvars.toggle(id, t, out)?,
            Target::Set(id, value) => self.cvars.set(id, t, value, out)?,
            Target::Query(id) => out.push(self.cvars.query(id, t)),
            Target::BindList => out.extend(self.binds.iter().map(|(i, tg)| self.bind_line(i, tg))),
            Target::CvarList => self.cvar_lines(t, "", out),
            Target::Help => self.help(t, out),
        }
        Ok(None)
    }

    fn cvar_lines(&self, t: &mut T, indent: &str, out: &mut Vec<String>) {
        for c in self.cvars.iter() {
            let saved = if c.archived { " (saved)" } else { "" };
            out.push(format!("{indent}{} \"{}\"{saved} - {}", c.name, c.current(t), c.description));
        }
    }

    fn help(&self, t: &mut T, out: &mut Vec<String>) {
        out.push("Commands:".to_string());
        out.extend(COMMANDS.iter().map(|c| format!("  {} - {}", c.usage, c.about)));
        out.push("Held actions, as in bind UPARROW +forward:".to_string());
        out.push(Action::ALL.iter().fold(String::from(" "), |line, a| line + " " + a.name()));
        out.push("Keys, in any case:".to_string());
        out.extend(Input::ALL.chunks(12).map(|keys| keys.iter().fold(String::from(" "), |line, i| line + " " + i.name())));
        out.push("Settings: NAME shows one, NAME VALUE changes it.".to_string());
        self.cvar_lines(t, "  ", out);
    }

    fn help_on(&self, t: &mut T, name: &str, out: &mut Vec<String>) -> Result<(), String> {
        if let Some(c) = find_command(name) {
            out.push(format!("{} - {}", c.usage, c.about));
        } else if let Some(a) = Action::from_name(name) {
            out.push(format!("{} - held while its key is down. Use bind KEY {}", a.name(), a.name()));
        } else if let Some(id) = self.cvars.find(name) {
            let c = self.cvars.get(id);
            let saved = if c.archived { ", saved" } else { "" };
            let now = c.current(t);
            out.push(format!("{} [VALUE] - {}", c.name, c.description));
            out.push(format!("  now \"{now}\", default \"{}\", accepts {}{saved}", c.default(), c.accepts(t)));
        } else if let Some(i) = Input::from_name(name) {
            let bound = self.binds.get(i).map_or_else(|| "nothing".to_string(), |tg| quote(&self.target_text(tg)));
            out.push(format!("{} is a key, bound to {bound}", i.name()));
        } else {
            return Err(format!("no help for \"{name}\""));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Game {
        textured: bool,
        sky: bool,
        lagmeter: bool,
        portals: bool,
        spritemode: usize,
        rooms: bool,
        collisions: bool,
        hitboxes: bool,
        blink: bool,
        sensitivity: f32,
        levels: usize,
        planlevel: usize,
        rooms_cleared: u32,
    }

    fn flag(c: &mut Console<Game>, name: &'static str, get: fn(&mut Game) -> &mut bool) {
        c.add_cvar(Cvar::bool(name, "a debug toggle", false, get));
    }

    fn console() -> (Console<Game>, Game) {
        let mut c = Console::default();
        flag(&mut c, "r_textured", |g| &mut g.textured);
        flag(&mut c, "r_sky", |g| &mut g.sky);
        flag(&mut c, "cl_lagmeter", |g| &mut g.lagmeter);
        flag(&mut c, "r_portals", |g| &mut g.portals);
        c.add_cvar(Cvar::int("r_spritemode", "how sprites draw", 0, |_| 3, |g: &mut Game| &mut g.spritemode).on_change(|g| Some(format!("sprite mode {}", g.spritemode))));
        c.add_cvar(Cvar::bool("r_rooms", "room debug", false, |g: &mut Game| &mut g.rooms).on_change(|g| {
            g.rooms_cleared += 1;
            None
        }));
        flag(&mut c, "r_collisions", |g| &mut g.collisions);
        flag(&mut c, "r_hitboxes", |g| &mut g.hitboxes);
        flag(&mut c, "r_blink", |g| &mut g.blink);
        c.add_cvar(Cvar::float("sensitivity", "degrees per cursor unit", 0.1, (0.0, 10.0), true, |g: &mut Game| &mut g.sensitivity).archived());
        c.add_cvar(Cvar::int("r_planlevel", "the planning level", 0, |g: &Game| g.levels, |g: &mut Game| &mut g.planlevel));
        let mut g = Game { sensitivity: 0.1, ..Game::default() };
        let mut out = Vec::new();
        c.install_defaults(&mut g, &mut out);
        assert!(out.is_empty(), "{out:?}");
        (c, g)
    }

    fn run(c: &mut Console<Game>, g: &mut Game, line: &str) -> (Vec<String>, Option<ClientCommand>) {
        let mut out = Vec::new();
        let client = c.run(g, line, &mut out);
        (out, client)
    }

    fn say(c: &mut Console<Game>, g: &mut Game, line: &str) -> String {
        run(c, g, line).0.join("\n")
    }

    fn press(c: &mut Console<Game>, g: &mut Game, input: Input) -> Option<ClientCommand> {
        c.press(g, input, &mut Vec::new())
    }

    fn load(c: &mut Console<Game>, g: &mut Game, text: &str, file_name: &str) -> Vec<String> {
        let mut out = Vec::new();
        c.load(g, text, file_name, &mut out);
        out
    }

    fn bound(c: &Console<Game>, key: Input) -> Option<String> {
        c.bindings().get(key).map(|t| c.target_text(t))
    }

    #[test]
    fn every_default_binding_validates() {
        let (c, _) = console();
        assert_eq!(c.bindings().iter().count(), DEFAULT_BINDS.len());
        assert_eq!(bound(&c, Input::W).as_deref(), Some("+forward"));
        assert_eq!(bound(&c, Input::K).as_deref(), Some("toggle r_sky"));
        assert_eq!(bound(&c, Input::F3).as_deref(), Some("restart"));
    }

    #[test]
    fn names_ignore_case_and_print_canonical() {
        let (mut c, mut g) = console();
        assert!(run(&mut c, &mut g, "bind uparrow +FORWARD").0.is_empty());
        assert_eq!(bound(&c, Input::UpArrow).as_deref(), Some("+forward"));
        run(&mut c, &mut g, "BIND f9 \"TOGGLE R_SKY\"");
        assert_eq!(bound(&c, Input::F9).as_deref(), Some("toggle r_sky"));
        run(&mut c, &mut g, "SENSITIVITY 0.5");
        assert_eq!(g.sensitivity, 0.5);
        run(&mut c, &mut g, "bind f8 \"sensitivity 0.25\"");
        assert_eq!(bound(&c, Input::F8).as_deref(), Some("sensitivity 0.25"));
        assert_eq!(run(&mut c, &mut g, "MARK").1, Some(ClientCommand::Mark));
    }

    #[test]
    fn bind_shows_and_unbind_removes() {
        let (mut c, mut g) = console();
        assert_eq!(say(&mut c, &mut g, "bind w"), "bind W +forward");
        assert_eq!(say(&mut c, &mut g, "bind K"), "bind K \"toggle r_sky\"");
        assert_eq!(say(&mut c, &mut g, "bind F9"), "F9 is not bound");
        assert!(run(&mut c, &mut g, "unbind w").0.is_empty());
        assert_eq!(bound(&c, Input::W), None);
        assert_eq!(say(&mut c, &mut g, "unbind w"), "W is not bound");
    }

    #[test]
    fn bindlist_is_stable_and_binddefaults_leaves_cvars() {
        let (mut c, mut g) = console();
        let first = run(&mut c, &mut g, "bindlist").0;
        assert_eq!(first.len(), DEFAULT_BINDS.len());
        assert_eq!(first[0], "bind A +moveleft");
        assert_eq!(first, run(&mut c, &mut g, "bindlist").0);
        run(&mut c, &mut g, "unbind w");
        run(&mut c, &mut g, "bind F9 use");
        run(&mut c, &mut g, "sensitivity 2");
        run(&mut c, &mut g, "r_sky 1");
        assert!(run(&mut c, &mut g, "binddefaults").0.is_empty());
        assert_eq!(run(&mut c, &mut g, "bindlist").0, first);
        assert_eq!(g.sensitivity, 2.0);
        assert!(g.sky);
    }

    #[test]
    fn help_and_cvarlist() {
        let (mut c, mut g) = console();
        let all = say(&mut c, &mut g, "help");
        for word in ["bind KEY [TARGET]", "+forward", "UPARROW", "sensitivity", "writeconfig"] {
            assert!(all.contains(word), "{word}");
        }
        assert!(say(&mut c, &mut g, "help bind").contains("bind KEY"));
        assert!(say(&mut c, &mut g, "help +attack").contains("held"));
        assert!(say(&mut c, &mut g, "help sensitivity").contains("degrees per cursor unit"));
        assert!(say(&mut c, &mut g, "help w").contains("+forward"));
        assert!(say(&mut c, &mut g, "help nonsense").contains("no help"));
        let list = run(&mut c, &mut g, "cvarlist").0;
        assert_eq!(list.len(), 11);
        assert!(list.iter().any(|l| l.starts_with("sensitivity \"0.1\" (saved)")));
    }

    #[test]
    fn query_and_set_cvars() {
        let (mut c, mut g) = console();
        let q = say(&mut c, &mut g, "sensitivity");
        assert!(q.contains("\"0.1\"") && q.contains("default") && q.contains("degrees"));
        run(&mut c, &mut g, "sensitivity 0.25");
        assert_eq!(g.sensitivity, 0.25);
        run(&mut c, &mut g, "r_rooms 1");
        assert_eq!(g.rooms_cleared, 1);
    }

    #[test]
    fn toggle_flips_and_wraps() {
        let (mut c, mut g) = console();
        run(&mut c, &mut g, "toggle r_sky");
        assert!(g.sky);
        run(&mut c, &mut g, "toggle r_sky");
        assert!(!g.sky);
        for expect in [1, 2, 0] {
            let said = say(&mut c, &mut g, "toggle r_spritemode");
            assert_eq!(g.spritemode, expect);
            assert_eq!(said, format!("sprite mode {expect}"));
        }
        assert!(say(&mut c, &mut g, "toggle sensitivity").contains("cannot be toggled"));
        assert_eq!(g.sensitivity, 0.1);
    }

    #[test]
    fn int_with_no_choices_refuses() {
        let (mut c, mut g) = console();
        assert!(say(&mut c, &mut g, "r_planlevel 0").contains("nothing"));
        assert!(say(&mut c, &mut g, "toggle r_planlevel").contains("nothing"));
        g.levels = 2;
        run(&mut c, &mut g, "toggle r_planlevel");
        run(&mut c, &mut g, "toggle r_planlevel");
        assert_eq!(g.planlevel, 0);
        assert!(run(&mut c, &mut g, "bind F9 \"toggle r_planlevel\"").0.is_empty());
        // The bound value was valid when bound, but not anymore
        run(&mut c, &mut g, "bind F10 \"r_planlevel 1\"");
        g.levels = 1;
        let mut out = Vec::new();
        c.press(&mut g, Input::F10, &mut out);
        assert_eq!(g.planlevel, 0);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn a_binding_to_a_planning_level_loads_on_a_map_without_it() {
        let (mut c, mut g) = console();
        assert!(load(&mut c, &mut g, "bind F10 \"r_planlevel 1\"\n", "config.cfg").is_empty());
        assert!(c.config(&mut g).contains("bind F10 \"r_planlevel 1\""));
        let mut out = Vec::new();
        c.press(&mut g, Input::F10, &mut out);
        assert!(out[0].contains("cannot be"), "{out:?}");
        // On a map with two levels the same key works
        g.levels = 2;
        c.release(Input::F10);
        c.press(&mut g, Input::F10, &mut out);
        assert_eq!(g.planlevel, 1);
    }

    #[test]
    fn bad_input_changes_nothing() {
        let (mut c, mut g) = console();
        let before = run(&mut c, &mut g, "bindlist").0;
        let cases = [
            "bind",
            "bind W +forward extra",
            "bind F9 toggle r_sky",
            "bind NOSUCHKEY use",
            "bind F9 nosuchcommand",
            "bind F9 \"toggle nosuchcvar\"",
            "bind F9 \"toggle sensitivity\"",
            "bind F9 \"toggle\"",
            "bind F9 \"use now\"",
            "bind F9 \"sensitivity NaN\"",
            "bind F9 \"sensitivity 20\"",
            "bind F9 \"bind F10 use\"",
            "bind F9 \"unbind W\"",
            "bind F9 \"binddefaults\"",
            "bind F9 \"help bind\"",
            "bind F9 \"+forward 1\"",
            "bind F9 \"\"",
            "bind F9 \"unterminated",
            "bind ESCAPE use",
            "bind GRAVE +forward",
            "unbind ESCAPE",
            "unbind GRAVE",
            "unbind",
            "unbind NOSUCHKEY",
            "bind MWHEELUP +attack",
            "bind MWHEELDOWN +forward",
            "sensitivity NaN",
            "sensitivity inf",
            "sensitivity -inf",
            "sensitivity 1e999",
            "sensitivity 0",
            "sensitivity 11",
            "sensitivity 1 2",
            "r_sky maybe",
            "r_spritemode 3",
            "toggle",
            "toggle r_sky r_sky",
            "toggle nosuch",
            "use now",
            "help a b",
            "bindlist x",
            "nosuchcommand",
            "\"unterminated",
        ];
        for case in cases {
            let (out, client) = run(&mut c, &mut g, case);
            assert!(client.is_none() && !out.is_empty(), "{case}");
        }
        assert_eq!(run(&mut c, &mut g, "bindlist").0, before);
        assert_eq!(g.sensitivity, 0.1);
        assert!(!g.sky && g.spritemode == 0 && !g.rooms);
        assert_eq!(g.rooms_cleared, 0);
    }

    #[test]
    fn wheel_takes_commands() {
        let (mut c, mut g) = console();
        assert!(run(&mut c, &mut g, "bind MWHEELUP \"toggle r_sky\"").0.is_empty());
        press(&mut c, &mut g, Input::WheelUp);
        assert!(g.sky);
    }

    #[test]
    fn two_keys_hold_one_action() {
        let (mut c, mut g) = console();
        run(&mut c, &mut g, "bind UPARROW +forward");
        press(&mut c, &mut g, Input::W);
        press(&mut c, &mut g, Input::UpArrow);
        assert!(c.down(Action::Forward));
        c.release(Input::W);
        assert!(c.down(Action::Forward));
        c.release(Input::UpArrow);
        assert!(!c.down(Action::Forward));
    }

    #[test]
    fn rebinding_a_held_key_ends_its_hold() {
        let (mut c, mut g) = console();
        run(&mut c, &mut g, "bind UPARROW +forward");
        press(&mut c, &mut g, Input::W);
        press(&mut c, &mut g, Input::UpArrow);
        run(&mut c, &mut g, "bind W +back");
        // Rebinding ended W's hold. Only the arrow still holds forward.
        assert!(c.down(Action::Forward));
        c.release(Input::UpArrow);
        assert!(!c.down(Action::Forward));
        // Releasing W does nothing now. The next press uses the new binding.
        c.release(Input::W);
        assert!(!c.down(Action::Back));
        press(&mut c, &mut g, Input::W);
        assert!(c.down(Action::Back));
        run(&mut c, &mut g, "unbind W");
        assert!(!c.down(Action::Back));
    }

    #[test]
    fn other_keys_survive_a_rebind() {
        let (mut c, mut g) = console();
        run(&mut c, &mut g, "bind UPARROW +forward");
        press(&mut c, &mut g, Input::W);
        press(&mut c, &mut g, Input::UpArrow);
        run(&mut c, &mut g, "unbind W");
        assert!(c.down(Action::Forward));
        run(&mut c, &mut g, "unbind UPARROW");
        assert!(!c.down(Action::Forward));
    }

    #[test]
    fn pressing_a_command_runs_it() {
        let (mut c, mut g) = console();
        assert_eq!(press(&mut c, &mut g, Input::R), Some(ClientCommand::Reload));
        press(&mut c, &mut g, Input::K);
        assert!(g.sky);
        run(&mut c, &mut g, "bind F8 \"sensitivity 0.15\"");
        press(&mut c, &mut g, Input::F8);
        assert_eq!(g.sensitivity, 0.15);
        let mut out = Vec::new();
        assert_eq!(c.press(&mut g, Input::F9, &mut out), None);
        assert!(out.is_empty());
    }

    #[test]
    fn a_key_acts_on_a_fresh_press_only() {
        let (mut c, mut g) = console();
        press(&mut c, &mut g, Input::K);
        press(&mut c, &mut g, Input::K);
        assert!(g.sky);
        c.release(Input::K);
        press(&mut c, &mut g, Input::K);
        assert!(!g.sky);
        // W was rebound while held, so the new binding waits for a fresh press
        press(&mut c, &mut g, Input::W);
        run(&mut c, &mut g, "bind W +back");
        press(&mut c, &mut g, Input::W);
        assert!(!c.down(Action::Back));
        c.release(Input::W);
        press(&mut c, &mut g, Input::W);
        assert!(c.down(Action::Back));
        // A wheel has no release, so each step counts
        run(&mut c, &mut g, "bind MWHEELUP \"toggle r_sky\"");
        press(&mut c, &mut g, Input::WheelUp);
        press(&mut c, &mut g, Input::WheelUp);
        assert!(!g.sky);
    }

    #[test]
    fn let_go_needs_a_fresh_press() {
        let (mut c, mut g) = console();
        press(&mut c, &mut g, Input::W);
        c.script(Action::Attack, true);
        c.let_go();
        assert!(!c.down(Action::Forward) && c.down(Action::Attack));
        // Even if the release never arrives, the next press counts
        press(&mut c, &mut g, Input::W);
        assert!(c.down(Action::Forward));
    }

    #[test]
    fn load_skips_a_byte_order_mark() {
        let (mut c, mut g) = console();
        assert!(load(&mut c, &mut g, "\u{feff}sensitivity 0.3\n", "config.cfg").is_empty());
        assert_eq!(g.sensitivity, 0.3);
    }

    #[test]
    fn bare_held_action_needs_a_key() {
        let (mut c, mut g) = console();
        let (out, client) = run(&mut c, &mut g, "+forward");
        let said = out.join("\n");
        assert!(said.contains("needs a key") && said.contains("bind UPARROW +forward"));
        assert!(!c.down(Action::Forward));
        assert!(client.is_none());
    }

    #[test]
    fn client_commands_come_back() {
        let (mut c, mut g) = console();
        assert_eq!(run(&mut c, &mut g, "restart"), (vec![], Some(ClientCommand::Restart)));
        assert_eq!(run(&mut c, &mut g, "writeconfig").1, Some(ClientCommand::WriteConfig));
        assert!(run(&mut c, &mut g, "restart now").1.is_none());
    }

    #[test]
    fn load_applies_bindings_and_values() {
        let (mut c, mut g) = console();
        let errors = load(&mut c, &mut g, "// my config\nunbind W\nbind UPARROW +forward\nsensitivity 0.3\n\nbind F9 \"toggle r_sky\"\nbinddefaults\nbind X use\n", "config.cfg");
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(g.sensitivity, 0.3);
        assert_eq!(bound(&c, Input::W).as_deref(), Some("+forward"));
        assert_eq!(bound(&c, Input::X).as_deref(), Some("use"));
        assert_eq!(bound(&c, Input::F9), None);
    }

    #[test]
    fn load_refuses_interactive_commands() {
        let (mut c, mut g) = console();
        let errors = load(&mut c, &mut g, "sensitivity 0.2\nwriteconfig\nrestart\nhelp\ntoggle r_sky\nsensitivity\nuse\nbind W\n+forward\nfoo\n", "config.cfg");
        assert_eq!(errors.len(), 9, "{errors:?}");
        assert!(errors[0].starts_with("config.cfg:2: ") && errors[0].contains("writeconfig"));
        assert!(errors[1].starts_with("config.cfg:3: ") && errors[1].contains("restart"));
        assert_eq!(errors[8], "config.cfg:10: unknown command \"foo\"");
        assert_eq!(g.sensitivity, 0.2);
        assert!(!g.sky);
    }

    #[test]
    fn a_bad_line_does_not_stop_the_others() {
        let (mut c, mut g) = console();
        let errors = load(&mut c, &mut g, "bind F9 use\nbind F10 nosuchcommand\nbind F11 reload\n", "c.cfg");
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with("c.cfg:2: "));
        assert_eq!(bound(&c, Input::F9).as_deref(), Some("use"));
        assert_eq!(bound(&c, Input::F11).as_deref(), Some("reload"));
        let errors = load(&mut c, &mut g, "bind F9 \"oops\nsensitivity NaN\nbind F8 use\n", "c.cfg");
        assert_eq!(errors.len(), 2);
        assert_eq!(bound(&c, Input::F8).as_deref(), Some("use"));
    }

    #[test]
    #[should_panic]
    fn cvar_clashing_with_a_command_is_a_bug() {
        let (mut c, _) = console();
        c.add_cvar(Cvar::bool("restart", "clash", false, |g: &mut Game| &mut g.blink));
    }

    #[test]
    fn a_config_holds_only_the_changes_and_loads_back() {
        let (mut c, mut g) = console();
        assert_eq!(c.config(&mut g), CONFIG_HEADER);
        run(&mut c, &mut g, "bind UPARROW +forward");
        run(&mut c, &mut g, "unbind R");
        run(&mut c, &mut g, "bind K \"sensitivity 0.25\"");
        run(&mut c, &mut g, "bind W +forward");
        run(&mut c, &mut g, "sensitivity 0.2");
        // Only saved settings are written
        run(&mut c, &mut g, "r_sky 1");
        let text = c.config(&mut g);
        assert_eq!(text, format!("{CONFIG_HEADER}bind K \"sensitivity 0.25\"\nunbind R\nbind UPARROW +forward\nsensitivity 0.2\n"));
        let (mut d, mut h) = console();
        assert!(load(&mut d, &mut h, &text, "config.cfg").is_empty());
        assert_eq!(run(&mut d, &mut h, "bindlist").0, run(&mut c, &mut g, "bindlist").0);
        assert_eq!(h.sensitivity, 0.2);
        assert_eq!(d.config(&mut h), text);
        run(&mut c, &mut g, "binddefaults");
        assert_eq!(c.config(&mut g), format!("{CONFIG_HEADER}sensitivity 0.2\n"));
    }

    #[test]
    fn saved_lines_load_back() {
        let (mut c, mut g) = console();
        run(&mut c, &mut g, "bind F9 \"sensitivity 0.25\"");
        run(&mut c, &mut g, "bind F10 sensitivity");
        let lines = run(&mut c, &mut g, "bindlist").0;
        let (mut d, mut h) = console();
        run(&mut d, &mut h, "unbind W");
        run(&mut d, &mut h, "binddefaults");
        assert!(load(&mut d, &mut h, &lines.join("\n"), "x").is_empty());
        assert_eq!(run(&mut d, &mut h, "bindlist").0, lines);
    }
}
