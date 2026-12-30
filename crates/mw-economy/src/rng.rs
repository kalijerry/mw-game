//! 确定性抽签函数，供奖励袋按种子与键序列生成可复现的整数结果。
/// 抽签结果的上界（返回值落在 `0..JUDGE_RANGE`）。
pub const JUDGE_RANGE: u32 = 10_000;
/// 按种子与键序列计算 `[0, JUDGE_RANGE)` 范围内的确定性抽签值。
pub fn judge(seed: u64, keys: &[u64]) -> u32 {
    const STEP: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut h = seed;
    for &key in keys {
        let mut z = (h ^ key.wrapping_mul(STEP)).wrapping_add(STEP);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        h = z ^ (z >> 31);
    }
    (h % u64::from(JUDGE_RANGE)) as u32
}
