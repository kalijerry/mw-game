//! Splitter and sorter: choose an exit for each packet.
//!
//! An exit may carry a whitelist (at most [`MAX_LIST`] items). A packet goes
//! to the exits listing its item. With no such exit it goes to exits with an
//! empty list. Among usable candidates the choice rotates, and the rotation
//! pointer is part of the saved state.

use crate::route::{Arbiter, RoundRobin};
use crate::{Blocked, ItemId};

/// Maximum number of items allowed on a single exit whitelist.
pub const MAX_LIST: usize = 6;

/// Lists longer than this come from a rule and are kept ascending, so they are searched by halving.
const SCAN_MAX: usize = 16;

/// Whether `item` is on `list`. A list longer than sixteen items must be ascending.
pub fn listed(list: &[ItemId], item: ItemId) -> bool {
    if list.len() > SCAN_MAX {
        list.binary_search(&item).is_ok()
    } else {
        list.contains(&item)
    }
}

/// A list holding only this item lets nothing through: no real item has this number.
pub const NOTHING: ItemId = ItemId::MAX;

/// Exit whitelist table and rotation state for a splitter or sorter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Junction {
    lists: Vec<Vec<ItemId>>,
    /// Round-robin pointer shared across tied exits.
    pub rotation: RoundRobin,
}

impl Junction {
    /// `exits` exits, all unlisted.
    pub fn new(exits: usize) -> Self {
        Self {
            lists: vec![Vec::new(); exits],
            rotation: RoundRobin::default(),
        }
    }

    /// Sets an exit's whitelist. Returns false when the list is too long.
    pub fn set_list(&mut self, exit: usize, list: Vec<ItemId>) -> bool {
        if list.len() > MAX_LIST {
            return false;
        }
        self.lists[exit] = list;
        true
    }

    /// Sets an exit's list with a cap of `max` items instead of [`MAX_LIST`], for a list composed
    /// from a sorter list and a filter pipe. An empty `list` here means "nothing passes" is the
    /// caller's job: pass [`NOTHING`] as the only item for that.
    pub fn set_list_up_to(&mut self, exit: usize, list: Vec<ItemId>, max: usize) -> bool {
        if list.len() > max {
            return false;
        }
        self.lists[exit] = list;
        true
    }

    /// Picks the exit for `item`. `can_accept(exit)` says whether the next
    /// segment of that exit has room. `Err` leaves the packet where it is.
    pub fn choose(
        &mut self,
        item: ItemId,
        can_accept: &dyn Fn(usize) -> bool,
    ) -> Result<usize, Blocked> {
        let len = self.lists.len();
        if len <= 8 {
            let mut buf = [0u32; 8];
            let mut n = 0;
            for (i, list) in self.lists.iter().enumerate() {
                if listed(list, item) {
                    buf[n] = i as u32;
                    n += 1;
                }
            }
            if n == 0 {
                for (i, list) in self.lists.iter().enumerate() {
                    if list.is_empty() {
                        buf[n] = i as u32;
                        n += 1;
                    }
                }
            }
            if n == 0 {
                return Err(Blocked::NoRoute);
            }
            let mut ready = [0u32; 8];
            let mut r = 0;
            for &i in &buf[..n] {
                if can_accept(i as usize) {
                    ready[r] = i;
                    r += 1;
                }
            }
            if r == 0 {
                return Err(Blocked::ReceiverFull);
            }
            return Ok(self.rotation.pick(&ready[..r]) as usize);
        }
        let listed: Vec<u32> = (0..len)
            .filter(|&i| listed(&self.lists[i], item))
            .map(|i| i as u32)
            .collect();
        let pool = if listed.is_empty() {
            (0..len)
                .filter(|&i| self.lists[i].is_empty())
                .map(|i| i as u32)
                .collect()
        } else {
            listed
        };
        if pool.is_empty() {
            return Err(Blocked::NoRoute);
        }
        let ready: Vec<u32> = pool
            .into_iter()
            .filter(|&i| can_accept(i as usize))
            .collect();
        if ready.is_empty() {
            return Err(Blocked::ReceiverFull);
        }
        Ok(self.rotation.pick(&ready) as usize)
    }
}
