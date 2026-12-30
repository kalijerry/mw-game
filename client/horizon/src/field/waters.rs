//! 以二维滑动窗口统计水色和盖住的面积。

use std::sync::OnceLock;

use super::AROUND;

const WINDOW: usize = 2 * AROUND + 1;
const COUNTS: usize = WINDOW * WINDOW + 1;
// 每 10 位记录一个计数。先移入再移出时最多 29×30 格，不会向相邻计数进位。
const BITS: usize = 10;
const MASK: u64 = (1 << BITS) - 1;
const INCREMENT: [u64; 5] = [
    0,
    1,
    1 + (1 << BITS),
    1 + (1 << (2 * BITS)),
    1 + (1 << (3 * BITS)),
];

fn fractions() -> &'static [u8] {
    static TABLE: OnceLock<Vec<u8>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = vec![0; COUNTS * COUNTS];
        for total in 1..COUNTS {
            for n in 0..=total {
                // 保留原有浮点计算顺序和舍入，避免半整数边界变化。
                table[total * COUNTS + n] = (n as f32 / total as f32 * 255.).round() as u8;
            }
        }
        table
    })
}

fn account<const ADD: bool>(columns: &mut [u64], tones: &[u8]) {
    for (column, &tone) in columns.iter_mut().zip(tones) {
        let n = INCREMENT[tone as usize];
        if ADD {
            *column += n;
        } else {
            *column -= n;
        }
    }
}

/// 四周图外的格子不计入面积。分别统计水面总数和第 1 到 3 种水色。
pub(super) fn around(
    tones: &[u8],
    side: usize,
    radius: usize,
    expired: &impl Fn() -> bool,
) -> Option<Vec<[u8; 4]>> {
    debug_assert!(radius <= AROUND);
    let parts = fractions();
    let mut vertical = vec![0; side + 2 * radius];
    let row = |z| &tones[z * side..(z + 1) * side];
    let span = |i: usize| (i.saturating_sub(radius), (i + radius + 1).min(side));
    let widths: Vec<_> = (0..side)
        .map(|x| {
            let (lo, hi) = span(x);
            hi - lo
        })
        .collect();
    for z in 0..radius.min(side) {
        account::<true>(&mut vertical[radius..radius + side], row(z));
    }
    let mut out = Vec::with_capacity(tones.len());
    for z in 0..side {
        if z % 32 == 0 && expired() {
            return None;
        }
        let (lo, hi) = span(z);
        let actual = &mut vertical[radius..radius + side];
        if z + radius < side {
            account::<true>(actual, row(z + radius));
        }
        let mut sum: u64 = vertical[..2 * radius].iter().sum();
        let entering = &vertical[2 * radius..];
        for ((&add, &remove), &width) in entering.iter().zip(&vertical).zip(&widths) {
            sum += add;
            let wet = (sum & MASK) as usize;
            let ratio = &parts[wet * COUNTS..][..COUNTS];
            let count = |k| ((sum >> (k * BITS)) & MASK) as usize;
            let area = (hi - lo) * width;
            out.push([
                ratio[count(1)],
                ratio[count(2)],
                ratio[count(3)],
                parts[area * COUNTS + wet],
            ]);
            sum -= remove;
        }
        if z >= radius {
            account::<false>(&mut vertical[radius..radius + side], row(z - radius));
        }
    }
    Some(out)
}
