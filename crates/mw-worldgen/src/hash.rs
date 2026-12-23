//! 稳定的整数散列与种子转换。结果只取决于输入，与平台、线程、调用顺序无关。

/// 旧版（v1）基础生成器版本。缺失 `generator.version` 的旧档固定回退到此版本。
pub const LEGACY_GENERATOR_VERSION: u32 = 1;

/// 生成器版本。算法或参数的任何不兼容改动都要递增。
pub const GENERATOR_VERSION: u32 = 2;

/// 盐值段（v2 冻结）：地表地貌省与 3D 地貌原型（避开 `trees.rs` 的 `0x501..=0x503` 及全部既有段）。
pub const SALT_PROVINCE_RANGE: std::ops::RangeInclusive<u32> = 0xD00..=0xDFF;

/// 盐值段（v2 冻结）：地下地质域、连通图与洞穴原型。
pub const SALT_CAVE_ZONE_RANGE: std::ops::RangeInclusive<u32> = 0xE00..=0xEFF;

/// 盐值段（v2 冻结）：共享入口契约 `PortalSpec` 与交叉校验。
pub const SALT_PORTAL_RANGE: std::ops::RangeInclusive<u32> = 0xF00..=0xF3F;

fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 由指定生成器版本、种子、用途标识和三个整数坐标得到 64 位散列。
pub fn hash3_versioned(version: u32, seed: i64, purpose: u32, x: i64, y: i64, z: i64) -> u64 {
    let mut h = mix64(seed as u64 ^ ((u64::from(purpose) << 32) | u64::from(version)));
    h = mix64(h ^ x as u64);
    h = mix64(h ^ y as u64);
    mix64(h ^ z as u64)
}

/// 由指定生成器版本、种子、用途标识和两个水平坐标得到 64 位散列。
pub fn hash2_versioned(version: u32, seed: i64, purpose: u32, x: i64, z: i64) -> u64 {
    hash3_versioned(version, seed, purpose, x, 0, z)
}

/// 散列的中间状态：逐个吃进坐标。相邻格点的前几个坐标相同，可以共用前面几步。
/// 依次吃进 x、y、z 与 [`hash3`] 结果相同。
#[derive(Clone, Copy)]
pub(crate) struct Partial(u64);

impl Partial {
    /// 按指定生成器版本构造散列中间状态。
    pub(crate) fn new_versioned(version: u32, seed: i64, purpose: u32) -> Self {
        let tag = (u64::from(purpose) << 32) | u64::from(version);
        Partial(mix64(seed as u64 ^ tag))
    }

    /// 按 [`LEGACY_GENERATOR_VERSION`] 构造散列中间状态，确保 v1 路径逐格不变。
    pub fn new(seed: i64, purpose: u32) -> Self {
        Self::new_versioned(LEGACY_GENERATOR_VERSION, seed, purpose)
    }

