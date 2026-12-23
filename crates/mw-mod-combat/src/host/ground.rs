//! 宿主给出的地面读数：规则库不认识具体世界，只问某格是否固体、液体与光照。
use mw_runtime::coord;
use mw_runtime::Coord;

pub use mw_behavior::Cell;

/// 宿主的地面读数。
pub trait Ground {
    /// 一格的属性；所在区块未加载时为 `None`。
    fn cell(&self, pos: [Coord; 3]) -> Option<Cell>;
    /// 一格的有效光照（天光已扣天气，与方块光取大），范围 0 到 15。
    fn light(&self, pos: [Coord; 3]) -> u8;
    /// 脚位是否在天然洞穴里（天光照不到，脚下和头顶都是原生岩石）。默认不是。
    fn cavern(&self, _feet: [Coord; 3]) -> bool {
        false
    }
    /// 这一格是否会让头部卡在其中的敌怪窒息。
    ///
    /// 默认按整格固体非液体判定；单机与服务端宿主覆盖它以对齐玩家窒息口径（`solid && opaque`），
    /// 排除玻璃、树叶、栅栏、单层半砖、楼梯、流体、空气与未加载区块。
    fn suffocates(&self, pos: [Coord; 3]) -> bool {
        self.cell(pos)
            .is_some_and(|c| c.solid && !c.liquid && c.top_mm >= 1_000)
    }
}

/// 在 `x`、`z` 这一列里找可站立的脚位，规则见 [`mw_behavior::standable_feet`]。
pub fn standable_feet(
    g: &dyn Ground,
    x: Coord,
    z: Coord,
    top_y: Coord,
    depth: i32,
) -> Option<[Coord; 3]> {
    mw_behavior::standable_feet(&|p| g.cell(p), x, z, top_y, depth)
}

/// 同 [`standable_feet`]，返回脚踩着的实际高度，毫米。
pub fn standable_mm(g: &dyn Ground, x: Coord, z: Coord, top_y: Coord, depth: i32) -> Option<Coord> {
    mw_behavior::standable_mm(&|p| g.cell(p), x, z, top_y, depth)
}

/// 脚位 `feet` 头顶是否露天：头上方 `height` 格内没有固体或液体（未加载的格不当作遮挡）。
/// 刷怪用它认出地表落点；头顶被遮住的空腔另由 [`Ground::cavern`] 判定。
pub fn open_above(g: &dyn Ground, feet: [Coord; 3], height: i32) -> bool {
    (2..2 + height).all(|dy| {
        g.cell([feet[0], feet[1] + coord(dy), feet[2]])
            .is_none_or(|c| !c.solid && !c.liquid)
    })
}

/// 夜里敌怪判暗用的天光扣减：露天天光降到 3，不超过刷怪的亮度上限。
pub const NIGHT_SKY_PENALTY: u8 = 12;

/// 刷怪读天光时用的扣减：取天气扣减与夜间扣减的较大者。
/// 没有它，露天地表永远是亮的，怪只会在洞里刷。
pub fn sky_penalty(weather_penalty: u8, is_night: bool) -> u8 {
    if is_night {
        weather_penalty.max(NIGHT_SKY_PENALTY)
    } else {
        weather_penalty
    }
}

/// 两点（毫米）之间的视线是否畅通：沿线每 500 毫米取一格，碰到固体就算被挡。
/// 未加载的格不当作遮挡，端点所在的格也不查（脚和眼睛可以贴着墙）。
pub fn line_clear(g: &dyn Ground, from_mm: [i64; 3], to_mm: [i64; 3]) -> bool {
    let d = [0, 1, 2].map(|k| (to_mm[k] - from_mm[k]) as f64);
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let steps = (len / 500.0).ceil() as i64;
    let cell_of = |p: [f64; 3]| p.map(|v| (v / 1_000.0).floor() as Coord);
    let (first, last) = (
        cell_of(from_mm.map(|v| v as f64)),
        cell_of(to_mm.map(|v| v as f64)),
    );
    (1..steps).all(|i| {
        let t = i as f64 / steps as f64;
        let at = [0, 1, 2].map(|k| from_mm[k] as f64 + d[k] * t);
        let c = cell_of(at);
        let over = |top: i32| at[1] >= c[1] as f64 * 1_000.0 + f64::from(top);
        c == first
            || c == last
            || g.cell(c)
                .is_none_or(|cell| !cell.solid || over(cell.top_mm))
    })
}
