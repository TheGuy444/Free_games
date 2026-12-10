//! Native platform layer: a window, the keyboard, and a framebuffer blit.
//! This is the only crate with external dependencies: minifb, and cpal for sound
//! (`sound.rs`, behind the default `audio` feature).

mod sound;

use minifb::{Key as MK, KeyRepeat, MouseButton as MB, MouseMode, ScaleMode, Window, WindowOptions};
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::settings::{Quality, Settings};
use saltgrave::Game;
use sg_engine::{App, Canvas, Input, Key, MouseButton};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

/// Collects the characters the window's text input reports, for text fields (the craft menu's
/// search).
struct Typed(Rc<RefCell<Vec<char>>>);

impl minifb::InputCallback for Typed {
    fn add_char(&mut self, c: u32) {
        if let Some(c) = char::from_u32(c) {
            self.0.borrow_mut().push(c);
        }
    }
}

const KEYMAP: &[(MK, Key)] = &[
    (MK::Up, Key::Up),
    (MK::Down, Key::Down),
    (MK::Left, Key::Left),
    (MK::Right, Key::Right),
    (MK::W, Key::W),
    (MK::A, Key::A),
    (MK::S, Key::S),
    (MK::D, Key::D),
    (MK::Q, Key::Q),
    (MK::E, Key::E),
    (MK::R, Key::R),
    (MK::F, Key::F),
    (MK::G, Key::G),
    (MK::B, Key::B),
    (MK::C, Key::C),
    (MK::H, Key::H),
    (MK::K, Key::K),
    (MK::L, Key::L),
    (MK::M, Key::M),
    (MK::N, Key::N),
    (MK::O, Key::O),
    (MK::P, Key::P),
    (MK::T, Key::T),
    (MK::U, Key::U),
    (MK::X, Key::X),
    (MK::Y, Key::Y),
    (MK::Z, Key::Z),
    (MK::J, Key::J),
    (MK::I, Key::I),
    (MK::V, Key::V),
    (MK::Key1, Key::K1),
    (MK::Key2, Key::K2),
    (MK::Key3, Key::K3),
    (MK::Key4, Key::K4),
    (MK::Key5, Key::K5),
    (MK::Key6, Key::K6),
    (MK::Key7, Key::K7),
    (MK::Key8, Key::K8),
    (MK::Key9, Key::K9),
    (MK::Space, Key::Space),
    (MK::Enter, Key::Enter),
    (MK::NumPadEnter, Key::Enter),
    (MK::Escape, Key::Escape),
    (MK::Tab, Key::Tab),
    (MK::Backspace, Key::Backspace),
    (MK::F1, Key::F1),
    (MK::F3, Key::F3),
    (MK::F12, Key::F12),
    (MK::PageUp, Key::PageUp),
    (MK::PageDown, Key::PageDown),
];

/// Open the game window at a size (`borderless`: no title bar or frame).
fn open_window(w: usize, h: usize, borderless: bool, fps_cap: u32, typed: &Rc<RefCell<Vec<char>>>) -> Window {
    let mut window = Window::new(
        "Saltgrave — vertical slice",
        w,
        h,
        WindowOptions { resize: true, borderless, title: !borderless, scale_mode: ScaleMode::AspectRatioStretch, ..WindowOptions::default() },
    )
    .unwrap_or_else(|e| {
        eprintln!("Could not open a window: {e}");
        std::process::exit(1);
    });
    if borderless {
        window.set_position(0, 0);
    }
    window.set_target_fps(fps_cap as usize);
    window.set_input_callback(Box::new(Typed(typed.clone())));
    window
}

