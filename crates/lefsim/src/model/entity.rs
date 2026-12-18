//! LEF entities: legs and the pair structures that group them.
//!
//! Legs are the dynamic units that walk on the lattice; LEFs are the pair
//! structure that owns two legs and is the target of the [`crate::Action::Respawn`]
//! action.

use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

use super::lattice::{Direction, Position};

/// Typed handle into [`crate::World::legs`]: leg `2 · lef + side`, where
/// side 0 is the left-facing leg. LEFs are never removed, so keys stay valid
/// for a world's lifetime. The default key is a null key that names no leg.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct LegKey(u32);

/// Typed handle into [`crate::World::lefs`]: the LEF's index, its `lef_id`.
/// The default key is a null key that names no LEF.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct LefKey(u32);

impl Default for LegKey {
    fn default() -> Self {
        LegKey(u32::MAX)
    }
}

impl Default for LefKey {
    fn default() -> Self {
        LefKey(u32::MAX)
    }
}

impl LegKey {
    /// The leg's index in its world: `2 · lef_id + side`.
    pub fn index(self) -> usize {
        self.0 as usize
    }

    /// Whether this is the null key, which names no leg.
    pub fn is_null(self) -> bool {
        self.0 == u32::MAX
    }
}

impl LefKey {
    /// The LEF's index in its world, its `lef_id`.
    pub fn index(self) -> usize {
        self.0 as usize
    }

    /// Whether this is the null key, which names no LEF.
    pub fn is_null(self) -> bool {
        self.0 == u32::MAX
    }

    /// The LEF's left-facing and right-facing legs.
    pub fn legs(self) -> [LegKey; 2] {
        [LegKey(2 * self.0), LegKey(2 * self.0 + 1)]
    }
}

/// A key type of an [`Arena`].
pub trait ArenaKey: Copy {
    /// The key of the item at `index`.
    fn from_index(index: usize) -> Self;
    /// The index of the item this key names.
    fn index(self) -> usize;
}

impl ArenaKey for LegKey {
    fn from_index(index: usize) -> Self {
        LegKey(u32::try_from(index).expect("fewer than 2^32 legs"))
    }
    fn index(self) -> usize {
        self.0 as usize
    }
}

impl ArenaKey for LefKey {
    fn from_index(index: usize) -> Self {
        LefKey(u32::try_from(index).expect("fewer than 2^32 LEFs"))
    }
    fn index(self) -> usize {
        self.0 as usize
    }
}

/// An append-only store of entities, indexed by a typed key. Iteration is in
/// insertion order, which is also key order. Reads like a `SlotMap`: index
/// with `arena[key]`, or use `get`, `iter`, `keys`, `values` and `len`.
#[derive(Clone, Debug)]
pub struct Arena<K, V> {
    items: Vec<V>,
    key: PhantomData<K>,
}

impl<K: ArenaKey, V> Arena<K, V> {
    pub(crate) fn new() -> Self {
        Arena {
            items: Vec::new(),
            key: PhantomData,
        }
    }

    /// Add an item and return its key.
    pub(crate) fn push(&mut self, value: V) -> K {
        self.items.push(value);
        K::from_index(self.items.len() - 1)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn contains_key(&self, key: K) -> bool {
        key.index() < self.items.len()
    }

    pub fn get(&self, key: K) -> Option<&V> {
        self.items.get(key.index())
    }

    /// Keys in insertion order.
    pub fn keys(&self) -> impl Iterator<Item = K> + '_ {
        (0..self.items.len()).map(K::from_index)
    }

    /// Items in insertion order.
    pub fn values(&self) -> impl Iterator<Item = &V> + '_ {
        self.items.iter()
    }

    /// `(key, item)` pairs in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (K, &V)> + '_ {
        self.items
            .iter()
            .enumerate()
            .map(|(i, v)| (K::from_index(i), v))
    }
}

impl<K: ArenaKey, V> Index<K> for Arena<K, V> {
    type Output = V;
    fn index(&self, key: K) -> &V {
        &self.items[key.index()]
    }
}

impl<K: ArenaKey, V> IndexMut<K> for Arena<K, V> {
    fn index_mut(&mut self, key: K) -> &mut V {
        &mut self.items[key.index()]
    }
}

/// Per-leg intrinsic mobility status, set by the most recent CTCF interaction.
///
/// Stored as one byte, its [`Mobility::code`], so mobility columns hand off
/// to Arrow or JS as bytes without copying (see [`Mobility::into_codes`]).
#[derive(Copy, Clone, Eq, PartialEq, Debug, bytemuck::NoUninit)]
#[repr(u8)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Mobility {
    /// Free to step in `facing` direction (subject to extrinsic blocking:
    /// a leg directly ahead, or the lattice's end).
    Moving = 0,
    /// Held by a CTCF it reached from the CTCF's capture side. Protects its
    /// LEF from faster unloading.
    Captured = 1,
}

impl Mobility {
    /// Names indexed by [`Mobility::code`].
    pub const NAMES: [&str; 2] = ["Moving", "Captured"];

    /// Stable `u8` encoding: the index into [`Mobility::NAMES`].
    pub fn code(self) -> u8 {
        self as u8
    }

    /// A mobility column as its codes, without copying.
    pub fn as_codes(column: &[Mobility]) -> &[u8] {
        bytemuck::cast_slice(column)
    }

    /// A mobility column as its codes, reusing the allocation.
    pub fn into_codes(column: Vec<Mobility>) -> Vec<u8> {
        bytemuck::allocation::cast_vec(column)
    }

    /// The inverse of [`Mobility::code`].
    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Mobility::Moving),
            1 => Some(Mobility::Captured),
            _ => None,
        }
    }
}

/// A single LEF leg. Two legs make a LEF.
#[derive(Copy, Clone, Debug)]
pub struct Leg {
    /// Current site on the lattice.
    pub pos: Position,
    /// LEF this leg belongs to (its key is this key's index halved).
    pub lef: LefKey,
    /// The other leg of the same LEF (this key with its side flipped).
    pub partner: LegKey,
    /// Direction this leg extrudes (fixed for the leg's lifetime).
    pub facing: Direction,
    pub mobility: Mobility,
}

/// A LEF: a pair of legs that share scheduling for the [`crate::Action::Respawn`]
/// action.
#[derive(Copy, Clone, Debug)]
pub struct Lef {
    /// The two legs of this LEF.
    /// By convention, `legs[0]` faces `Dir::Left` and `legs[1]` faces `Dir::Right`.
    pub legs: [LegKey; 2],
}
