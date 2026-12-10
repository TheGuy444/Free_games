//! Saving and loading a whole game (see `docs/SAVES.md`).
//!
//! A save is the world's seed plus everything that has changed since the world was made. Loading
//! builds the world fresh from the seed (terrain, islands, the hubs' grounds) and then lays the
//! saved state over it, so what the seed makes again is never stored.
//!
//! The format is binary and self-describing enough to survive the game changing under it:
//!
//! - **Structs are saved by field name.** Each struct type's field names are written once, in a
//!   table at the front of the file, and every field's bytes carry their length. A field the
//!   save doesn't have (added since) takes its default; a field the game no longer has is
//!   skipped. Reordering fields changes nothing.
//! - **Enums are saved by variant name**, so adding or reordering variants doesn't break old
//!   saves. (A variant's own payload is positional: change it and bump [`FORMAT`].)
//! - **Goods and skills are saved by name**, not by their place in `ITEMS`, so a new item
//!   anywhere in the table is fine.
//! - [`FORMAT`] is the version of the save as a whole. When a change can't be absorbed by the
//!   rules above (a field changes meaning or units), bump it and branch on [`In::format`] in that
//!   type's loader to convert old saves. A save from a newer build than this one is refused.
//!
//! Every type that's saved implements [`Persist`] (made whole from the file) or [`Patch`] (laid
//! over the copy the seed made, for things like the sea whose grids come from the terrain). The
//! impls live in `save/types.rs`, and which `World` fields are saved is the list in
//! `save/world.rs`; the compiler stops a new field on `World` or on any saved struct until it's
//! either saved or listed as not saved.

use std::collections::HashMap;
use std::fmt;

mod types;
mod world;

pub use world::{decode, encode, peek, read_file, write_file, ClientState, SaveInfo, WalkerAt, AUTOSAVE_FILE, SAVE_FILE};

/// The first bytes of every save file.
pub const MAGIC: &[u8; 8] = b"SGSAVE\r\n";
/// The save format's version. Bump it when a change needs old saves converted (see the module
/// docs), and handle the old number where that type is loaded.
pub const FORMAT: u32 = 1;

