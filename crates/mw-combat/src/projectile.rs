//! 投射物规则：弓、弩和箭的出手、飞行与命中。单机和服务端用同一份。
//!
//! 纯整数：位置毫米、速度毫米/秒、按 10 毫秒一小步推进，零头留在状态里，所以一段时间分几次推进结果相同。
//! 重力取物理核心的基准值（[`mw_physics::DEFAULT_BASE_GRAVITY`]）。地形与目标由宿主给出，这里不读世界。

use mw_coord::Coord;
use mw_physics::DEFAULT_BASE_GRAVITY;

/// 一小步的毫秒数。
pub const STEP_MS: u64 = 10;
/// 箭最多飞多久（毫秒），到时消失。
pub const LIFETIME_MS: u64 = 10_000;
/// 查地形时相邻采样点的最大间距（毫米）。
const SAMPLE_MM: i128 = 100;
/// 毫米每格。
const BLOCK_MM: Coord = 1_000;

/// 弓拉满要多久（毫秒）。
pub const BOW_DRAW_MS: u64 = 1_000;
/// 弓至少拉这么久才射得出去。
pub const BOW_MIN_DRAW_MS: u64 = 200;
/// 弩上一次弦要多久（毫秒）。
pub const CROSSBOW_LOAD_MS: u64 = 1_250;
/// 弓刚能出手与拉满时的箭速（毫米/秒）。
const BOW_SPEED: (i64, i64) = (16_000, 48_000);
/// 弩的箭速（毫米/秒）。
const CROSSBOW_SPEED: i64 = 54_000;
/// 压缩炮的弹速（毫米/秒，暂定）。
const CANNON_SPEED: i64 = 48_000;
/// 压缩炮两发之间的间隔（毫秒，暂定）。
pub const CANNON_REPEAT_MS: u64 = 800;

/// 发射器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launcher {
    /// 弓：按住拉弦，松开射出。
    Bow,
    /// 弩：先上弦，之后随时射。
    Crossbow,
    /// 压缩炮：点一下射出一颗压缩弹丸，不用拉弦。
    Cannon,
}

/// 箭的材料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowTier {
    /// 燧石箭。
    Flint,
    /// 青铜箭。
    Bronze,
    /// 钢箭。
    Steel,
    /// 压缩炮的弹丸，打中就碎，不能回收。
    Ball,
}

impl ArrowTier {
    /// 弓拉满时的伤害（暂定，对照木剑 4、铁剑 7）。
    pub const fn damage(self) -> u32 {
        match self {
            Self::Flint => 4,
            Self::Bronze => 5,
            Self::Steel => 7,
            Self::Ball => 8,
        }
    }
}

/// 一次出手：箭速（毫米/秒）与命中伤害。`held_ms` 是弓拉了多久或弩上了多久弦，不够为 `None`。
pub fn release(launcher: Launcher, arrow: ArrowTier, held_ms: u64) -> Option<(i64, u32)> {
    let full = arrow.damage();
    match launcher {
        Launcher::Bow => {
            if held_ms < BOW_MIN_DRAW_MS {
                return None;
            }
            let held = held_ms.min(BOW_DRAW_MS) - BOW_MIN_DRAW_MS;
            let span = BOW_DRAW_MS - BOW_MIN_DRAW_MS;
            let speed = BOW_SPEED.0 + (BOW_SPEED.1 - BOW_SPEED.0) * held as i64 / span as i64;
            let damage = (u64::from(full) * speed as u64 / BOW_SPEED.1 as u64) as u32;
            Some((speed, damage.max(1)))
        }
        Launcher::Crossbow => (held_ms >= CROSSBOW_LOAD_MS).then_some((CROSSBOW_SPEED, full + 2)),
        Launcher::Cannon => Some((CANNON_SPEED, full)),
    }
}

/// 一支在飞的箭。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    /// 箭头位置（毫米）。
    pub pos_mm: [Coord; 3],
    /// 速度（毫米/秒）。
    pub vel_mm_s: [i64; 3],
    /// 不足一毫米的位移（毫米/100）。
    pub rem: [i64; 3],
    /// 已经飞了多久（毫秒）。
    pub age_ms: u64,
    /// 还没凑满一小步的时间（毫秒）。
    pub carry_ms: u64,
}

/// 可以被射中的东西：轴对齐盒子。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotTarget {
    /// 宿主的编号。
    pub id: u64,
    /// 盒子最小角（毫米）。
    pub min_mm: [Coord; 3],
    /// 盒子最大角（毫米）。
    pub max_mm: [Coord; 3],
}

