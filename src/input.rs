use glfw::{CursorMode, WindowEvent};
use rogue_reborn::binds::{Action, Input};
use rogue_reborn::config::ConfigFile;
use rogue_reborn::console::{ClientCommand, Console, Target};
use rogue_reborn::net::client::Status;
use rogue_reborn::prompt::{self, Prompt};
use crate::args::Args;
use crate::camera::Camera;
use crate::capture::CLIP_SECONDS;
use crate::keys::{button_input, key_input};
use crate::opengl::*;
use crate::overlay::Overlay;
use crate::scene::Scene;
use crate::session::Session;
use crate::state::{Pressed, Timing, Toggles};
use crate::view::PlayerView;

// What the window events read besides the loop's structs
pub struct InputPass<'a> {
    pub args: &'a Args,
    pub base_speed: f32,
}

// The game state that keys and console commands change
pub struct Controls<'a> {
    pub console: &'a mut Console<Toggles>,
    pub prompt: &'a mut Prompt,
    pub config: &'a mut ConfigFile,
    pub toggles: &'a mut Toggles,
    pub pview: &'a mut PlayerView,
    pub pressed: &'a mut Pressed,
    pub session: &'a mut Session,
    pub window: &'a mut glfw::PWindow,
}

impl Controls<'_> {
    // A key or button went down or up during play. While watching a teammate, the fire and walk
    // keys switch to the next or previous teammate instead.
    pub fn key(&mut self, input: Input, down: bool) {
        if !down {
            self.console.release(input);
            return;
        }
        if self.pview.watch.watching() {
            match self.console.bindings().get(input) {
                Some(Target::Hold(Action::Attack)) => return self.pview.watch_next = true,
                Some(Target::Hold(Action::Walk)) => return self.pview.watch_previous = true,
                _ => {}
            }
        }
        let mut out = Vec::new();
        let client = self.console.press(self.toggles, input, &mut out);
        self.finish(out, client);
    }

    // Runs a console line, such as one from --exec
    pub fn run(&mut self, line: &str) {
        let mut out = Vec::new();
        let client = self.console.run(self.toggles, line, &mut out);
        self.finish(out, client);
    }

    // Carries out the command, then prints the output and also keeps it in the console
    fn finish(&mut self, mut out: Vec<String>, client: Option<ClientCommand>) {
        if let Some(command) = client {
            self.perform(command, &mut out);
        }
        for line in out {
            println!("{line}");
            self.prompt.print(line);
        }
    }

    fn perform(&mut self, command: ClientCommand, out: &mut Vec<String>) {
        let Controls { console, config, toggles, pview, pressed, session, window, .. } = self;
        match command {
            ClientCommand::ToggleCrouch => pview.crouch_wanted = !pview.crouch_wanted,
            ClientCommand::Use => pressed.use_key = true,
            ClientCommand::Reload => pressed.reload = true,
            ClientCommand::Gun => pressed.gun = true,
            ClientCommand::Grenade => pressed.grenade = true,
            ClientCommand::Cull => pressed.culling = true,
            // While watching a teammate, it switches between their eyes and a view from behind.
            // The player's own view setting stays as it was.
            ClientCommand::View if pview.watch.in_round() => pview.watch_mode |= pview.watch.watching(),
            ClientCommand::View => toggles.third_person = !toggles.third_person,
            // Switches between free-fly and the player's body. The body drops in where the view is.
            ClientCommand::FreeFly if session.playback.is_none() && session.net.is_none() => toggles.first_person = !toggles.first_person,
            ClientCommand::FreeFly => {}
            ClientCommand::Dump => toggles.dump_requested = true,
            ClientCommand::Restart => {
                toggles.reload = true;
                window.set_should_close(true);
            }
            ClientCommand::Clip if toggles.clip.is_none() => {
                let dir = format!("debug/clip-{}", crate::debug::stamp());
                out.push(format!("recording {CLIP_SECONDS} seconds to {dir}"));
                toggles.clip = Some((std::time::Instant::now(), dir, 0));
            }
            ClientCommand::Clip => {}
            ClientCommand::Mark => {
                if let Some(rec) = session.net_recorder.as_mut() {
                    let now = session.net_clock.elapsed().as_secs_f64();
                    rec.mark(now);
                    out.push(format!("marked this moment in the recording, {now:.1} s in"));
                }
            }
            ClientCommand::WriteConfig => config.save(console, toggles, out),
        }
    }
}