/// Why a save couldn't be loaded.
#[derive(Clone, Debug, PartialEq)]
pub enum LoadError {
    /// Not a Saltgrave save at all.
    NotASave,
    /// Made by a newer build of the game than this one.
    Newer { found: u32, supported: u32 },
    /// The bytes end early or don't make sense.
    Corrupt(String),
    /// The world this build makes from the save's seed isn't the one the save was made in
    /// (world generation changed).
    WorldChanged(String),
    /// Reading the file failed.
    Io(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NotASave => write!(f, "not a Saltgrave save"),
            LoadError::Newer { found, supported } => write!(f, "made by a newer version of the game (save format {found}, this build reads up to {supported})"),
            LoadError::Corrupt(why) => write!(f, "the save is damaged ({why})"),
            LoadError::WorldChanged(why) => write!(f, "the world has changed since this save was made ({why})"),
            LoadError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LoadError {}

pub type Res<T> = Result<T, LoadError>;

fn corrupt<T>(why: impl Into<String>) -> Res<T> {
    Err(LoadError::Corrupt(why.into()))
}

// ------------------------------------------------------------------------------------ writing

/// A save being written.
#[derive(Default)]
pub struct Out {
    buf: Vec<u8>,
    syms: Vec<String>,
    sym_ids: HashMap<String, u32>,
    /// Struct types seen: (type name, field names).
    schemas: Vec<(&'static str, &'static [&'static str])>,
    schema_ids: HashMap<&'static str, u32>,
}

impl Out {
    pub fn new() -> Out {
        Out::default()
    }

    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    /// An unsigned number, 7 bits a byte.
    pub fn var(&mut self, mut v: u64) {
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                self.buf.push(b);
                return;
            }
            self.buf.push(b | 0x80);
        }
    }

    /// A signed number (zigzag, then 7 bits a byte).
    pub fn ivar(&mut self, v: i64) {
        self.var(((v << 1) ^ (v >> 63)) as u64);
    }

    pub fn bytes(&mut self, b: &[u8]) {
        self.var(b.len() as u64);
        self.buf.extend_from_slice(b);
    }

    /// A name (an enum variant, a good): written once in the table, then by number.
    pub fn sym(&mut self, s: &str) {
        let id = match self.sym_ids.get(s) {
            Some(&id) => id,
            None => {
                let id = self.syms.len() as u32;
                self.syms.push(s.to_string());
                self.sym_ids.insert(s.to_string(), id);
                id
            }
        };
        self.var(id as u64);
    }

    /// Start a struct: which type it is (its field names go in the table once).
    pub fn begin_struct(&mut self, ty: &'static str, fields: &'static [&'static str]) {
        let id = match self.schema_ids.get(ty) {
            Some(&id) => id,
            None => {
                let id = self.schemas.len() as u32;
                self.schemas.push((ty, fields));
                self.schema_ids.insert(ty, id);
                id
            }
        };
        self.var(id as u64);
    }

    /// One field of the struct begun last, with its length so a reader can skip it.
    pub fn field<T: Persist + ?Sized>(&mut self, v: &T) {
        let at = self.buf.len();
        self.buf.extend_from_slice(&[0; 4]);
        v.put(self);
        let len = (self.buf.len() - at - 4) as u32;
        self.buf[at..at + 4].copy_from_slice(&len.to_le_bytes());
    }

    /// The same, for a value laid over the seed's copy on load.
    pub fn field_patch<T: Patch + ?Sized>(&mut self, v: &T) {
        let at = self.buf.len();
        self.buf.extend_from_slice(&[0; 4]);
        v.put_patch(self);
        let len = (self.buf.len() - at - 4) as u32;
        self.buf[at..at + 4].copy_from_slice(&len.to_le_bytes());
    }

    /// The finished file: magic, format, the name and struct tables, then the body.
    pub fn finish(self) -> Vec<u8> {
        let body = self.buf;
        let mut head = Out::new();
        head.buf.extend_from_slice(MAGIC);
        head.var(FORMAT as u64);
        // struct field names become names too, so number them all first
        let mut syms = self.syms;
        let mut sym_ids = self.sym_ids;
        let mut intern = |s: &str| -> u32 {
            if let Some(&id) = sym_ids.get(s) {
                return id;
            }
            let id = syms.len() as u32;
            syms.push(s.to_string());
            sym_ids.insert(s.to_string(), id);
            id
        };
        let schemas: Vec<(u32, Vec<u32>)> = self.schemas.iter().map(|(ty, fs)| (intern(ty), fs.iter().map(|f| intern(f)).collect())).collect();
        head.var(syms.len() as u64);
        for s in &syms {
            head.bytes(s.as_bytes());
        }
        head.var(schemas.len() as u64);
        for (ty, fs) in &schemas {
            head.var(*ty as u64);
            head.var(fs.len() as u64);
            for f in fs {
                head.var(*f as u64);
            }
        }
        head.var(body.len() as u64);
        head.buf.extend_from_slice(&body);
        head.buf
    }
}

// ------------------------------------------------------------------------------------ reading

/// The name and struct tables at the front of a save.
pub struct Tables {
    format: u32,
    syms: Vec<String>,
    /// Per struct type number: its field names (as name numbers).
    schemas: Vec<Vec<u32>>,
}

/// A save being read: a cursor over some of its bytes.
pub struct In<'a> {
    data: &'a [u8],
    pos: usize,
    tables: &'a Tables,
}

impl Tables {
    /// Read the head of a save; returns the tables and the body.
    pub fn read(file: &[u8]) -> Res<(Tables, &[u8])> {
        if file.len() < MAGIC.len() || &file[..MAGIC.len()] != MAGIC {
            return Err(LoadError::NotASave);
        }
        let empty = Tables { format: 0, syms: Vec::new(), schemas: Vec::new() };
        let mut i = In { data: file, pos: MAGIC.len(), tables: &empty };
        let format = i.var()? as u32;
        if format > FORMAT {
            return Err(LoadError::Newer { found: format, supported: FORMAT });
        }
        let n = i.len_hint()?;
        let mut syms = Vec::with_capacity(n);
        for _ in 0..n {
            let b = i.bytes()?;
            syms.push(String::from_utf8(b.to_vec()).map_err(|_| LoadError::Corrupt("a name isn't text".into()))?);
        }
        let n = i.len_hint()?;
        let mut schemas = Vec::with_capacity(n);
        for _ in 0..n {
            let _ty = i.var()?;
            let nf = i.len_hint()?;
            let mut fs = Vec::with_capacity(nf);
            for _ in 0..nf {
                let f = i.var()? as u32;
                if f as usize >= syms.len() {
                    return corrupt("a field name is missing");
                }
                fs.push(f);
            }
            schemas.push(fs);
        }
        let len = i.var()? as usize;
        let start = i.pos;
        if file.len() - start < len {
            return corrupt("the file is cut short");
        }
        Ok((Tables { format, syms, schemas }, &file[start..start + len]))
    }

    pub fn reader<'a>(&'a self, body: &'a [u8]) -> In<'a> {
        In { data: body, pos: 0, tables: self }
    }
}

impl<'a> In<'a> {
    /// The format version the save was written in (to convert old saves).
    pub fn format(&self) -> u32 {
        self.tables.format
    }

    pub fn u8(&mut self) -> Res<u8> {
        let Some(&b) = self.data.get(self.pos) else { return corrupt("ran off the end") };
        self.pos += 1;
        Ok(b)
    }

    pub fn var(&mut self) -> Res<u64> {
        let mut v = 0u64;
        let mut shift = 0;
        loop {
            let b = self.u8()?;
            if shift >= 64 {
                return corrupt("a number is too long");
            }
            v |= ((b & 0x7f) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
        }
    }

    pub fn ivar(&mut self) -> Res<i64> {
        let u = self.var()?;
        Ok(((u >> 1) as i64) ^ -((u & 1) as i64))
    }

    /// A count of things to come, checked against what's left so a bad count can't ask for
    /// gigabytes.
    pub fn len_hint(&mut self) -> Res<usize> {
        let n = self.var()? as usize;
        if n > self.data.len() - self.pos + 16 {
            return corrupt("a list is longer than the file");
        }
        Ok(n)
    }

    pub fn bytes(&mut self) -> Res<&'a [u8]> {
        let n = self.var()? as usize;
        if self.data.len() - self.pos < n {
            return corrupt("ran off the end");
        }
        let b = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(b)
    }

    pub fn fixed<const N: usize>(&mut self) -> Res<[u8; N]> {
        if self.data.len() - self.pos < N {
            return corrupt("ran off the end");
        }
        let mut b = [0; N];
        b.copy_from_slice(&self.data[self.pos..self.pos + N]);
        self.pos += N;
        Ok(b)
    }

    pub fn sym(&mut self) -> Res<&'a str> {
        let id = self.var()? as usize;
        match self.tables.syms.get(id) {
            Some(s) => Ok(s.as_str()),
            None => corrupt("a name is missing"),
        }
    }

    /// Start reading a struct: its saved fields, by name.
    pub fn begin_struct(&mut self) -> Res<Fields<'a>> {
        let id = self.var()? as usize;
        let Some(names) = self.tables.schemas.get(id) else { return corrupt("a struct type is missing") };
        let mut slices = Vec::with_capacity(names.len());
        for _ in names {
            let len = u32::from_le_bytes(self.fixed::<4>()?) as usize;
            if self.data.len() - self.pos < len {
                return corrupt("a field runs off the end");
            }
            slices.push(&self.data[self.pos..self.pos + len]);
            self.pos += len;
        }
        Ok(Fields { names, slices, tables: self.tables })
    }
}

