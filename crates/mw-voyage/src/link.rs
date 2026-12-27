//! 前哨互供：同一外域里挨得够近的前哨，富余的给见底的匀净水和氧。
//!
//! 只搬账面上的量，路上有损耗。哪些站参与、多久走一次由宿主决定（联机每秒一次）。

use mw_coord::Coord;
use mw_life_support::{Outpost, CAPACITY};

/// 两座控制台在三个方向上都不超过这么多格才接得上。
pub const LINK_RANGE: i64 = 128;
/// 高于这个量的部分才往外送。
pub const SPARE_ABOVE: u64 = CAPACITY / 2;
/// 低于这个量才收。
pub const NEEDY_BELOW: u64 = CAPACITY / 4;
/// 一座缺货的站一次最多从对方取走多少。
pub const SEND: u64 = 10;
/// 取走 [`SEND`] 时到得了对面的量，差额是路上的损耗。
pub const ARRIVE: u64 = 9;

fn near(a: [Coord; 3], b: [Coord; 3]) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| x.abs_diff(y) <= LINK_RANGE as u64)
}

/// 走一轮互供。按传入顺序照顾缺货的站，每样货从最富的邻站取。
pub fn share(sites: &mut [([Coord; 3], &mut Outpost)]) {
    let goods: [fn(&mut Outpost) -> &mut u64; 2] = [|s| &mut s.water, |s| &mut s.oxygen];
    for good in goods {
        for needy in 0..sites.len() {
            if *good(sites[needy].1) >= NEEDY_BELOW {
                continue;
            }
            let at = sites[needy].0;
            let mut donor = None;
            for (i, (pos, site)) in sites.iter_mut().enumerate() {
                let have = *good(site);
                if i != needy
                    && near(at, *pos)
                    && have >= SPARE_ABOVE + SEND
                    && donor.is_none_or(|(_, best)| have > best)
                {
                    donor = Some((i, have));
                }
            }
            if let Some((i, _)) = donor {
                *good(sites[i].1) -= SEND;
                *good(sites[needy].1) += ARRIVE;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(water: u64) -> Outpost {
        Outpost {
            water,
            ..Outpost::default()
        }
    }

    #[test]
    fn a_rich_neighbour_fills_a_dry_station_with_some_loss() {
        let (mut rich, mut dry) = (site(CAPACITY), site(0));
        for _ in 0..1000 {
            share(&mut [([0, 0, 0], &mut rich), ([LINK_RANGE, 0, 0], &mut dry)]);
        }
        // 收到够 NEEDY_BELOW 就停，付出的比收到的多。
        assert_eq!(dry.water, NEEDY_BELOW);
        assert_eq!(CAPACITY - rich.water, dry.water / ARRIVE * SEND);
    }

    #[test]
    fn too_far_or_nothing_to_spare_moves_nothing() {
        let (mut rich, mut far) = (site(CAPACITY), site(0));
        share(&mut [([0, 0, 0], &mut rich), ([LINK_RANGE + 1, 0, 0], &mut far)]);
        assert_eq!((rich.water, far.water), (CAPACITY, 0));
        let (mut half, mut dry) = (site(SPARE_ABOVE), site(0));
        share(&mut [([0, 0, 0], &mut half), ([1, 0, 0], &mut dry)]);
        assert_eq!((half.water, dry.water), (SPARE_ABOVE, 0));
    }
}
