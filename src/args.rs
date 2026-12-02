//! Command-line options; mainly for repeatable headless screenshots.

use std::path::PathBuf;
use rogue_reborn::binds::Input;
use rogue_reborn::impact::Surface;

// Command-line options; mainly for repeatable headless screenshots
#[derive(Default)]
pub struct Args {
    /// A level by name, such as rm11 or citystreet_large, found under data/map
    pub level: Option<String>,
    pub list_levels: bool,
    /// Join the server at this address (host:port) instead of playing alone
    pub connect: Option<String>,
    /// The side to ask for, in a team game
    pub side: Option<rogue_reborn::sim::Side>,
    /// The name to ask for, joining a game; the server makes one up without it
    pub name: Option<String>,
    /// Start a server for a Team Survival game and join it as the host: on --level (or --map,
    /// or --demo), on this port, with these settings to begin with
    pub host: bool,
    pub port: Option<u16>,
    pub round_time: Option<String>,
    pub base_pair: Option<String>,
    pub no_friendly_fire: bool,
    pub max_players: Option<String>,
    /// Make the connection to the server worse, to see how the game copes: milliseconds each
    /// way, milliseconds of jitter, and the share of datagrams lost (0 to 1)
    pub sim_latency: f64,
    pub sim_jitter: f64,
    pub sim_loss: f32,
    /// Record the game to this file, to play back with --play. On a server, what the player saw
    /// (see net::record), which `rrsrv --check` plays back; M marks a moment in it.
    pub record: Option<PathBuf>,
    /// Play back a recorded game, which starts as it did when recorded
    pub play: Option<PathBuf>,
    /// The built-in box room instead of a level from the game
    pub demo: bool,
    /// Characters standing in the demo room (0 to 8, default 8), or the most a level places
    /// at its spawn points. Not counting you. Mission terrorists are not capped.
    pub npcs: Option<usize>,
    pub map: Option<PathBuf>,
    pub screenshot: Option<PathBuf>,
    pub pos: Option<[f32; 3]>,
    pub yaw: Option<f32>,
    pub pitch: Option<f32>,
    pub textured: bool,
    pub no_sky: bool,
    pub portals: bool,
    /// Draw everything at full brightness, as before the level's light files were read
    pub flat_light: bool,
    /// Brightens the 3D world: each color is raised to 1/gamma (1 changes nothing)
    pub gamma: f32,
    /// Color each room's geometry and report the rooms the player is in
    pub rooms: bool,
    /// Write the F2 debug dump on the first frame and exit
    pub dump: bool,
    /// Draw every room instead of only the ones visible through portals
    pub no_cull: bool,
    /// Draw each room once for each path of portals it is seen through, cut at each portal
    /// and masked to its opening (the drawing before the rectangles), instead of whole
    /// within the screen rectangle of its portals as the original engine does
    pub portal_paths: bool,
    /// Draw the faces turned away from the camera too. By default they are left out (but
    /// for two-sided materials), as the original engine does.
    pub no_cull_backs: bool,
    /// Start with every door this far open (0 shut, 1 open)
    pub doors_open: Option<f32>,
    /// Rooms to leave out of the drawing, to find which one a stray surface belongs to
    pub hide_rooms: Vec<u32>,
    pub collisions: bool,
    /// How the level's soft sprites (shadows, light pools) are drawn: 0 as shipped, see `SPRITE_MODES`
    pub sprite_mode: u8,
    pub first_person: bool,
    /// Take no harm from anything, and don't flinch
    pub god: bool,
    /// For taking screenshots: Shift orbits the third-person view, and pictures leave out the debug text
    pub cinematic: bool,
    pub info: bool,
    pub spawn_zone: Option<String>,
    pub seed: Option<u64>,
    /// Which of the mission's difficulty files says where its terrorists are
    pub difficulty: rogue_reborn::mission::Difficulty,
    pub model: Option<PathBuf>,
    pub no_models: bool,
    pub no_sound: bool,
    /// Grenades each player starts with when playing alone (a server or a replay says for itself)
    pub grenades: Option<u32>,
    /// Master volume, 0.0..=1.0
    pub volume: Option<f32>,
    pub actor: Option<String>,
    pub model_yaw: Option<f32>,
    pub no_blink: bool,
    pub eyes_closed: bool,
    pub anim: Option<String>,
    pub anim_fps: Option<f32>,
    /// Frame rate cap (also turns vsync off)
    pub max_fps: Option<f32>,
    pub anim_frame: Option<f32>,
    // Mission spawn point to use, counting from 1
    pub spawn: Option<usize>,
    pub speed_scale: Option<f32>,
    // Multiplies the playback rate of the movement animations (default 1.5)
    pub anim_scale: Option<f32>,
    // Overrides for the player's movement set: slot=motion (walk, run, back, left, right, walk_left, walk_right, idle, fire, reload, reload_empty, throw, turn, crouch_down, stand_up, and crouch_ before idle, walk, run, back, left, right, reload, reload_empty, turn)
    pub player_anims: Vec<(String, String)>,
    pub third_person: bool,
    // Moves the weapon in the hand, in the weapon model's axes (x right, -y forward, z up)
    pub weapon_offset: Option<[f32; 3]>,
    /// Draw the weapon in front of the camera in first person (the original game had no such view)
    pub viewmodel: bool,
    /// Start with the lag meter shown (L toggles it while connected)
    pub lag_meter: bool,
    /// Bullet holes drawn for the surface hit, with splinters, sparks and dust, instead of the game sprites
    pub realistic_decals: bool,
    /// Treat every wall as this surface (wood, metal, concrete, earth, soft), to preview bullet holes
    pub decal_surface: Option<Surface>,
    /// Where the held weapon sits in the view, in gun lengths: right, up, forward
    pub viewmodel_offset: Option<[f32; 3]>,
    pub view_orbit: f32,
    pub view_dist: Option<f32>,
    pub hold: Option<String>,
    // Hold W for this many frames and print the position trace
    pub walk: Option<u32>,
    // Keys to press and release on given frames (--keys)
    pub keys: Vec<(Input, u32, Option<u32>)>,
    // Text to type on given frames (--type FRAME:TEXT)
    pub typed: Vec<(u32, String)>,
    // Console lines to run at startup (--exec)
    pub exec: Vec<String>,
    // The config file to load and save in place of the usual one (--config)
    pub config: Option<PathBuf>,
    // Positions of the --exec, --keys and --type words. A restart drops them so they run only
    // once.
    pub once: Vec<usize>,
}