// A key, button, typed character or wheel turn, from the window or from --keys and --type
enum Event {
    Key(Input, glfw::Action),
    Char(char),
    Wheel(f32),
}

// Polls the window and acts on what it reports: focus, the lobby's gate, the keys, the mouse
pub fn poll_window(pass: InputPass, glfw: &mut glfw::Glfw, events: &glfw::GlfwReceiver<(f64, glfw::WindowEvent)>, overlay: &mut Overlay,
                   scene: &mut Scene, c: &mut Controls) {
    let InputPass { args, base_speed } = pass;
    glfw.poll_events();

    // Between rounds the lobby shows
    let showing = c.session.net.as_ref().is_some_and(|(client, _)| client.status == Status::Connected && client.round.phase.screen());
    if overlay.gate.show(showing) {
        hand_off(overlay, c);
        scene.casings.clear();
        scene.casing_pending.clear();
    }

    for (_, event) in glfw::flush_messages(events) {
        match event {
            WindowEvent::Focus(_) => hand_off(overlay, c),
            WindowEvent::Key(key, _, action, _) => {
                if let Some(input) = key_input(key) {
                    route(Event::Key(input, action), base_speed, overlay, c);
                }
            }
            WindowEvent::MouseButton(button, action, _) => route(Event::Key(button_input(button), action), base_speed, overlay, c),
            WindowEvent::Char(ch) => route(Event::Char(ch), base_speed, overlay, c),
            WindowEvent::Scroll(_, y) => route(Event::Wheel(y as f32), base_speed, overlay, c),
            WindowEvent::CursorPos(..) if overlay.gate.showing() || c.prompt.is_open() => {}
            WindowEvent::CursorPos(xpos, ypos) => {
                // A scripted run (--walk) or a replay is not steered by a real mouse
                if let (Some((last_x, last_y)), None, false) = (overlay.last_cursor_pos, args.walk, c.session.playback.is_some()) {
                    let dx = (xpos - last_x) as f32;
                    let dy = (ypos - last_y) as f32;
                    if args.cinematic && c.toggles.first_person && c.toggles.third_person && c.console.down(Action::Speed) {
                        c.toggles.orbit.0 -= dx * 0.2;
                        c.toggles.orbit.1 = (c.toggles.orbit.1 - dy * 0.1).clamp(-60.0, 60.0);
                    } else {
                        look(&mut c.pview.camera, dx, dy, c.toggles.sensitivity);
                    }
                }
                overlay.last_cursor_pos = Some((xpos, ypos));
            }
            WindowEvent::FramebufferSize(width, height) => {
                unsafe { glViewport(0, 0, width, height); }
            }
            _ => {}
        }
    }
}

fn look(camera: &mut Camera, dx: f32, dy: f32, sensitivity: f32) {
    camera.yaw -= dx * sensitivity;
    camera.pitch = (camera.pitch - dy * sensitivity).clamp(-89.0, 89.0);
}

