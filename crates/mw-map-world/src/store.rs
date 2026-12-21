//! Shared surface-column store: the game thread publishes, other threads read.
use crate::{BlockSource, WorldColumns};
use mw_map::{Column, MapSource};
use std::collections::HashMap;
use std::sync::Mutex;

/// Blocks per chunk side.
pub const CHUNK: i32 = 16;

type Chunk = Box<[Option<Column>; 256]>;

/// Surface columns of chunk columns `(cx, cz)`, written by the thread that owns
/// the world and read by any other (the web gateway). Reads and writes take a
/// short lock; neither touches the world.
#[derive(Default)]
pub struct ColumnStore {
    chunks: Mutex<HashMap<(i32, i32), Chunk>>,
}

impl ColumnStore {
    /// Empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the 16 x 16 columns of chunk column `(cx, cz)` from `src` and
    /// stores them. Returns true if anything differs from what was stored
    /// before, so the caller knows to mark the map tile dirty. A chunk column
    /// with no loaded column at all is not stored.
    pub fn publish<B: BlockSource + ?Sized>(&self, src: &B, cx: i32, cz: i32, near_y: i32) -> bool {
        let cols = WorldColumns(src);
        let mut fresh: Chunk = Box::new([None; 256]);
        for lz in 0..CHUNK {
            for lx in 0..CHUNK {
                fresh[(lz * CHUNK + lx) as usize] =
                    cols.column(cx * CHUNK + lx, cz * CHUNK + lz, near_y);
            }
        }
        if fresh.iter().all(Option::is_none) {
            return false;
        }
        let mut map = self.chunks.lock().unwrap();
        match map.get(&(cx, cz)) {
            Some(old) if **old == *fresh => false,
            _ => {
                map.insert((cx, cz), fresh);
                true
            }
        }
    }

    /// Forgets a chunk column, for example after its chunks unload and the
    /// host does not want stale ground on the map.
    pub fn forget(&self, cx: i32, cz: i32) {
        self.chunks.lock().unwrap().remove(&(cx, cz));
    }

    /// Stored column at block `(x, z)`.
    pub fn column(&self, x: i32, z: i32) -> Option<Column> {
        let map = self.chunks.lock().unwrap();
        let c = map.get(&(x.div_euclid(CHUNK), z.div_euclid(CHUNK)))?;
        c[(z.rem_euclid(CHUNK) * CHUNK + x.rem_euclid(CHUNK)) as usize]
    }

    /// Number of stored chunk columns.
    pub fn len(&self) -> usize {
        self.chunks.lock().unwrap().len()
    }

    /// True when nothing is stored.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
