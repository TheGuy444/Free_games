//! Typed indices. Every entity lives in a flat Vec and is referred to by index.

macro_rules! id_type {
    ($(#[$m:meta])* $name:ident, $t:ty) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
        pub struct $name(pub $t);
        impl $name {
            #[inline]
            pub fn idx(self) -> usize {
                self.0 as usize
            }
        }
    };
}

id_type!(
    /// A country (e.g. USA).
    CountryId,
    u16
);
id_type!(
    /// A region (e.g. a US state).
    RegionId,
    u32
);
id_type!(
    /// A sub-region (e.g. a city and its surroundings). Battles happen here.
    SubId,
    u32
);
id_type!(
    /// A side of the war. The game starts already at war between two alliances.
    Alliance,
    u8
);

/// Number of alliances. The war is always two-sided.
pub const ALLIANCES: usize = 2;

impl Alliance {
    pub fn enemy(self) -> Alliance {
        Alliance(1 - self.0)
    }
}