/// 飞行结束的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotEnd {
    /// 射进方块：方块坐标与停住的位置。
    Block {
        /// 被射中的方块。
        cell: [Coord; 3],
        /// 箭头停在哪（进方块前最后一点，毫米）。
        at_mm: [Coord; 3],
    },
    /// 射中目标。
    Target {
        /// 目标编号。
        id: u64,
        /// 命中点（毫米）。
        at_mm: [Coord; 3],
    },
    /// 飞太久了。
    Expired,
}

impl Shot {
    /// 从 `pos_mm` 沿 `dir`（任意长度，零向量则竖直下落）以 `speed_mm_s` 射出。
    pub fn new(pos_mm: [Coord; 3], dir: [i64; 3], speed_mm_s: i64) -> Self {
        let square: u128 = dir
            .iter()
            .map(|&d| u128::from(d.unsigned_abs()).pow(2))
            .sum();
        let len = square.isqrt().max(1) as i128;
        let vel_mm_s = dir.map(|d| (i128::from(d) * i128::from(speed_mm_s) / len) as i64);
        Self {
            pos_mm,
            vel_mm_s,
            rem: [0; 3],
            age_ms: 0,
            carry_ms: 0,
        }
    }

    /// 推进 `dt_ms`。`solid` 说某个方块格挡不挡箭。撞上东西或超时返回原因，之后不要再推进。
    pub fn advance(
        &mut self,
        dt_ms: u64,
        solid: &dyn Fn([Coord; 3]) -> bool,
        targets: &[ShotTarget],
    ) -> Option<ShotEnd> {
        let gravity = (DEFAULT_BASE_GRAVITY * 1_000.0) as i64;
        self.carry_ms = self.carry_ms.saturating_add(dt_ms);
        while self.carry_ms >= STEP_MS {
            self.carry_ms -= STEP_MS;
            self.age_ms += STEP_MS;
            if self.age_ms > LIFETIME_MS {
                return Some(ShotEnd::Expired);
            }
            self.vel_mm_s[1] -= gravity * STEP_MS as i64 / 1_000;
            // 速度(毫米/秒) × 10 毫秒 = 毫米/100。
            let moved: [i64; 3] =
                std::array::from_fn(|i| self.vel_mm_s[i] * STEP_MS as i64 / 10 + self.rem[i]);
            self.rem = moved.map(|m| m % 100);
            let next =
                std::array::from_fn(|i| self.pos_mm[i].saturating_add((moved[i] / 100) as Coord));
            if let Some(end) = hit(self.pos_mm, next, solid, targets) {
                self.pos_mm = match end {
                    ShotEnd::Block { at_mm, .. } | ShotEnd::Target { at_mm, .. } => at_mm,
                    ShotEnd::Expired => next,
                };
                return Some(end);
            }
            self.pos_mm = next;
        }
        None
    }
}

/// 线段上的参数用百万分之一表示。
const ONE: i128 = 1_000_000;

fn point(a: [Coord; 3], b: [Coord; 3], t: i128) -> [Coord; 3] {
    std::array::from_fn(|i| {
        (i128::from(a[i]) + (i128::from(b[i]) - i128::from(a[i])) * t / ONE) as Coord
    })
}

/// 线段进入盒子的最早参数。
fn entry(a: [Coord; 3], b: [Coord; 3], t: &ShotTarget) -> Option<i128> {
    let (mut near, mut far) = (0, ONE);
    for i in 0..3 {
        let (from, d) = (i128::from(a[i]), i128::from(b[i]) - i128::from(a[i]));
        let (lo, hi) = (i128::from(t.min_mm[i]), i128::from(t.max_mm[i]));
        if d == 0 {
            if from < lo || from > hi {
                return None;
            }
            continue;
        }
        let (mut t0, mut t1) = ((lo - from) * ONE / d, (hi - from) * ONE / d);
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        near = near.max(t0);
        far = far.min(t1);
    }
    (near <= far).then_some(near)
}

/// 这一小段上最先碰到什么。
fn hit(
    a: [Coord; 3],
    b: [Coord; 3],
    solid: &dyn Fn([Coord; 3]) -> bool,
    targets: &[ShotTarget],
) -> Option<ShotEnd> {
    let target = targets
        .iter()
        .filter_map(|t| Some((entry(a, b, t)?, t.id)))
        .min();
    let longest = (0..3).map(|i| i128::from(a[i].abs_diff(b[i]))).max();
    let samples = longest.unwrap_or(0) / SAMPLE_MM + 1;
    let mut before = a;
    for k in 1..=samples {
        let t = ONE * k / samples;
        if target.is_some_and(|(at, _)| at <= t) {
            break;
        }
        let p = point(a, b, t);
        let cell = p.map(|v| v.div_euclid(BLOCK_MM));
        if solid(cell) {
            return Some(ShotEnd::Block {
                cell,
                at_mm: before,
            });
        }
        before = p;
    }
    target.map(|(t, id)| ShotEnd::Target {
        id,
        at_mm: point(a, b, t),
    })
}
