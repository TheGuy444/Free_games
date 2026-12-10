//! Skills are trained by doing and never lost on death.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Skill {
    Navigation,
    Lookout,
    Command,
    Gunnery,
    Cutlass,
    Diving,
    Fishing,
    Logging,
    Mining,
    Farming,
    Shipwrighting,
    Founding,
    Smithing,
    Tanning,
}

pub const SKILL_COUNT: usize = 14;
pub const ALL_SKILLS: [Skill; SKILL_COUNT] = [
    Skill::Navigation,
    Skill::Lookout,
    Skill::Command,
    Skill::Gunnery,
    Skill::Cutlass,
    Skill::Diving,
    Skill::Fishing,
    Skill::Logging,
    Skill::Mining,
    Skill::Farming,
    Skill::Shipwrighting,
    Skill::Founding,
    Skill::Smithing,
    Skill::Tanning,
];

/// Demo-only multiplier so a 20 minute session shows real progression.
pub const DEMO_XP_RATE: u32 = 3;

impl Skill {
    pub fn name(self) -> &'static str {
        match self {
            Skill::Navigation => "Navigation",
            Skill::Lookout => "Lookout",
            Skill::Command => "Command",
            Skill::Gunnery => "Gunnery",
            Skill::Cutlass => "Cutlass",
            Skill::Diving => "Diving",
            Skill::Fishing => "Fishing",
            Skill::Logging => "Logging",
            Skill::Mining => "Mining",
            Skill::Farming => "Farming",
            Skill::Shipwrighting => "Shipwrighting",
            Skill::Founding => "Founding",
            Skill::Smithing => "Smithing",
            Skill::Tanning => "Tanning",
        }
    }
    pub fn group(self) -> &'static str {
        match self {
            Skill::Navigation | Skill::Lookout | Skill::Command => "Seamanship",
            Skill::Gunnery | Skill::Cutlass => "Combat",
            Skill::Diving | Skill::Fishing | Skill::Logging | Skill::Mining | Skill::Farming => "Gathering",
            Skill::Shipwrighting | Skill::Founding | Skill::Smithing | Skill::Tanning => "Crafting",
        }
    }
    pub fn effect(self) -> &'static str {
        match self {
            Skill::Navigation => "+0.4% speed / lvl",
            Skill::Lookout => "+vision range",
            Skill::Command => "NPC crew efficiency",
            Skill::Gunnery => "accuracy, reload",
            Skill::Cutlass => "boarding strength",
            Skill::Diving => "salvage speed",
            Skill::Fishing => "catch rate",
            Skill::Logging => "hardwood yield",
            Skill::Mining => "iron yield",
            Skill::Farming => "hemp/cane/cotton",
            Skill::Shipwrighting => "repairs, hulls",
            Skill::Founding => "forge: ore, steel, shot, cannon",
            Skill::Smithing => "smith: tools, plate, structures",
            Skill::Tanning => "tannery: hide, fur, bolas",
        }
    }
}

/// OSRS-style experience table.
pub fn xp_for_level(level: u32) -> u32 {
    let mut pts = 0.0f64;
    for l in 1..level {
        pts += (l as f64 + 300.0 * 2f64.powf(l as f64 / 7.0)).floor();
    }
    (pts / 4.0).floor() as u32
}

pub fn level_for_xp(xp: u32) -> u32 {
    let mut l = 1;
    while l < 99 && xp >= xp_for_level(l + 1) {
        l += 1;
    }
    l
}

#[derive(Clone, Debug)]
pub struct Skills {
    pub xp: [u32; SKILL_COUNT],
}

impl Default for Skills {
    fn default() -> Self {
        Skills { xp: [0; SKILL_COUNT] }
    }
}

impl Skills {
    pub fn level(&self, s: Skill) -> u32 {
        level_for_xp(self.xp[s as usize])
    }
    /// Returns the new level if this gain caused a level-up.
    pub fn add(&mut self, s: Skill, amount: u32) -> Option<u32> {
        let before = self.level(s);
        self.xp[s as usize] = self.xp[s as usize].saturating_add(amount * DEMO_XP_RATE);
        let after = self.level(s);
        (after > before).then_some(after)
    }
    pub fn progress(&self, s: Skill) -> f32 {
        let l = self.level(s);
        if l >= 99 {
            return 1.0;
        }
        let a = xp_for_level(l);
        let b = xp_for_level(l + 1);
        (self.xp[s as usize] - a) as f32 / (b - a).max(1) as f32
    }
    pub fn total(&self) -> u32 {
        ALL_SKILLS.iter().map(|&s| self.level(s)).sum()
    }
}
