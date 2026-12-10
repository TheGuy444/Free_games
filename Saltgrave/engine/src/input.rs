#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    W,
    A,
    S,
    D,
    Q,
    E,
    R,
    F,
    G,
    B,
    C,
    H,
    K,
    L,
    M,
    N,
    O,
    P,
    T,
    U,
    X,
    Y,
    Z,
    J,
    I,
    V,
    K1,
    K2,
    K3,
    K4,
    K5,
    K6,
    K7,
    K8,
    K9,
    Space,
    Enter,
    Escape,
    Tab,
    Shift,
    Backspace,
    F1,
    F3,
    F12,
    PageUp,
    PageDown,
}

pub const KEY_COUNT: usize = Key::PageDown as usize + 1;

/// Mouse buttons the platform reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// Keyboard (and mouse) state for one frame. The platform calls `set` for every key each frame
/// (or on events) and `end_frame` after the app has consumed it.
#[derive(Clone, Debug)]
pub struct Input {
    down: [bool; KEY_COUNT],
    prev: [bool; KEY_COUNT],
    /// Presses delivered by the OS this frame (includes auto-repeat if the platform reports it).
    repeat: [bool; KEY_COUNT],
    /// Mouse position this frame and last, in window widths from the top-left (so a move
    /// across the whole window is 1.0 whatever its size or scale), if the platform has one.
    mouse: Option<(f32, f32)>,
    mouse_prev: Option<(f32, f32)>,
    buttons: [bool; 3],
    buttons_prev: [bool; 3],
    /// The pointer over the drawn picture, as fractions of its width and height (0..1 each),
    /// letterboxing taken out, if the platform reports one. For clicking on UI.
    pointer: Option<(f32, f32)>,
    /// Mouse wheel travel this frame (lines; positive = away from you, "up").
    scroll: f32,
    /// Text typed this frame (printable characters only), for text fields.
    typed: Vec<char>,
}

impl Default for Input {
    fn default() -> Self {
        Input {
            down: [false; KEY_COUNT],
            prev: [false; KEY_COUNT],
            repeat: [false; KEY_COUNT],
            mouse: None,
            mouse_prev: None,
            buttons: [false; 3],
            buttons_prev: [false; 3],
            pointer: None,
            scroll: 0.0,
            typed: Vec::new(),
        }
    }
}

impl Input {
    pub fn set(&mut self, k: Key, down: bool) {
        self.down[k as usize] = down;
    }
    pub fn set_repeat(&mut self, k: Key) {
        self.repeat[k as usize] = true;
    }
    pub fn end_frame(&mut self) {
        self.prev = self.down;
        self.repeat = [false; KEY_COUNT];
        self.mouse_prev = self.mouse;
        self.buttons_prev = self.buttons;
        self.scroll = 0.0;
        self.typed.clear();
    }
    /// Where the pointer is over the picture, in fractions of its width and height.
    pub fn set_pointer(&mut self, pos: Option<(f32, f32)>) {
        self.pointer = pos;
    }
    /// The pointer over the picture, in fractions of its width and height, if it's over it.
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.pointer.filter(|&(x, y)| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y))
    }
    /// Add mouse wheel travel for this frame.
    pub fn add_scroll(&mut self, lines: f32) {
        self.scroll += lines;
    }
    /// Mouse wheel travel this frame (positive = up).
    pub fn scroll(&self) -> f32 {
        self.scroll
    }
    /// A character typed this frame (control characters are dropped).
    pub fn type_char(&mut self, c: char) {
        if !c.is_control() {
            self.typed.push(c);
        }
    }
    /// The text typed this frame.
    pub fn typed(&self) -> &[char] {
        &self.typed
    }
    /// Where the pointer is, in window widths from the top-left (`None` = not over the window).
    pub fn set_mouse(&mut self, pos: Option<(f32, f32)>) {
        self.mouse = pos;
    }
    /// The pointer over the picture, scaled to a `w` x `h` screen (`None` = not over it).
    pub fn pointer_at(&self, w: i32, h: i32) -> Option<(i32, i32)> {
        self.pointer().map(|(x, y)| (((x * w as f32) as i32).min(w - 1), ((y * h as f32) as i32).min(h - 1)))
    }
    /// True if the pointer moved over the picture since last frame.
    pub fn pointer_moved(&self) -> bool {
        self.mouse.is_some() && self.mouse != self.mouse_prev
    }
    pub fn set_button(&mut self, b: MouseButton, down: bool) {
        self.buttons[b as usize] = down;
    }
    #[inline]
    pub fn button_down(&self, b: MouseButton) -> bool {
        self.buttons[b as usize]
    }
    /// True on the frame the button went down.
    #[inline]
    pub fn button_pressed(&self, b: MouseButton) -> bool {
        self.buttons[b as usize] && !self.buttons_prev[b as usize]
    }
    /// True on the frame the button came up.
    #[inline]
    pub fn button_released(&self, b: MouseButton) -> bool {
        !self.buttons[b as usize] && self.buttons_prev[b as usize]
    }
    /// How far the pointer moved since last frame, in window widths.
    pub fn mouse_delta(&self) -> (f32, f32) {
        match (self.mouse, self.mouse_prev) {
            (Some(a), Some(b)) => (a.0 - b.0, a.1 - b.1),
            _ => (0.0, 0.0),
        }
    }
    #[inline]
    pub fn down(&self, k: Key) -> bool {
        self.down[k as usize]
    }
    /// True on the frame the key went down.
    #[inline]
    pub fn pressed(&self, k: Key) -> bool {
        self.down[k as usize] && !self.prev[k as usize]
    }
    /// Pressed, or auto-repeated by the OS — for menu navigation.
    #[inline]
    pub fn pressed_rep(&self, k: Key) -> bool {
        self.pressed(k) || self.repeat[k as usize]
    }
    pub fn any_pressed(&self) -> bool {
        (0..KEY_COUNT).any(|i| self.down[i] && !self.prev[i])
    }
}
