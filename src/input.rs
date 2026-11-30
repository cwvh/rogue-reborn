use glfw::{CursorMode, Key, MouseButton, WindowEvent};
use rogue_reborn::binds::{Action, Input};
use rogue_reborn::console::{ClientCommand, Console, Target};
use rogue_reborn::net::client::Status;
use crate::args::Args;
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

    fn finish(&mut self, out: Vec<String>, client: Option<ClientCommand>) {
        for line in out {
            println!("{line}");
        }
        if let Some(command) = client {
            self.perform(command);
        }
    }

    fn perform(&mut self, command: ClientCommand) {
        let Controls { toggles, pview, pressed, session, window, .. } = self;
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
                println!("recording {CLIP_SECONDS} seconds to {dir}");
                toggles.clip = Some((std::time::Instant::now(), dir, 0));
            }
            ClientCommand::Clip => {}
            ClientCommand::Mark => {
                if let Some(rec) = session.net_recorder.as_mut() {
                    let now = session.net_clock.elapsed().as_secs_f64();
                    rec.mark(now);
                    println!("marked this moment in the recording, {now:.1} s in");
                }
            }
            ClientCommand::WriteConfig => println!("saving the config is not built yet"),
        }
    }
}

// Polls the window and acts on what it reports: the lobby's gate, the keys, the mouse
pub fn poll_window(pass: InputPass, glfw: &mut glfw::Glfw, events: &glfw::GlfwReceiver<(f64, glfw::WindowEvent)>, overlay: &mut Overlay,
                   scene: &mut Scene, c: &mut Controls) {
    let InputPass { args, base_speed } = pass;
    glfw.poll_events();

    // Between rounds the lobby shows. Whatever was held when it comes or goes is let go.
    let showing = c.session.net.as_ref().is_some_and(|(client, _)| client.status == Status::Connected && client.round.phase.screen());
    if overlay.gate.show(showing) {
        c.console.let_go();
        (overlay.pointer_down, overlay.wheel) = (false, 0.0);
        *c.pressed = Pressed::default();
        (c.pview.watch_next, c.pview.watch_previous, c.pview.watch_mode) = (false, false, false);
        // The first movement after it does not turn the view
        overlay.last_cursor_pos = None;
        c.window.set_cursor_mode(if showing { CursorMode::Normal } else { CursorMode::Disabled });
        scene.casings.clear();
        scene.casing_pending.clear();
    }

    for (_, event) in glfw::flush_messages(events) {
        let lobby = overlay.gate.showing();
        match event {
            // In the lobby, Escape clears the chat's line first
            WindowEvent::Key(Key::Escape, _, glfw::Action::Press, _) => {
                if !(lobby && overlay.chat.clear()) {
                    c.window.set_should_close(true)
                }
            }
            WindowEvent::Key(key, _, action, _) => {
                let Some(input) = key_input(key) else { continue };
                match action {
                    glfw::Action::Release => c.key(input, false),
                    // In the lobby, typing goes to chat. Only a non-typing key bound to dump,
                    // clip or restart reaches the game.
                    glfw::Action::Press if lobby => match input {
                        Input::Enter | Input::KpEnter => overlay.typed.extend(overlay.chat.send()),
                        Input::Backspace => overlay.chat.erase(),
                        _ if !input.types_text() && matches!(c.console.bindings().get(input), Some(Target::Client(ClientCommand::Dump | ClientCommand::Clip | ClientCommand::Restart))) => c.key(input, true),
                        _ => {}
                    },
                    glfw::Action::Repeat if lobby && input == Input::Backspace => overlay.chat.erase(),
                    glfw::Action::Press => c.key(input, true),
                    glfw::Action::Repeat => {}
                }
            }
            WindowEvent::Char(ch) if lobby => overlay.chat.typed(ch),
            WindowEvent::Scroll(_, y) if lobby => overlay.wheel += y as f32,
            WindowEvent::CursorPos(..) if lobby => {}
            WindowEvent::CursorPos(xpos, ypos) => {
                // A scripted run (--walk) or a replay is not steered by a real mouse
                if let (Some((last_x, last_y)), None, false) = (overlay.last_cursor_pos, args.walk, c.session.playback.is_some()) {
                    let dx = (xpos - last_x) as f32;
                    let dy = (ypos - last_y) as f32;
                    if args.cinematic && c.toggles.first_person && c.toggles.third_person && c.console.down(Action::Speed) {
                        c.toggles.orbit.0 -= dx * 0.2;
                        c.toggles.orbit.1 = (c.toggles.orbit.1 - dy * 0.1).clamp(-60.0, 60.0);
                    } else {
                        let camera = &mut c.pview.camera;
                        camera.yaw -= dx * c.toggles.sensitivity;
                        camera.pitch = (camera.pitch - dy * c.toggles.sensitivity).clamp(-89.0, 89.0);
                    }
                }
                overlay.last_cursor_pos = Some((xpos, ypos));
            }
            WindowEvent::FramebufferSize(width, height) => {
                unsafe { glViewport(0, 0, width, height); }
            }
            // In the lobby, the main button clicks on it
            WindowEvent::MouseButton(button, action, _) => {
                if lobby && button == MouseButton::Button1 {
                    overlay.pointer_down = action != glfw::Action::Release;
                }
                match action {
                    glfw::Action::Release => c.key(button_input(button), false),
                    _ if lobby => {}
                    _ => c.key(button_input(button), true),
                }
            }
            // A bound wheel direction runs its binding. An unbound wheel zooms the free-fly view.
            WindowEvent::Scroll(_, y) => {
                let wheel = if y > 0.0 { Input::WheelUp } else if y < 0.0 { Input::WheelDown } else { continue };
                if c.console.bindings().get(wheel).is_some() {
                    c.key(wheel, true);
                } else if !c.toggles.first_person {
                    let dir = c.pview.camera.get_forward();
                    let zoom_speed = base_speed * 10.0;
                    for (p, d) in c.pview.camera.position.iter_mut().zip(dir) {
                        *p += d * zoom_speed * y as f32;
                    }
                }
            }
            _ => {}
        }
    }
}

