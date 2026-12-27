//! 让样板厂区运转起来：定管道方向、往供料柜放料、推进一段时间，再看成品柜里有没有货。
//!
//! 数据和造型写在同一份文件里：`> 起点 终点` 是一段管往哪边流，`* 坐标 物品 件数` 是开工前放的料，
//! `% 坐标 流体 毫升` 是开工前灌的罐，`! 坐标` 是收成品的柜子，`~ 坐标 航线号` 给港口调度台设航线。`^ 坐标` 是发射台，
//! 有它就推进到火箭加满、开始倒计时。没有 `!` 也没有 `^` 的厂区只是造型，不跑。

use mw_world::{BlockPos, Coord};
use mw_worldgen::FLAT_SURFACE;

/// 从头道工序做到第一批成品要走多久，毫秒；留了一倍余量。
const WARM_MS: u64 = 480_000;
/// 大厂房先要几分钟才吹净，造箭、运上台和加注又要几分钟：等第一枚火箭最多这么久，毫秒。
const ROCKET_MS: u64 = 1_800_000;
/// 等货船和火箭时每隔这么久看一眼。
const GLANCE_MS: u64 = 1_000;

mod served;

/// 厂区的供料、流向和成品柜。
#[derive(Default)]
pub(crate) struct Flow<'a> {
    pub(crate) arrows: Vec<(BlockPos, BlockPos)>,
    goods: Vec<(BlockPos, &'a str, u32)>,
    fluids: Vec<(BlockPos, &'a str, u32)>,
    product: Option<BlockPos>,
    pad: Option<BlockPos>,
    routes: Vec<(BlockPos, u16)>,
    /// 厂房里的设备，用来算在生产的范围。
    pub(crate) machines: Vec<BlockPos>,
    /// 各栋厂房的终端，没出货时用来说清卡在哪。
    pub(crate) terminals: Vec<BlockPos>,
}

fn cell(n: &[Coord]) -> Option<BlockPos> {
    let &[x, y, z] = n else {
        return None;
    };
    Some(BlockPos::new(x, y + FLAT_SURFACE as Coord, z))
}

impl<'a> Flow<'a> {
    /// 里面记的每个位置都照 `moved` 换掉。
    pub(crate) fn shift(&mut self, moved: impl Fn(BlockPos) -> BlockPos) {
        for (from, to) in &mut self.arrows {
            (*from, *to) = (moved(*from), moved(*to));
        }
        let supplies = self.goods.iter_mut().chain(&mut self.fluids);
        supplies.for_each(|s| s.0 = moved(s.0));
        self.routes.iter_mut().for_each(|r| r.0 = moved(r.0));
        for at in self.machines.iter_mut().chain(&mut self.terminals) {
            *at = moved(*at);
        }
        self.product = self.product.map(&moved);
        self.pad = self.pad.map(&moved);
    }

    /// 收下一行；不归这里管的返回 `false`。
    pub(crate) fn take(&mut self, line: &'a str) -> Result<bool, String> {
        let bad = || format!("看不懂的一行：{line}");
        let words: Vec<&str> = line.split(' ').collect();
        let numbers = |from: usize, to: usize| -> Option<Vec<Coord>> {
            words
                .get(from..to)?
                .iter()
                .map(|v| v.parse().ok())
                .collect()
        };
        let at = |from: usize| cell(&numbers(from, from + 3)?);
        match words[0] {
            ">" => {
                let pair = at(1).zip(at(4)).ok_or_else(bad)?;
                self.arrows.push(pair);
            }
            "*" | "%" => {
                let count = words.get(5).and_then(|v| v.parse().ok());
                let (at, count) = at(1).zip(count).ok_or_else(bad)?;
                let list = match words[0] {
                    "%" => &mut self.fluids,
                    _ => &mut self.goods,
                };
                list.push((at, words[4], count));
            }
            "~" => {
                let route = words.get(4).and_then(|v| v.parse().ok());
                self.routes.push(at(1).zip(route).ok_or_else(bad)?);
            }
            "^" => self.pad = Some(at(1).ok_or_else(bad)?),
            "!" => self.product = Some(at(1).ok_or_else(bad)?),
            _ => return Ok(false),
        }
        Ok(true)
    }
}