/// One saved struct's fields, to be picked out by name.
pub struct Fields<'a> {
    names: &'a [u32],
    slices: Vec<&'a [u8]>,
    tables: &'a Tables,
}

impl<'a> Fields<'a> {
    fn find(&self, name: &str) -> Option<In<'a>> {
        let k = self.names.iter().position(|&n| self.tables.syms[n as usize] == name)?;
        Some(In { data: self.slices[k], pos: 0, tables: self.tables })
    }

    /// A field that's in the save, or that falls back to its type's default.
    pub fn req<T: Persist>(&self, ty: &str, name: &str) -> Res<T> {
        match self.find(name) {
            Some(mut i) => T::get(&mut i).map_err(|e| context(e, ty, name)),
            None => T::fallback().ok_or_else(|| LoadError::Corrupt(format!("{ty}.{name} is missing"))),
        }
    }

    /// A field if the save has it (`None`: an older save without it).
    pub fn opt<T: Persist>(&self, ty: &str, name: &str) -> Res<Option<T>> {
        match self.find(name) {
            Some(mut i) => T::get(&mut i).map(Some).map_err(|e| context(e, ty, name)),
            None => Ok(None),
        }
    }

    /// Lay a saved field over `v`; leave `v` as it is if the save doesn't have it.
    pub fn patch<T: Patch + ?Sized>(&self, ty: &str, name: &str, v: &mut T) -> Res<()> {
        match self.find(name) {
            Some(mut i) => v.patch(&mut i).map_err(|e| context(e, ty, name)),
            None => Ok(()),
        }
    }

    /// Replace `v` with the saved field; leave it as it is if the save doesn't have it.
    pub fn replace<T: Persist>(&self, ty: &str, name: &str, v: &mut T) -> Res<()> {
        if let Some(x) = self.opt(ty, name)? {
            *v = x;
        }
        Ok(())
    }
}

