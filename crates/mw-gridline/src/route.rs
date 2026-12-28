//! 从一个间隔沿塔走到对面的间隔。

use crate::{Cell, Coord, Ground, Pos, GANTRY, LOW_SPAN, MAX_TOWERS, RISE, TALL_SPAN};

/// 四个水平方向。
const WAYS: [[Coord; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];

/// 线路为什么还不通。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// 间隔前面没有终端塔。
    NoGantry,
    /// 间隔后面没有开关柜。
    NoSwitchgear,
    /// 开关柜后面没有变压器。
    NoTransformer,
    /// 检修通道被占。
    Blocked,
    /// 某基塔往下找不到下一基（超档距、没对齐，或在直线塔上想拐弯）。
    Broken(Pos),
    /// 末端终端塔前面没有间隔。
    NoFarBay(Pos),
    /// 对面间隔摆得不对。
    FarBay(Pos),
}

/// 一条走通的线。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// 两端的间隔。
    pub bays: [Pos; 2],
    /// 沿途塔的底座，从 `bays[0]` 一端起。
    pub towers: Vec<Pos>,
    /// 两端间隔之间的水平格数。
    pub length: u64,
}

fn step(pos: Pos, way: [Coord; 2], n: Coord) -> Pos {
    [
        pos[0].saturating_add(way[0] * n),
        pos[1],
        pos[2].saturating_add(way[1] * n),
    ]
}

fn up(pos: Pos, n: Coord) -> Pos {
    [pos[0], pos[1].saturating_add(n), pos[2]]
}

/// 这基塔最远能跨多少格：上面摞着同种塔就是高塔。
fn span(ground: &impl Ground, base: Pos) -> Coord {
    if ground.cell(up(base, 1)) == ground.cell(base) {
        TALL_SPAN
    } else {
        LOW_SPAN
    }
}

/// 间隔本身摆得对不对；`away` 是背离线路的方向。
fn fitted(ground: &impl Ground, bay: Pos, away: [Coord; 2]) -> Result<(), Fault> {
    if ground.cell(step(bay, away, 1)) != Cell::Switchgear {
        return Err(Fault::NoSwitchgear);
    }
    if ground.cell(step(bay, away, 2)) != Cell::Transformer {
        return Err(Fault::NoTransformer);
    }
    let side = [away[1], away[0]];
    let clear = (0..3).all(|back| {
        let at = step(bay, away, back);
        ground.cell(step(at, side, 1)) == Cell::Air && ground.cell(step(at, side, -1)) == Cell::Air
    });
    clear.then_some(()).ok_or(Fault::Blocked)
}

/// 沿 `way` 走一档找下一基塔。
fn next(ground: &impl Ground, from: Pos, way: [Coord; 2]) -> Option<Pos> {
    let reach = span(ground, from);
    for n in 1..=reach {
        let flat = step(from, way, n);
        for rise in -RISE..=RISE {
            let at = up(flat, rise);
            let cell = ground.cell(at);
            // 只认塔底：下面还是同种塔的是塔身。
            if cell.is_tower() && ground.cell(up(at, -1)) != cell {
                return (n <= span(ground, at)).then_some(at);
            }
        }
    }
    None
}

/// 从一个间隔往外走到哪了。不看间隔摆得对不对，没走通的线画导线也用它。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walk {
    /// 沿途塔的底座，从出发的间隔一端起；至少一基。
    pub towers: Vec<Pos>,
    /// 走到的对面间隔。
    pub far: Option<Pos>,
    /// 最后一基塔往这个方向找不到下一基；走到终端塔或绕回原处时为 `None`。
    pub open: Option<[Coord; 2]>,
}

/// 从 `bay` 出发沿塔走；前面没有终端塔时为 `None`。
pub fn walk(ground: &impl Ground, bay: Pos) -> Option<Walk> {
    let (mut way, mut tower) = gantry(ground, bay)?;
    let mut towers = vec![tower];
    let stop = |towers, far, open| Some(Walk { towers, far, open });
    while towers.len() <= MAX_TOWERS {
        let turns = [[way[1], way[0]], [-way[1], -way[0]]];
        let found = match ground.cell(tower) {
            Cell::Corner => turns
                .into_iter()
                .find_map(|t| next(ground, tower, t).map(|at| (t, at))),
            _ => next(ground, tower, way).map(|at| (way, at)),
        };
        let Some((heading, at)) = found else {
            return stop(towers, None, Some(way));
        };
        if towers.contains(&at) {
            break;
        }
        (way, tower) = (heading, at);
        towers.push(tower);
        if ground.cell(tower) == Cell::Terminal {
            let far = (1..=GANTRY)
                .map(|n| step(tower, way, n))
                .find(|&at| ground.cell(at) == Cell::Bay);
            return stop(towers, far, None);
        }
    }
    stop(towers, None, None)
}

/// `bay` 前面的终端塔，和朝它的方向。
fn gantry(ground: &impl Ground, bay: Pos) -> Option<([Coord; 2], Pos)> {
    WAYS.iter().find_map(|&way| {
        (1..=GANTRY)
            .map(|n| step(bay, way, n))
            .find(|&at| ground.cell(at) == Cell::Terminal)
            .map(|at| (way, at))
    })
}

/// 从 `bay` 出发走一条线。
pub fn trace(ground: &impl Ground, bay: Pos) -> Result<Line, Fault> {
    let (way, _) = gantry(ground, bay).ok_or(Fault::NoGantry)?;
    fitted(ground, bay, [-way[0], -way[1]])?;
    let Walk { towers, far, .. } = walk(ground, bay).ok_or(Fault::NoGantry)?;
    let end = towers[towers.len() - 1];
    if towers.len() == 1 || ground.cell(end) != Cell::Terminal {
        return Err(Fault::Broken(end));
    }
    let far = far.ok_or(Fault::NoFarBay(end))?;
    // 最后一档的走向决定对面间隔该背向哪边。
    let before = towers[towers.len() - 2];
    let last = [(end[0] - before[0]).signum(), (end[2] - before[2]).signum()];
    fitted(ground, far, last).map_err(|_| Fault::FarBay(far))?;
    let flat = |a: Pos, b: Pos| a[0].abs_diff(b[0]) + a[2].abs_diff(b[2]);
    let spans = towers.windows(2).map(|w| flat(w[0], w[1])).sum::<u64>();
    Ok(Line {
        bays: [bay, far],
        length: flat(bay, towers[0]) + spans + flat(end, far),
        towers,
    })
}
