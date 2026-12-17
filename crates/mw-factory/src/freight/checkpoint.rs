use super::{Freight, Kind, Ledger, Location, INITIAL_CARGO, OPEN, PACKET, SINK_CAPACITY};
use crate::CLOCK_LIMIT;
use std::collections::BTreeSet;

impl Freight {
    pub fn save(&self) -> String {
        serde_json::to_string(&self.0).expect("integer freight state")
    }

    /// Loading never settles an event. The caller also validates coordinates
    /// against the world's editable area and other occupied cells.
    pub fn restore(text: &str) -> Result<Self, String> {
        if text.len() > 16 * 1024 {
            return Err("运输存档过大".into());
        }
        let state: Ledger = serde_json::from_str(text).map_err(|_| "运输存档格式错误")?;
        if !state.valid() {
            return Err("运输存档中的管件、物品或进度无效".into());
        }
        Ok(Self(state))
    }
}

impl Ledger {
    fn valid(&self) -> bool {
        if self.version != 1
            || self.now_ms > CLOCK_LIMIT
            || self.source > INITIAL_CARGO
            || self.sink > SINK_CAPACITY
            || self.loose > INITIAL_CARGO
            || (self.sink > 0 && self.now_ms < u64::from(Kind::Sealed.duration_ms()))
        {
            return false;
        }
        let mut total = self.source + self.sink + self.loose;
        let mut occupied = BTreeSet::new();
        for (i, p) in self.parts.iter().enumerate() {
            // Every pipe keeps its original kind and stable identity. Count
            // contents once regardless of the casing's physical location.
            if (i < OPEN) != (p.kind == Kind::Open)
                || p.cargo > PACKET
                || p.elapsed_ms > p.kind.duration_ms()
                || u64::from(p.elapsed_ms) > self.now_ms
                || (p.cargo == 0 && p.elapsed_ms != 0)
            {
                return false;
            }
            if p.kind == Kind::Open
                && ((matches!(p.location, Location::Ground(_)) && p.elapsed_ms != 0)
                    || (p.location == Location::Carried && p.cargo != 0))
            {
                return false;
            }
            if let Location::Ground(pos) | Location::Installed(pos) = p.location {
                if !occupied.insert(pos) {
                    return false;
                }
            }
            total += p.cargo;
        }
        total == INITIAL_CARGO
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn reject_bad_ledgers_without_panics_or_implicit_dispatch() {
        let mut state = Freight::new();
        assert_eq!(Freight::restore(&state.save()).unwrap(), state);
        state.advance(750, &[[-2, 0, 0], [-1, 0, 0]]);
        state.remove([-1, 0, 0]).unwrap();
        let save = state.save();
        assert_eq!(Freight::restore(&save).unwrap(), state);
        let doc: Value = serde_json::from_str(&save).unwrap();
        for (pointer, value) in [
            ("/version", json!(2)),
            ("/now_ms", json!(u64::MAX)),
            ("/now_ms", json!(749)),
            ("/source", json!(u32::MAX)),
            ("/sink", json!(65)),
            ("/loose", json!(1)),
            ("/parts/0/cargo", json!(u32::MAX)),
            ("/parts/0/elapsed_ms", json!(1001)),
            ("/parts/0/kind", json!("sealed")),
            ("/parts/0/location", json!("carried")),
            ("/parts/0/location", json!({"ground":[4, 0, 0]})),
            ("/parts/1/location", json!({"ground":[-2, 0, 0]})),
            ("/parts/2/elapsed_ms", json!(1)),
            (
                "/parts/3/location",
                json!({"installed":[2147483648_u64, 0, 0]}),
            ),
            ("/parts", json!([])),
        ] {
            let mut invalid = doc.clone();
            *invalid.pointer_mut(pointer).unwrap() = value;
            assert!(Freight::restore(&invalid.to_string()).is_err(), "{pointer}");
        }
        assert!(Freight::restore(&" ".repeat(16 * 1024 + 1)).is_err());
    }

    #[test]
    fn only_the_available_space_is_deposited() {
        let mut f = Freight::new();
        f.0.now_ms = 30_000;
        f.0.source -= 62;
        f.0.sink = 62;
        let path = [[-2, 0, 0]];
        f.advance(1000, &path);
        assert_eq!(f.sink(), 64);
        assert_eq!(f.pipes().next().unwrap().2, 2);
        let mut reloaded = Freight::restore(&f.save()).unwrap();
        reloaded.advance(u32::MAX, &path);
        assert_eq!(reloaded.unload(), 64);
        reloaded.advance(0, &path);
        assert_eq!(reloaded.sink(), 2);
        assert_eq!(reloaded.source(), 186);
        assert_eq!(reloaded.loose(), 64);
        assert_eq!(Freight::restore(&reloaded.save()).unwrap(), reloaded);
    }
}