// Sends an event to whatever owns the keys. The console key and Escape are handled first. An
// open console takes every other key. The lobby takes typing and clicks. The game gets the
// rest through the bindings.
fn route(event: Event, base_speed: f32, overlay: &mut Overlay, c: &mut Controls) {
    let lobby = overlay.gate.showing();
    let (input, action) = match event {
        Event::Key(input, action) => (input, action),
        Event::Char(_) if c.prompt.skips_char() => return,
        Event::Char(ch) if c.prompt.is_open() => return c.prompt.typed(ch),
        Event::Char(ch) if lobby => return overlay.chat.typed(ch),
        Event::Char(_) => return,
        Event::Wheel(y) => return wheel(y, base_speed, overlay, c),
    };
    if action == glfw::Action::Release {
        if input == Input::Mouse1 {
            overlay.pointer_down = false;
        }
        return c.key(input, false);
    }
    let press = action == glfw::Action::Press;
    if input != Input::Grave {
        c.prompt.other_key();
    }
    match input {
        Input::Grave if press => {
            c.prompt.toggle();
            hand_off(overlay, c);
        }
        Input::Grave => c.prompt.skip_char(),
        // Escape closes the console. In the lobby it clears the chat's line. Otherwise it quits.
        Input::Escape if press && c.prompt.is_open() => {
            c.prompt.close();
            hand_off(overlay, c);
        }
        Input::Escape if press && !(lobby && overlay.chat.clear()) => c.window.set_should_close(true),
        Input::Escape => {}
        _ if c.prompt.is_open() => {
            if let Some(line) = c.prompt.key(input) {
                let echo = format!("{}{line}", prompt::MARK);
                println!("{echo}");
                c.prompt.print(echo);
                c.run(&line);
            }
        }
        // In the lobby, typing goes to chat. Only a non-typing key bound to dump, clip or
        // restart reaches the game.
        _ if lobby => match input {
            Input::Mouse1 if press => overlay.pointer_down = true,
            Input::Enter | Input::KpEnter if press => overlay.typed.extend(overlay.chat.send()),
            Input::Backspace => overlay.chat.erase(),
            _ if press && !input.types_text() && matches!(c.console.bindings().get(input), Some(Target::Client(ClientCommand::Dump | ClientCommand::Clip | ClientCommand::Restart))) => c.key(input, true),
            _ => {}
        },
        _ if press => c.key(input, true),
        _ => {}
    }
}

// Scrolls the open console, or the lobby while it shows. In the game, a bound wheel direction
// runs its binding. An unbound wheel zooms the free-fly view.
fn wheel(y: f32, base_speed: f32, overlay: &mut Overlay, c: &mut Controls) {
    if c.prompt.is_open() {
        c.prompt.wheel(y);
    } else if overlay.gate.showing() {
        overlay.wheel += y;
    } else {
        let input = if y > 0.0 { Input::WheelUp } else if y < 0.0 { Input::WheelDown } else { return };
        if c.console.bindings().get(input).is_some() {
            c.key(input, true);
        } else if !c.toggles.first_person {
            let dir = c.pview.camera.get_forward();
            let zoom_speed = base_speed * 10.0;
            for (p, d) in c.pview.camera.position.iter_mut().zip(dir) {
                *p += d * zoom_speed * y;
            }
        }
    }
}

// Gives the keys and the mouse to their new owner: the console, the lobby or the game. Held
// keys, pending presses and an unfinished click are dropped. The new owner needs fresh presses.
fn hand_off(overlay: &mut Overlay, c: &mut Controls) {
    c.console.let_go();
    *c.pressed = Pressed::default();
    (c.pview.watch_next, c.pview.watch_previous, c.pview.watch_mode) = (false, false, false);
    (overlay.pointer_down, overlay.wheel) = (false, 0.0);
    overlay.ui.cancel();
    // The first movement after it does not turn the view
    overlay.last_cursor_pos = None;
    let pointer = c.prompt.is_open() || overlay.gate.showing();
    c.window.set_cursor_mode(if pointer { CursorMode::Normal } else { CursorMode::Disabled });
}