/// Say where in the save a load went wrong (outermost last: `World.ships > Ship.hold > ...`).
fn context(e: LoadError, ty: &str, name: &str) -> LoadError {
    match e {
        LoadError::Corrupt(why) if !why.contains(" in ") => LoadError::Corrupt(format!("{why} in {ty}.{name}")),
        LoadError::Corrupt(why) => LoadError::Corrupt(format!("{why} < {ty}.{name}")),
        e => e,
    }
}

// ------------------------------------------------------------------------------------ traits

/// A value saved whole and made fresh on load.
pub trait Persist: Sized {
    fn put(&self, o: &mut Out);
    fn get(i: &mut In) -> Res<Self>;
    /// What a field of this type is when the save predates it (`None`: the save must have it).
    fn fallback() -> Option<Self> {
        None
    }
}

/// A value the seed makes again, with some of it saved and laid back over it on load (the
/// sea's swells over its exposure grid, an island's stock over its shape...).
pub trait Patch {
    fn put_patch(&self, o: &mut Out);
    fn patch(&mut self, i: &mut In) -> Res<()>;
}

/// `Persist` for a struct, by field name.
///
/// ```ignore
/// persist_struct!(Ship { id, kind, name, ... }               // saved
///     skip { prev_pos = (0, 0) });                            // not saved: made like this
/// ```
///
/// A field missing from an old save takes its type's fallback (zero, empty, `None`); a struct
/// field with no fallback must be in the save. `fallback <expr>` gives the struct one, for a
/// small value type that's fine at its default (`Vec2` at the origin). Every field of the struct must be listed, or it
/// won't compile.
macro_rules! persist_struct {
    ($ty:ident $(:: $tys:ident)* { $($f:ident),* $(,)? } $(skip { $($sf:ident = $sv:expr),* $(,)? })? $(fallback $fb:expr)?) => {
        impl $crate::save::Persist for $ty $(:: $tys)* {
            fn put(&self, o: &mut $crate::save::Out) {
                o.begin_struct(stringify!($ty $(:: $tys)*), &[$(stringify!($f),)*]);
                $( o.field(&self.$f); )*
            }
            fn get(i: &mut $crate::save::In) -> $crate::save::Res<Self> {
                const TY: &str = stringify!($ty $(:: $tys)*);
                let _s = i.begin_struct()?;
                Ok(Self {
                    $( $f: _s.req(TY, stringify!($f))?, )*
                    $($( $sf: $sv, )*)?
                })
            }
            $(
                fn fallback() -> Option<Self> {
                    Some($fb)
                }
            )?
        }
    };
}