fn main() {
    let mut seed: u64 = 7;
    let mut scale: Option<usize> = None;
    let mut lowres = false;
    let mut mute = false;
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" if i + 1 < args.len() => {
                seed = args[i + 1].parse().unwrap_or(7);
                i += 1;
            }
            "--scale" if i + 1 < args.len() => {
                scale = Some(args[i + 1].parse().unwrap_or(1).clamp(1, 6));
                i += 1;
            }
            "--lowres" => lowres = true,
            "--mute" => mute = true,
            "-h" | "--help" => {
                println!("saltgrave [--seed N] [--scale 1-6] [--lowres] [--mute]\n  --scale   open the window at 1280x720 times this, this run (Esc > Settings > Display > Window size to keep one)\n  --lowres  draw the world at 640x360 this run (Esc > Settings > Graphics to keep it)\n  --mute    don't open the sound device (Esc > Settings > Sound sets the volumes)\nSettings are saved in saltgrave.cfg, games in saltgrave.sav (Esc > Save game)\nand saltgrave_auto.sav (when you quit, and every 5 minutes).\nIn game: H for controls, Esc for the menu and settings, F12 for a screenshot.");
                return;
            }
            _ => {}
        }
        i += 1;
    }

    let mut game = Game::new(seed);
    let cfg = std::path::PathBuf::from("saltgrave.cfg");
    let mut settings = Settings::load(&cfg).unwrap_or_default();
    if lowres {
        settings.quality = Quality::Low;
    }
    game.set_settings(settings);
    game.settings_path = Some(cfg);
    // games are saved next to the settings (saltgrave.sav, and saltgrave_auto.sav when you quit)
    game.save_dir = Some(std::path::PathBuf::from("."));
    // the world is drawn at the size the graphics setting asks for; the window scales it
    let (mut cw, mut ch) = game.render_size();
    let mut canvas = Canvas::new(cw, ch);
    // the window: the size and border from the settings (or --scale for this run), and the
    // frame-rate cap; when they change in the menu the window follows
    let typed = Rc::new(RefCell::new(Vec::new()));
    let mut shown = (game.settings.window_size, game.settings.borderless);
    let (ww, wh) = match scale {
        Some(k) => (RENDER_W as usize * k, RENDER_H as usize * k),
        None => game.settings.window_size.size(),
    };
    let mut window = open_window(ww, wh, game.settings.borderless, game.settings.fps_cap, &typed);
    let mut fps_cap = game.settings.fps_cap;

    let audio = sound::Audio::open(mute);
    let mut input = Input::default();
    let mut last = Instant::now();
    let mut shots = 0;
    let debug_keys = std::env::var("SALTGRAVE_DEBUG_KEYS").is_ok();
    while window.is_open() && !game.wants_quit() {
        if (game.settings.window_size, game.settings.borderless) != shown {
            shown = (game.settings.window_size, game.settings.borderless);
            let (w, h) = shown.0.size();
            // (the old window closes as the new one takes its place)
            window = open_window(w, h, shown.1, game.settings.fps_cap, &typed);
        }
        if game.settings.fps_cap != fps_cap {
            fps_cap = game.settings.fps_cap;
            window.set_target_fps(fps_cap as usize);
        }
        game.set_focused(window.is_active());
        // get_keys() is the most reliable way to read held keys across minifb backends
        let held = window.get_keys();
        if debug_keys && !held.is_empty() {
            println!("held {:?}", held);
        }
        for &(mk, k) in KEYMAP {
            input.set(k, false);
            let _ = mk;
        }
        for &(mk, k) in KEYMAP {
            if held.contains(&mk) {
                input.set(k, true);
            }
        }
        input.set(Key::Shift, held.contains(&MK::LeftShift) || held.contains(&MK::RightShift));
        for mk in window.get_keys_pressed(KeyRepeat::Yes) {
            if let Some(&(_, k)) = KEYMAP.iter().find(|(m, _)| *m == mk) {
                input.set_repeat(k);
            }
        }
        // the mouse, in window widths so it feels the same at any window size
        let (ww, _) = window.get_size();
        let ww = ww.max(1) as f32;
        let mouse = window.get_unscaled_mouse_pos(MouseMode::Pass);
        input.set_mouse(mouse.map(|(x, y)| (x / ww, y / ww)));
        // and over the picture itself, for clicking on menus: the window keeps the picture's
        // shape (AspectRatioStretch), so take out the bars either side
        let (_, wh) = window.get_size();
        let wh = wh.max(1) as f32;
        let s = (ww / RENDER_W as f32).min(wh / RENDER_H as f32);
        let (pw, ph) = (RENDER_W as f32 * s, RENDER_H as f32 * s);
        let (ox, oy) = ((ww - pw) * 0.5, (wh - ph) * 0.5);
        input.set_pointer(mouse.map(|(x, y)| ((x - ox) / pw, (y - oy) / ph)));
        if let Some((_, dy)) = window.get_scroll_wheel() {
            input.add_scroll(dy);
        }
        for c in typed.borrow_mut().drain(..) {
            input.type_char(c);
        }
        input.set_button(MouseButton::Left, window.get_mouse_down(MB::Left));
        input.set_button(MouseButton::Right, window.get_mouse_down(MB::Right));
        input.set_button(MouseButton::Middle, window.get_mouse_down(MB::Middle));
        let now = Instant::now();
        let dt = (now - last).as_secs_f32();
        last = now;

        if game.render_size() != (cw, ch) {
            (cw, ch) = game.render_size();
            canvas = Canvas::new(cw, ch);
        }
        game.frame(&input, dt, &mut canvas);
        audio.send(game.take_sounds());

        if input.pressed(Key::F12) {
            shots += 1;
            let name = format!("saltgrave_{:03}.png", shots);
            let png = sg_engine::png::encode_rgb(cw as u32, ch as u32, &canvas.px);
            if std::fs::write(&name, png).is_ok() {
                println!("saved {name}");
            }
        }
        input.end_frame();
        if let Err(e) = window.update_with_buffer(&canvas.px, cw as usize, ch as usize) {
            eprintln!("present failed: {e}");
            break;
        }
    }
    // however the window closed, keep the game
    game.autosave();
}