// Counts the words taken, so that --exec, --keys and --type can record their positions
struct Words<I> {
    words: I,
    taken: usize,
}

impl<I: Iterator<Item = String>> Iterator for Words<I> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        let word = self.words.next();
        self.taken += usize::from(word.is_some());
        word
    }
}

// Each item is KEY:FROM-TO or KEY:FROM. The key goes down on frame FROM and up on frame TO.
// Without TO it never goes up, which suits the wheel.
pub fn parse_keys(text: &str) -> Vec<(Input, u32, Option<u32>)> {
    let one = |item: &str| {
        let (key, frames) = item.split_once(':')?;
        let input = Input::from_name(key)?;
        Some(match frames.split_once('-') {
            Some((from, to)) => {
                let (from, to) = (from.parse().ok()?, to.parse().ok()?);
                if to < from {
                    return None;
                }
                (input, from, Some(to))
            }
            None => (input, frames.parse().ok()?, None),
        })
    };
    text.split(',').filter(|item| !item.is_empty()).filter_map(|item| {
        let key = one(item);
        if key.is_none() {
            eprintln!("--keys expects KEY:FROM-TO or KEY:FROM, not {item:?}");
        }
        key
    }).collect()
}

pub fn parse_gamma(value: Option<&str>) -> f32 {
    match value.and_then(|v| v.parse::<f32>().ok()).filter(|g| g.is_finite() && *g > 0.0) {
        Some(g) => g,
        None => {
            eprintln!("--gamma expects a number above 0, not {}; using 1.0", value.unwrap_or("nothing"));
            1.0
        }
    }
}

pub fn parse_args() -> Args {
    parse(std::env::args().skip(1))
}