/// `Patch` for a struct the seed makes: the first fields are replaced from the save, `patch`
/// fields are laid over in turn, and `unsaved` fields (the seed makes them again, they're
/// tuning, or they only last a tick) are left as the fresh world made them. Every field must be
/// listed in one of the three, or it won't compile.
///
/// ```ignore
/// patch_struct!(Sea { wind, force, ... } patch { freaks } unsaved { open, cur, seed });
/// ```
macro_rules! patch_struct {
    ($ty:ident $(:: $tys:ident)* { $($f:ident),* $(,)? } $(patch { $($pf:ident),* $(,)? })? $(unsaved { $($sf:ident),* $(,)? })?) => {
        impl $crate::save::Patch for $ty $(:: $tys)* {
            fn put_patch(&self, o: &mut $crate::save::Out) {
                o.begin_struct(stringify!($ty $(:: $tys)*), &[$(stringify!($f),)* $($(stringify!($pf),)*)?]);
                $( o.field(&self.$f); )*
                $($( o.field_patch(&self.$pf); )*)?
            }
            fn patch(&mut self, i: &mut $crate::save::In) -> $crate::save::Res<()> {
                // every field accounted for: a new one won't compile until it's listed
                #[allow(unused_variables)]
                let $ty $(:: $tys)* { $($f,)* $($($pf,)*)? $($($sf,)*)? } = self;
                const TY: &str = stringify!($ty $(:: $tys)*);
                let _s = i.begin_struct()?;
                $( _s.replace(TY, stringify!($f), $f)?; )*
                $($( _s.patch(TY, stringify!($pf), $pf)?; )*)?
                Ok(())
            }
        }
    };
}

/// `Persist` for an enum, by variant name; a variant's own values follow in order.
///
/// ```ignore
/// persist_enum!(Owner { Unclaimed, Crown, Player, Npc(a) });
/// persist_enum!(Act { Seek, Uproot { prop, pump, t } });
/// ```
macro_rules! persist_enum {
    ($ty:ident $(:: $tys:ident)* { $( $v:ident $( ( $($a:ident),* ) )? $( { $($n:ident),* } )? ),* $(,)? }) => {
        impl $crate::save::Persist for $ty $(:: $tys)* {
            fn put(&self, o: &mut $crate::save::Out) {
                #[allow(unused_imports)]
                use $crate::save::Persist as _;
                match self {
                    $( Self::$v $( ( $($a),* ) )? $( { $($n),* } )? => {
                        o.sym(stringify!($v));
                        $( $( $a.put(o); )* )?
                        $( $( $n.put(o); )* )?
                    } )*
                }
            }
            fn get(i: &mut $crate::save::In) -> $crate::save::Res<Self> {
                let tag = i.sym()?;
                $(
                    if tag == stringify!($v) {
                        return Ok(Self::$v $( ( $( { let $a = $crate::save::Persist::get(i)?; $a } ),* ) )? $( { $( $n: $crate::save::Persist::get(i)? ),* } )?);
                    }
                )*
                Err($crate::save::LoadError::Corrupt(format!("{} has no {}", stringify!($ty $(:: $tys)*), tag)))
            }
        }
    };
}

