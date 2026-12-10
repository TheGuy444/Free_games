/// Fixed-step accumulator. Real time goes in, whole ticks come out, plus an
/// interpolation factor so rendering can blend between the last two sim states.
#[derive(Clone, Debug)]
pub struct TickClock {
    pub tick_len: f32,
    acc: f32,
    pub max_catchup: u32,
}

impl TickClock {
    pub fn new(tick_len: f32) -> TickClock {
        TickClock { tick_len, acc: 0.0, max_catchup: 4 }
    }
    /// Advance by `dt` seconds; returns how many ticks to run now.
    pub fn advance(&mut self, dt: f32) -> u32 {
        self.acc += dt.max(0.0);
        let mut n = 0;
        while self.acc >= self.tick_len && n < self.max_catchup {
            self.acc -= self.tick_len;
            n += 1;
        }
        if n == self.max_catchup {
            self.acc = self.acc.min(self.tick_len);
        }
        n
    }
    /// 0..1 progress into the current tick.
    pub fn alpha(&self) -> f32 {
        (self.acc / self.tick_len).clamp(0.0, 1.0)
    }
    /// Change tick length (Slack Water) while keeping the same alpha.
    pub fn set_tick_len(&mut self, len: f32) {
        let a = self.alpha();
        self.tick_len = len;
        self.acc = a * len;
    }
}