fn parse(words: impl Iterator<Item = String>) -> Args {
    let mut args = Args { gamma: 1.0, first_person: true, textured: true, ..Args::default() };
    let mut it = Words { words, taken: 0 };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--map" => args.map = it.next().map(PathBuf::from),
            "--level" => args.level = it.next(),
            "--list-levels" => args.list_levels = true,
            "--connect" => args.connect = it.next(),
            "--side" => args.side = it.next().and_then(|s| rogue_reborn::sim::Side::named(&s)),
            "--name" => args.name = it.next(),
            "--host" => args.host = true,
            "--port" => args.port = it.next().and_then(|v| v.parse().ok()),
            "--round-time" => args.round_time = it.next(),
            "--base-pair" => args.base_pair = it.next(),
            "--no-friendly-fire" => args.no_friendly_fire = true,
            "--max-players" => args.max_players = it.next(),
            "--sim-latency" => args.sim_latency = it.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / 1000.0,
            "--sim-jitter" => args.sim_jitter = it.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / 1000.0,
            "--sim-loss" => args.sim_loss = it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) / 100.0,
            "--record" => args.record = it.next().map(PathBuf::from),
            "--play" => args.play = it.next().map(PathBuf::from),
            "--demo" => {
                args.demo = true;
                // The player is always the first of the demo room's spawn points
                args.spawn = Some(1);
            }
            "--npcs" => args.npcs = it.next().and_then(|v| v.parse().ok()),
            "--screenshot" => args.screenshot = it.next().map(PathBuf::from),
            "--pos" => {
                let v: Vec<f32> = it.next().unwrap_or_default()
                    .split(',').filter_map(|n| n.parse().ok()).collect();
                if v.len() == 3 {
                    args.pos = Some([v[0], v[1], v[2]]);
                } else {
                    eprintln!("--pos expects x,y,z");
                }
            }
            "--yaw" => args.yaw = it.next().and_then(|v| v.parse().ok()),
            "--pitch" => args.pitch = it.next().and_then(|v| v.parse().ok()),
            "--textured" => args.textured = true,
            "--wireframe" => args.textured = false,
            "--no-sky" => args.no_sky = true,
            "--portals" => args.portals = true,
            "--collisions" => args.collisions = true,
            "--sprite-mode" => args.sprite_mode = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--rooms" => args.rooms = true,
            "--dump" => args.dump = true,
            "--no-cull" => args.no_cull = true,
            "--portal-paths" => args.portal_paths = true,
            "--no-cull-backs" => args.no_cull_backs = true,
            "--doors-open" => args.doors_open = it.next().and_then(|v| v.parse().ok()),
            "--hide-rooms" => args.hide_rooms = it.next().map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect()).unwrap_or_default(),
            "--info" => args.info = true,
            "--spawn-zone" => args.spawn_zone = it.next(),
            "--model" => args.model = it.next().map(PathBuf::from),
            "--no-models" => args.no_models = true,
            "--no-sound" => args.no_sound = true,
            "--grenades" => args.grenades = it.next().and_then(|v| v.parse().ok()),
            "--volume" => args.volume = it.next().and_then(|v| v.parse().ok()),
            "--actor" => args.actor = it.next(),
            "--model-yaw" => args.model_yaw = it.next().and_then(|v| v.parse().ok()),
            "--no-blink" => args.no_blink = true,
            "--eyes-closed" => args.eyes_closed = true,
            "--anim" => args.anim = it.next(),
            "--max-fps" => args.max_fps = it.next().and_then(|v| v.parse().ok()).filter(|f: &f32| *f > 0.0),
            "--anim-fps" => args.anim_fps = it.next().and_then(|v| v.parse().ok()),
            "--third-person" => args.third_person = true,
            "--view-orbit" => args.view_orbit = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--view-dist" => args.view_dist = it.next().and_then(|v| v.parse().ok()),
            "--viewmodel" => args.viewmodel = true,
            "--lag-meter" => args.lag_meter = true,
            "--realistic-decals" => args.realistic_decals = true,
            "--decal-surface" => {
                args.decal_surface = match it.next().unwrap_or_default().to_ascii_lowercase().as_str() {
                    "wood" => Some(Surface::Wood),
                    "metal" => Some(Surface::Metal),
                    "concrete" => Some(Surface::Concrete),
                    "earth" => Some(Surface::Earth),
                    "soft" => Some(Surface::Soft),
                    other => {
                        eprintln!("--decal-surface expects wood, metal, concrete, earth or soft, not {other:?}");
                        None
                    }
                };
            }
            "--viewmodel-offset" => {
                let v: Vec<f32> = it.next().unwrap_or_default().split(',').filter_map(|n| n.parse().ok()).collect();
                if v.len() == 3 { args.viewmodel_offset = Some([v[0], v[1], v[2]]); } else { eprintln!("--viewmodel-offset expects right,up,forward"); }
            }
            "--weapon-offset" => {
                let v: Vec<f32> = it.next().unwrap_or_default().split(',').filter_map(|n| n.parse().ok()).collect();
                if v.len() == 3 { args.weapon_offset = Some([v[0], v[1], v[2]]); } else { eprintln!("--weapon-offset expects x,y,z"); }
            }
            "--hold" => args.hold = it.next(),
            "--player-anim" => {
                let v = it.next().unwrap_or_default();
                match v.split_once('=') {
                    Some((k, m)) => args.player_anims.push((k.to_string(), m.to_string())),
                    None => eprintln!("--player-anim expects slot=motion"),
                }
            }
            "--anim-scale" => args.anim_scale = it.next().and_then(|v| v.parse().ok()),
            "--speed-scale" => args.speed_scale = it.next().and_then(|v| v.parse().ok()),
            "--spawn" => args.spawn = it.next().and_then(|v| v.parse().ok()),
            "--anim-frame" => args.anim_frame = it.next().and_then(|v| v.parse().ok()),
            "--seed" => args.seed = it.next().and_then(|v| v.parse().ok()),
            "--difficulty" => match it.next().and_then(|v| rogue_reborn::mission::Difficulty::parse(&v)) {
                Some(d) => args.difficulty = d,
                None => eprintln!("--difficulty expects easy, medium or hard"),
            },
            "--gamma" => args.gamma = parse_gamma(it.next().as_deref()),
            "--flat-light" => args.flat_light = true,
            "--first-person" => args.first_person = true,
            "--free-fly" => args.first_person = false,
            "--god" => args.god = true,
            "--cinematic" => args.cinematic = true,
            "--walk" => args.walk = it.next().and_then(|v| v.parse().ok()),
            "--keys" => {
                let at = it.taken - 1;
                args.keys = parse_keys(&it.next().unwrap_or_default());
                args.once.extend(at..it.taken);
            }
            "--exec" => {
                let at = it.taken - 1;
                args.exec.extend(it.next());
                args.once.extend(at..it.taken);
            }
            // Without its file, the player's own config would be used in its place
            "--config" => match it.next() {
                Some(path) => args.config = Some(PathBuf::from(path)),
                None => {
                    eprintln!("--config expects a file");
                    std::process::exit(2);
                }
            },
            "--type" => {
                let at = it.taken - 1;
                let word = it.next().unwrap_or_default();
                match word.split_once(':').and_then(|(frame, text)| Some((frame.parse().ok()?, text.to_string()))) {
                    Some(typed) => args.typed.push(typed),
                    None => eprintln!("--type expects FRAME:TEXT, not {word:?}"),
                }
                args.once.extend(at..it.taken);
            }
            other => eprintln!("ignoring unknown argument: {other}"),
        }
    }
    // A walk needs the player's body, even with --free-fly
    if args.walk.is_some() {
        args.first_person = true;
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_gamma_falls_back_to_one() {
        for bad in [None, Some("0"), Some("-1"), Some("NaN"), Some("inf"), Some("abc")] {
            assert_eq!(parse_gamma(bad), 1.0, "{bad:?}");
        }
        assert_eq!(parse_gamma(Some("1.6")), 1.6);
        assert_eq!(parse_gamma(Some("5")), 5.0);
    }

    #[test]
    fn keys_by_frame() {
        assert_eq!(parse_keys("W:0-60,mouse1:10-20,MWHEELUP:5"), [(Input::W, 0, Some(60)), (Input::Mouse1, 10, Some(20)), (Input::WheelUp, 5, None)]);
        assert_eq!(parse_keys("NOSUCH:1,W:x,W,W:60-10,W:3"), [(Input::W, 3, None)]);
        assert!(parse_keys("").is_empty());
    }

    #[test]
    fn the_words_that_act_once_are_found_where_they_are_options() {
        let words = ["--name", "--exec", "--host", "--exec", "restart", "--keys", "F3:0", "--textured", "--type", "9:bind K \"toggle r_sky\""];
        let args = parse(words.iter().map(|w| w.to_string()));
        assert_eq!(args.name.as_deref(), Some("--exec"));
        assert!(args.host);
        assert_eq!(args.exec, ["restart"]);
        assert_eq!(args.typed, [(9, "bind K \"toggle r_sky\"".to_string())]);
        assert_eq!(args.once, [3, 4, 5, 6, 8, 9]);
    }
}