// Presses and releases the --keys keys and types the --type text on their frames. They go the
// way real keys go. The console key also types its character, as it does on a US keyboard.
pub fn script_presses(args: &Args, timing: &Timing, base_speed: f32, overlay: &mut Overlay, c: &mut Controls) {
    let frame = timing.frames_drawn;
    for &(input, from, to) in &args.keys {
        if frame == from {
            match input {
                Input::WheelUp => route(Event::Wheel(1.0), base_speed, overlay, c),
                Input::WheelDown => route(Event::Wheel(-1.0), base_speed, overlay, c),
                _ => route(Event::Key(input, glfw::Action::Press), base_speed, overlay, c),
            }
            if input == Input::Grave {
                route(Event::Char('`'), base_speed, overlay, c);
            }
        }
        if to == Some(frame) && !input.is_wheel() {
            route(Event::Key(input, glfw::Action::Release), base_speed, overlay, c);
        }
    }
    for (at, text) in &args.typed {
        if *at == frame {
            text.chars().for_each(|ch| route(Event::Char(ch), base_speed, overlay, c));
        }
    }
}

// Holds the actions a --walk run asks for. It ignores the bindings.
pub fn script_keys(args: &Args, sim: &rogue_reborn::sim::Sim, me: usize, timing: &Timing, overlay: &Overlay, c: &mut Controls) {
    let Some(n) = args.walk else { return };
    // --hold picks the keys to press: W A S D, and R for walk (right mouse button)
    let held = args.hold.as_deref().unwrap_or("W").to_ascii_uppercase();
    let walking = timing.frames_drawn < n;
    // Nothing reaches the game while the lobby or the console shows
    let free = !overlay.gate.showing() && !c.prompt.is_open();
    // B fires a single round at frame 60, once the others are in view, to see one hit land
    let mut fire = (walking && held.contains('F')) || (held.contains('B') && (60..64).contains(&timing.frames_drawn));
    // T takes out a grenade and throws it after holding for half a second
    if free && held.contains('T') {
        c.pressed.grenade = true;
        fire = timing.frames_drawn < 30;
    }
    c.console.script(Action::Attack, free && fire);
    // U presses the use key (Space) on frame 5, to open or close the door in front
    if free && held.contains('U') && timing.frames_drawn == 5 {
        c.pressed.use_key = true;
    }
    // L starts a reload on the first frame (for testing the animation)
    if free && held.contains('L') && timing.frames_drawn == 0 {
        c.pressed.reload = true;
    }
    c.console.script(Action::Walk, free && walking && held.contains('R'));
    // Y turns to the right, 2 degrees a frame, to see the feet step round
    if free && walking && held.contains('Y') {
        c.pview.camera.yaw -= 2.0;
    }
    // C crouches for the whole run. K switches stance at frame 30. Without either, the crouch
    // key works as usual.
    if free && (held.contains('C') || held.contains('K')) {
        c.pview.crouch_wanted = held.contains('C') != (held.contains('K') && timing.frames_drawn >= 30);
    }
    for (ch, action) in [('W', Action::Forward), ('A', Action::MoveLeft), ('S', Action::Back), ('D', Action::MoveRight)] {
        c.console.script(action, free && walking && held.contains(ch));
    }
    if timing.frames_drawn.is_multiple_of(10) {
        let p = &sim.players[me];
        println!("frame {frames_drawn:4} crouch_wanted={crouch_wanted} crouched={} feet=({:.1}, {:.1}, {:.1}) on_ground={} movement={movement:?} anim_frame={player_frame:.1}",
            p.player.crouched, p.player.pos[0], p.player.pos[1], p.player.pos[2], p.player.on_ground, frames_drawn = timing.frames_drawn, crouch_wanted = c.pview.crouch_wanted, movement = c.pview.movement, player_frame = c.pview.player_frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twice_the_sensitivity_turns_twice_as_far() {
        let (mut slow, mut fast) = (Camera::new(), Camera::new());
        look(&mut slow, 30.0, -20.0, 0.1);
        look(&mut fast, 30.0, -20.0, 0.2);
        assert_eq!((slow.yaw, slow.pitch), (-3.0, 2.0));
        assert_eq!((fast.yaw, fast.pitch), (-6.0, 4.0));
        look(&mut fast, 0.0, -1000.0, 0.2);
        assert_eq!(fast.pitch, 89.0);
    }
}