/// `Persist` for a plain enum with a list of all its values (`ALL_ITEMS`...): saved by name,
/// and nothing to list here when a value is added.
macro_rules! persist_listed {
    ($ty:path, $all:expr) => {
        impl $crate::save::Persist for $ty {
            fn put(&self, o: &mut $crate::save::Out) {
                o.sym(&format!("{:?}", self));
            }
            fn get(i: &mut $crate::save::In) -> $crate::save::Res<Self> {
                let tag = i.sym()?;
                $all.iter()
                    .copied()
                    .find(|v| format!("{:?}", v) == tag)
                    .ok_or_else(|| $crate::save::LoadError::Corrupt(format!("{} has no {}", stringify!($ty), tag)))
            }
        }
    };
}

pub(crate) use {patch_struct, persist_enum, persist_listed, persist_struct};

// ------------------------------------------------------------------------------------ basics

macro_rules! persist_uint {
    ($($t:ty),*) => {$(
        impl Persist for $t {
            fn put(&self, o: &mut Out) {
                o.var(*self as u64);
            }
            fn get(i: &mut In) -> Res<Self> {
                let v = i.var()?;
                <$t>::try_from(v).or_else(|_| corrupt(concat!("a number too big for ", stringify!($t))))
            }
            fn fallback() -> Option<Self> {
                Some(0)
            }
        }
    )*};
}
persist_uint!(u8, u16, u32, u64, usize);

macro_rules! persist_int {
    ($($t:ty),*) => {$(
        impl Persist for $t {
            fn put(&self, o: &mut Out) {
                o.ivar(*self as i64);
            }
            fn get(i: &mut In) -> Res<Self> {
                let v = i.ivar()?;
                <$t>::try_from(v).or_else(|_| corrupt(concat!("a number too big for ", stringify!($t))))
            }
            fn fallback() -> Option<Self> {
                Some(0)
            }
        }
    )*};
}
persist_int!(i8, i16, i32, i64);

impl Persist for f32 {
    fn put(&self, o: &mut Out) {
        o.buf.extend_from_slice(&self.to_bits().to_le_bytes());
    }
    fn get(i: &mut In) -> Res<Self> {
        Ok(f32::from_bits(u32::from_le_bytes(i.fixed()?)))
    }
    fn fallback() -> Option<Self> {
        Some(0.0)
    }
}

impl Persist for f64 {
    fn put(&self, o: &mut Out) {
        o.buf.extend_from_slice(&self.to_bits().to_le_bytes());
    }
    fn get(i: &mut In) -> Res<Self> {
        Ok(f64::from_bits(u64::from_le_bytes(i.fixed()?)))
    }
    fn fallback() -> Option<Self> {
        Some(0.0)
    }
}

impl Persist for bool {
    fn put(&self, o: &mut Out) {
        o.u8(*self as u8);
    }
    fn get(i: &mut In) -> Res<Self> {
        match i.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => corrupt("a yes/no that's neither"),
        }
    }
    fn fallback() -> Option<Self> {
        Some(false)
    }
}

impl Persist for String {
    fn put(&self, o: &mut Out) {
        o.bytes(self.as_bytes());
    }
    fn get(i: &mut In) -> Res<Self> {
        String::from_utf8(i.bytes()?.to_vec()).or_else(|_| corrupt("text that isn't text"))
    }
    fn fallback() -> Option<Self> {
        Some(String::new())
    }
}

impl<T: Persist> Persist for Vec<T> {
    fn put(&self, o: &mut Out) {
        o.var(self.len() as u64);
        for v in self {
            v.put(o);
        }
    }
    fn get(i: &mut In) -> Res<Self> {
        let n = i.len_hint()?;
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(T::get(i)?);
        }
        Ok(v)
    }
    fn fallback() -> Option<Self> {
        Some(Vec::new())
    }
}