// Presses and releases the --keys keys on their frames, through the bindings. Presses are
// dropped while the lobby shows, as real ones are.
pub fn script_presses(args: &Args, timing: &Timing, overlay: &Overlay, c: &mut Controls) {
    for &(input, from, to) in &args.keys {
        if timing.frames_drawn == from && !overlay.gate.showing() {
            c.key(input, true);
        }
        if to == Some(timing.frames_drawn) {
            c.key(input, false);
        }
    }
}

// Holds the actions a --walk run asks for. It ignores the bindings.
pub fn script_keys(args: &Args, sim: &rogue_reborn::sim::Sim, me: usize, timing: &Timing, overlay: &Overlay, c: &mut Controls) {
    let Some(n) = args.walk else { return };
    // --hold picks the keys to press: W A S D, and R for walk (right mouse button)
    let held = args.hold.as_deref().unwrap_or("W").to_ascii_uppercase();
    let walking = timing.frames_drawn < n;
    // Nothing is held while the lobby shows
    let free = !overlay.gate.showing();
    // B fires a single round at frame 60, once the others are in view, to see one hit land
    let mut fire = (walking && held.contains('F')) || (held.contains('B') && (60..64).contains(&timing.frames_drawn));
    // T takes out a grenade and throws it after holding for half a second
    if held.contains('T') {
        c.pressed.grenade = true;
        fire = timing.frames_drawn < 30;
    }
    c.console.script(Action::Attack, free && fire);
    // U presses the use key (Space) on frame 5, to open or close the door in front
    if held.contains('U') && timing.frames_drawn == 5 {
        c.pressed.use_key = true;
    }
    // L starts a reload on the first frame (for testing the animation)
    if held.contains('L') && timing.frames_drawn == 0 {
        c.pressed.reload = true;
    }
    c.console.script(Action::Walk, free && walking && held.contains('R'));
    // Y turns to the right, 2 degrees a frame, to see the feet step round
    if walking && held.contains('Y') {
        c.pview.camera.yaw -= 2.0;
    }
    // C crouches for the whole run. K switches stance at frame 30. Without either, the crouch
    // key works as usual.
    if held.contains('C') || held.contains('K') {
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
