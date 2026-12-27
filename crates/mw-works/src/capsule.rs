//! 物料胶囊：三档容量，按频道从打包器飞到拆包器，空胶囊再飞回来。

/// 三档胶囊的物品键和装几件，从小到大。
pub const CAPSULES: [(&str, u64); 3] = [
    ("bulk_capsule_t5", 4_096),
    ("bulk_capsule_t6", 16_384),
    ("bulk_capsule_t7", 65_536),
];
/// 一颗胶囊最多装几种货。
pub const KINDS: usize = 32;
/// 同一维度里飞多久，毫秒。
pub const NEAR_MS: u64 = 10_000;
/// 换维度飞多久，毫秒。
pub const FAR_MS: u64 = 60_000;
/// 一台打包器隔多久才能再发一颗，毫秒。
pub const LAUNCH_MS: u64 = 5_000;
/// 拆包每秒几件。
pub const UNPACK_PER_S: u64 = 4_096;

/// 装着 `count` 件货单程要多久：飞过去再拆完。`routed` 是出发那头算好了航线，飞行时间减半。
pub fn trip_ms(same_dimension: bool, routed: bool, count: u64) -> u64 {
    let fly = if same_dimension { NEAR_MS } else { FAR_MS };
    let fly = if routed { fly / 2 } else { fly };
    fly + (count * 1_000).div_ceil(UNPACK_PER_S)
}

/// 要装 `count` 件时用哪一档：够装的里面最小的，都不够就用手头最大的。
/// `have` 是三档各有几颗；一颗都没有为 `None`。
pub fn pick(count: u64, have: [u64; 3]) -> Option<usize> {
    let ready = || (0..CAPSULES.len()).filter(|&i| have[i] > 0);
    let fits = ready().find(|&i| CAPSULES[i].1 >= count);
    fits.or_else(|| ready().next_back())
}

/// 从想要的清单里装满一颗：按清单顺序，装到容量或种类上限为止。
pub fn load(wants: &[(u32, u64)], capacity: u64) -> Vec<(u32, u64)> {
    let mut room = capacity;
    let mut out = Vec::new();
    for &(item, n) in wants.iter().filter(|w| w.1 > 0).take(KINDS) {
        let n = n.min(room);
        if n == 0 {
            break;
        }
        room -= n;
        out.push((item, n));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smallest_capsule_that_fits_goes_first() {
        assert_eq!(pick(4_096, [1, 1, 1]), Some(0));
        assert_eq!(pick(4_097, [1, 1, 1]), Some(1));
        assert_eq!(pick(4_097, [1, 0, 0]), Some(0));
        assert_eq!(pick(1, [0, 0, 2]), Some(2));
        assert_eq!(pick(1, [0; 3]), None);
    }

    #[test]
    fn loading_stops_at_the_capacity_and_the_kind_limit() {
        let packed = load(&[(1, 3_000), (2, 0), (3, 3_000)], 4_096);
        assert_eq!(packed, [(1, 3_000), (3, 1_096)]);
        let many: Vec<_> = (0..40).map(|i| (i, 1)).collect();
        assert_eq!(load(&many, 4_096).len(), KINDS);
    }

    #[test]
    fn crossing_dimensions_takes_longer() {
        assert_eq!(trip_ms(true, false, 4_096), 11_000);
        assert_eq!(trip_ms(false, false, 8_192), 62_000);
        assert_eq!(trip_ms(false, true, 8_192), 32_000);
    }
}