/// A list the seed makes, patched item by item (it must be the same length).
impl<T: Patch> Patch for Vec<T> {
    fn put_patch(&self, o: &mut Out) {
        o.var(self.len() as u64);
        for v in self {
            v.put_patch(o);
        }
    }
    fn patch(&mut self, i: &mut In) -> Res<()> {
        let n = i.len_hint()?;
        if n != self.len() {
            return Err(LoadError::WorldChanged(format!("the save has {n} where the world has {}", self.len())));
        }
        for v in self.iter_mut() {
            v.patch(i)?;
        }
        Ok(())
    }
}

impl<T: Persist> Persist for Option<T> {
    fn put(&self, o: &mut Out) {
        match self {
            None => o.u8(0),
            Some(v) => {
                o.u8(1);
                v.put(o);
            }
        }
    }
    fn get(i: &mut In) -> Res<Self> {
        match i.u8()? {
            0 => Ok(None),
            1 => Ok(Some(T::get(i)?)),
            _ => corrupt("a maybe that's neither"),
        }
    }
    fn fallback() -> Option<Self> {
        Some(None)
    }
}

impl<T: Persist> Persist for Box<T> {
    fn put(&self, o: &mut Out) {
        (**self).put(o);
    }
    fn get(i: &mut In) -> Res<Self> {
        Ok(Box::new(T::get(i)?))
    }
    fn fallback() -> Option<Self> {
        T::fallback().map(Box::new)
    }
}

/// Arrays keep their length in the save: a shorter saved array fills the rest with the
/// fallback, a longer one drops the extra.
impl<T: Persist, const N: usize> Persist for [T; N] {
    fn put(&self, o: &mut Out) {
        o.var(N as u64);
        for v in self {
            v.put(o);
        }
    }
    fn get(i: &mut In) -> Res<Self> {
        let n = i.len_hint()?;
        let mut v = Vec::with_capacity(N);
        for k in 0..n {
            let x = T::get(i)?;
            if k < N {
                v.push(x);
            }
        }
        while v.len() < N {
            match T::fallback() {
                Some(x) => v.push(x),
                None => return corrupt("a list is too short"),
            }
        }
        v.try_into().or_else(|_| corrupt("a list is the wrong length"))
    }
    fn fallback() -> Option<Self> {
        let v: Option<Vec<T>> = (0..N).map(|_| T::fallback()).collect();
        v.and_then(|v| v.try_into().ok())
    }
}

macro_rules! persist_tuple {
    ($($n:tt $t:ident),*) => {
        impl<$($t: Persist),*> Persist for ($($t,)*) {
            fn put(&self, o: &mut Out) {
                $( self.$n.put(o); )*
            }
            fn get(i: &mut In) -> Res<Self> {
                Ok(($( $t::get(i)?, )*))
            }
            fn fallback() -> Option<Self> {
                Some(($( $t::fallback()?, )*))
            }
        }
    };
}
persist_tuple!(0 A, 1 B);
persist_tuple!(0 A, 1 B, 2 C);
persist_tuple!(0 A, 1 B, 2 C, 3 D);

/// Maps are written in key order (by how the key prints), so the same world always saves the
/// same bytes whatever order the map holds them in.
impl<K: Persist + Eq + std::hash::Hash + fmt::Debug, V: Persist> Persist for HashMap<K, V> {
    fn put(&self, o: &mut Out) {
        let mut entries: Vec<(String, &K, &V)> = self.iter().map(|(k, v)| (format!("{k:?}"), k, v)).collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        o.var(entries.len() as u64);
        for (_, k, v) in entries {
            k.put(o);
            v.put(o);
        }
    }
    fn get(i: &mut In) -> Res<Self> {
        let n = i.len_hint()?;
        let mut m = HashMap::with_capacity(n);
        for _ in 0..n {
            let k = K::get(i)?;
            let v = V::get(i)?;
            m.insert(k, v);
        }
        Ok(m)
    }
    fn fallback() -> Option<Self> {
        Some(HashMap::new())
    }
}