    pub fn with(self, v: i64) -> Self {
        Partial(mix64(self.0 ^ v as u64))
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

/// 按 [`LEGACY_GENERATOR_VERSION`] 由种子、用途标识和三个整数坐标得到 64 位散列。
///
/// 新版 v2 算法须显式调用 [`hash3_versioned`] 并传入 [`GENERATOR_VERSION`]。
pub fn hash3(seed: i64, purpose: u32, x: i64, y: i64, z: i64) -> u64 {
    hash3_versioned(LEGACY_GENERATOR_VERSION, seed, purpose, x, y, z)
}

/// 按 [`LEGACY_GENERATOR_VERSION`] 由种子、用途标识和两个水平坐标得到 64 位散列。
pub fn hash2(seed: i64, purpose: u32, x: i64, z: i64) -> u64 {
    hash3(seed, purpose, x, 0, z)
}

/// 取 0..n 的均匀整数（n > 0）。
pub fn below(h: u64, n: u64) -> u64 {
    ((u128::from(h) * u128::from(n)) >> 64) as u64
}

/// 文字种子转换为 64 位整数，使用 FNV-1a。纯数字按十进制整数解析，越界返回 `None`。
pub fn seed_from_text(text: &str) -> Option<i64> {
    let t = text.trim();
    let digits = t.strip_prefix('-').unwrap_or(t);
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        return t.parse::<i64>().ok();
    }
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for b in t.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    Some(h as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_pure_and_sensitive() {
        assert_eq!(hash2(7, 1, 3, -4), hash2(7, 1, 3, -4));
        assert_ne!(hash2(7, 1, 3, -4), hash2(7, 2, 3, -4));
        assert_ne!(hash2(7, 1, 3, -4), hash2(7, 1, -4, 3));
    }

    #[test]
    fn partial_hash_matches_the_whole() {
        let p = Partial::new(-9, 5).with(-3).with(12).with(7);
        assert_eq!(p.value(), hash3(-9, 5, -3, 12, 7));
    }

    #[test]
    fn below_stays_in_range() {
        for i in 0..1000 {
            assert!(below(hash2(1, 1, i, 0), 7) < 7);
        }
    }

    #[test]
    fn text_seed_rules() {
        assert_eq!(seed_from_text("-17"), Some(-17));
        assert_eq!(seed_from_text("9223372036854775807"), Some(i64::MAX));
        assert_eq!(seed_from_text("9223372036854775808"), None);
        assert_eq!(seed_from_text("hello"), seed_from_text(" hello "));
        assert_ne!(seed_from_text("hello"), seed_from_text("world"));
    }

    #[test]
    fn versioned_hash_matches_v1_and_separates_versions() {
        assert_eq!(
            hash3_versioned(LEGACY_GENERATOR_VERSION, 42, 7, -3, 12, 9),
            hash3(42, 7, -3, 12, 9)
        );
        assert_eq!(
            hash2_versioned(LEGACY_GENERATOR_VERSION, 42, 7, -3, 9),
            hash2(42, 7, -3, 9)
        );
        assert_eq!(
            Partial::new_versioned(LEGACY_GENERATOR_VERSION, 42, 7)
                .with(-3)
                .with(12)
                .with(9)
                .value(),
            hash3(42, 7, -3, 12, 9)
        );
        assert_ne!(
            hash3_versioned(LEGACY_GENERATOR_VERSION, 42, 7, -3, 12, 9),
            hash3_versioned(GENERATOR_VERSION, 42, 7, -3, 12, 9)
        );
        assert_ne!(
            hash2_versioned(LEGACY_GENERATOR_VERSION, 42, 7, -3, 9),
            hash2_versioned(GENERATOR_VERSION, 42, 7, -3, 9)
        );
    }

    #[test]
    fn frozen_salt_ranges_do_not_collide_with_legacy_salts() {
        let legacy: [std::ops::RangeInclusive<u32>; 12] = [
            0x100..=0x1FF,
            0x200..=0x2FF,
            0x300..=0x3FF,
            0x400..=0x4FF,
            0x501..=0x503,
            0x600..=0x6FF,
            0x700..=0x7FF,
            0x800..=0x8FF,
            0x900..=0x9FF,
            0xA00..=0xAFF,
            0xB00..=0xBFF,
            0xC00..=0xCFF,
        ];
        let frozen = [
            SALT_PROVINCE_RANGE.clone(),
            SALT_CAVE_ZONE_RANGE.clone(),
            SALT_PORTAL_RANGE.clone(),
        ];
        let overlap = |a: &std::ops::RangeInclusive<u32>, b: &std::ops::RangeInclusive<u32>| {
            a.start() <= b.end() && b.start() <= a.end()
        };
        for (i, f) in frozen.iter().enumerate() {
            for l in &legacy {
                assert!(!overlap(f, l), "{f:?} overlaps legacy {l:?}");
            }
            for other in &frozen[i + 1..] {
                assert!(!overlap(f, other), "{f:?} overlaps {other:?}");
            }
        }
    }
}
