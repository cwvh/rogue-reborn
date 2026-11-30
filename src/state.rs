use std::time::Instant;
use rogue_reborn::console::Console;
use rogue_reborn::cvar::Cvar;
use crate::args::Args;
use crate::SPRITE_MODES;

// Settings that keys and console commands change, and requests such as a dump or a restart
pub struct Toggles {
    pub textured: bool,
    pub sky: bool,
    pub first_person: bool,
    pub third_person: bool,
    // How many planning levels the level has, and which one is shown
    pub planning_levels: usize,
    pub planning_level_index: usize,
    pub lag_meter: bool,
    pub show_portals: bool,
    pub show_collisions: bool,
    pub sprite_mode: usize,
    pub room_debug: bool,
    pub last_rooms: Vec<String>,
    pub dump_requested: bool,
    // F4: a dump of every frame for CLIP_SECONDS, in debug/clip-<time>/: when it started, the folder, the frames so far
    pub clip: Option<(std::time::Instant, String, u32)>,
    // F3 closes the window and starts the viewer again with the same options
    pub reload: bool,
    pub blink_enabled: bool,
    pub show_hitboxes: bool,
    // Where the third-person view sits round the player: with --cinematic, Shift and the mouse
    // move it, and it stays put when Shift is let go
    pub orbit: (f32, f32),
    // Mouse look, in degrees per cursor unit
    pub sensitivity: f32,
}

impl Toggles {
    pub fn new(args: &Args, planning_levels: usize) -> Toggles {
        Toggles {
            textured: args.textured,
            sky: !args.no_sky,
            first_person: args.first_person,
            third_person: args.third_person,
            planning_levels,
            planning_level_index: 0,
            lag_meter: args.lag_meter,
            show_portals: args.portals,
            show_collisions: args.collisions,
            sprite_mode: args.sprite_mode as usize % SPRITE_MODES.len(),
            room_debug: args.rooms,
            last_rooms: Vec::new(),
            dump_requested: args.dump,
            clip: None,
            reload: false,
            blink_enabled: !args.no_blink,
            show_hitboxes: false,
            orbit: (args.view_orbit, 0.0),
            sensitivity: 0.1,
        }
    }
}

// Builds the console. It registers a cvar for each setting in Toggles and installs the
// default bindings.
pub fn console(toggles: &mut Toggles) -> Console<Toggles> {
    let mut c = Console::default();
    c.add_cvar(Cvar::bool("r_textured", "draw the textures, or only the wireframe", true, |t: &mut Toggles| &mut t.textured));
    c.add_cvar(Cvar::bool("r_sky", "draw the level's sky", true, |t: &mut Toggles| &mut t.sky));
    c.add_cvar(Cvar::bool("cl_lagmeter", "show the lag meter on a server", false, |t: &mut Toggles| &mut t.lag_meter));
    c.add_cvar(Cvar::bool("r_portals", "outline the portals between rooms", false, |t: &mut Toggles| &mut t.show_portals));
    c.add_cvar(Cvar::int("r_spritemode", "how the soft sprites are drawn", 0, |_| SPRITE_MODES.len(), |t: &mut Toggles| &mut t.sprite_mode)
        .on_change(|t| Some(format!("sprite mode {}: {}", t.sprite_mode, SPRITE_MODES[t.sprite_mode]))));
    c.add_cvar(Cvar::bool("r_rooms", "color each room and report the rooms the player is in", false, |t: &mut Toggles| &mut t.room_debug).on_change(|t| {
        t.last_rooms.clear();
        None
    }));
    c.add_cvar(Cvar::bool("r_collisions", "draw the collision geometry", false, |t: &mut Toggles| &mut t.show_collisions));
    c.add_cvar(Cvar::bool("r_hitboxes", "draw the characters' hitboxes", false, |t: &mut Toggles| &mut t.show_hitboxes));
    c.add_cvar(Cvar::bool("r_blink", "let the characters blink", true, |t: &mut Toggles| &mut t.blink_enabled));
    c.add_cvar(Cvar::int("r_planlevel", "the planning level shown", 0, |t| t.planning_levels, |t: &mut Toggles| &mut t.planning_level_index));
    c.add_cvar(Cvar::float("sensitivity", "mouse look, in degrees per cursor unit", 0.1, (0.0, 10.0), true, |t: &mut Toggles| &mut t.sensitivity).archived());
    let mut out = Vec::new();
    c.install_defaults(toggles, &mut out);
    assert!(out.is_empty(), "the default bindings failed: {out:?}");
    c
}

// The frame clock and the count of frames
pub struct Timing {
    pub start_time: Instant,
    pub last_step: Instant,
    // A scripted run, or a replay, takes one tick a frame instead of keeping time
    pub fixed_step: bool,
    // Time the sim has yet to run
    pub tick_budget: f32,
    pub frames_drawn: u32,
    // Frames timed, summed render ms and summed whole-frame ms
    pub bench: (u32, f64, f64),
}

impl Timing {
    // The frame clock starts before the level's tables and the sound load, and the game clock after
    pub fn new(fixed_step: bool, last_step: Instant) -> Timing {
        Timing { start_time: Instant::now(), last_step, fixed_step, tick_budget: 0.0, frames_drawn: 0, bench: (0, 0.0, 0.0) }
    }
}

// Keys pressed since the sim last ticked, which counts once
#[derive(Default)]
pub struct Pressed {
    pub use_key: bool,
    pub reload: bool,
    pub gun: bool,
    pub grenade: bool,
    pub culling: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rogue_reborn::binds::Input;

    #[test]
    fn the_default_bindings_reach_the_toggles() {
        let mut toggles = Toggles::new(&Args::default(), 0);
        let mut c = console(&mut toggles);
        let mut out = Vec::new();
        let sky = toggles.sky;
        c.press(&mut toggles, Input::K, &mut out);
        assert_eq!(toggles.sky, !sky);
        c.press(&mut toggles, Input::H, &mut out);
        assert_eq!(toggles.sprite_mode, 1);
        assert_eq!(out, ["sprite mode 1: writes depth"]);
        c.run(&mut toggles, "sensitivity 0.2", &mut out);
        assert_eq!(toggles.sensitivity, 0.2);
    }
}
