//! 方块到厂房部件的对照表。名称与数值由内容层决定。

use std::collections::{BTreeMap, BTreeSet};

use mw_enclosure::Shell;
use mw_machine::{ItemId, Recipe};
use mw_plant_hall::{Capability, HallType};
use mw_plant_line::Res;
use mw_plant_parts::{Module, Piece, Rigs, Role, Span};
use mw_world::{BlockId, BlockPos};

use crate::view::PortKind;

/// 一种厂内设备；由组件拼成时，这里说的是它的工位。
#[derive(Clone, Debug)]
pub struct DeviceSpec {
    /// 属于哪种厂房，值是 [`Catalog::halls`] 的下标；放在别种厂房里不算数。
    pub hall: usize,
    /// 设备型号，同型号同配方合成一组。
    pub model: String,
    /// 配方；速度取第 0 档。
    pub recipe: Recipe,
    /// 同一台设备还能轮着做的别的配方，换做时要花换型时间。编号不能和 `recipe` 重复。
    pub also: Vec<Recipe>,
    /// 首个产出是否按开工时的洁净度定片数。
    pub graded: bool,
    /// 检测工位的精度档位。未安装量具的工序只看洁净度。
    pub precision: Option<u8>,
    /// 这条配方有没有工艺窗口（`mw_process_window`）。有窗口时首个产出按工艺卡定件数，
    /// 耗时和用电随卡的主方向变。
    pub window: bool,
    /// 换代工位：装进来要先试产。
    pub trial: bool,
    /// 分级设备没达到满产时，少出的件数换成哪种可回收废料；`None` 表示不返还。
    pub scrap: Option<ItemId>,
    /// 旁边要挨着哪些配套组件才开工；空着表示这一块就是整台。
    pub modules: Vec<Module>,
}

impl Catalog {
    /// 从所有设备的配方里拿掉一种产物，给不要这种产物的版本用。
    pub(crate) fn drop_output(&mut self, item: ItemId) {
        for d in &mut self.devices {
            for r in std::iter::once(&mut d.recipe).chain(&mut d.also) {
                r.outputs.retain(|o| o.0 != item);
            }
        }
    }
}

impl DeviceSpec {
    /// 这台设备做的全部配方，主配方在前。
    pub fn recipes(&self) -> impl Iterator<Item = &Recipe> {
        std::iter::once(&self.recipe).chain(&self.also)
    }
}

/// 一个方块在厂房里的作用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 外壳：墙、顶、地板。
    Wall,
    /// 门，开关两种外观各是一个方块。
    Door {
        /// 是否开着。
        open: bool,
    },
    /// 厂房终端，放在厂房内部；值是 [`Catalog::halls`] 的下标。
    Terminal(usize),
    /// 提供能力点。`shell` 为真表示本身也是外壳（如过滤单元）。
    Provider {
        /// 能力。
        capability: Capability,
        /// 点数。
        amount: u64,
        /// 是否算外壳。
        shell: bool,
    },
    /// 嵌在外壳里的出入口或能量口。
    Port(PortKind),
    /// 内部设备；值是 [`Catalog::devices`] 的下标。
    Device(usize),
    /// 设备的配套组件，各种厂房共用。
    Module(Module),
}

/// 宿主装配好的对照表。
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    /// 方块到部件。
    pub parts: BTreeMap<BlockId, Part>,
    /// 厂房类型。
    pub halls: Vec<HallType>,
    /// 设备表。
    pub devices: Vec<DeviceSpec>,
    /// 占多格的设备与组件各占多大，每个朝向一项；没列的按一格算。
    pub spans: BTreeMap<BlockId, Span>,
    /// 废水一类的产物：厂里没有收它的出料口时直接排掉，不耽误设备；装了出料口就得接走。
    pub drains: BTreeSet<Res>,
    /// 做长件的设备，值是 [`Catalog::devices`] 的下标；见 [`crate::lane`]。
    pub long: BTreeSet<usize>,
    /// 放射线的设备，值是 [`Catalog::devices`] 的下标；见 [`crate::exclusion`]。
    pub isolated: BTreeSet<usize>,
    /// 敞开处理粉料的工序（下标同 `devices`），离 `hot` 里的工序近了停工。
    pub dusty: BTreeSet<usize>,
    /// 粉尘工序要避开的工序：熔炼、热压、窑炉和精加工。
    pub hot: BTreeSet<usize>,
    /// 一开工就震地的锻压工序。
    pub shaking: BTreeSet<usize>,
    /// 要离 `shaking` 够远的精密工序。
    pub sensitive: BTreeSet<usize>,
    /// 快洗工位按所用水质能达到的洁净度上限。
    pub rinse_limits: BTreeMap<String, u8>,
}

impl Catalog {
    /// 方块的部件；普通方块返回 `None`。
    pub fn part(&self, block: BlockId) -> Option<Part> {
        self.parts.get(&block).copied()
    }

    /// 给这些设备和配套分组；`off` 是关着的控制柜。
    pub(crate) fn rigs(
        &self,
        pieces: &BTreeMap<BlockPos, BlockId>,
        off: &BTreeSet<BlockPos>,
    ) -> Rigs {
        let piece = |(&pos, block): (&BlockPos, &BlockId)| {
            let role = match self.part(*block)? {
                Part::Device(tag) => Role::Station {
                    tag,
                    needs: self.devices.get(tag).map_or(&[], |d| &d.modules),
                },
                Part::Module(kind) => Role::Module(kind),
                _ => return None,
            };
            let span = self.spans.get(block).copied().unwrap_or_default();
            Some((pos, Piece { span, role }))
        };
        Rigs::assemble(pieces.iter().filter_map(piece), off)
    }

    /// 成形检测用的分类。
    pub fn shell(&self, block: BlockId) -> Shell {
        match self.part(block) {
            Some(Part::Wall | Part::Port(_) | Part::Provider { shell: true, .. }) => Shell::Wall,
            Some(Part::Door { .. }) => Shell::Door,
            _ => Shell::Open,
        }
    }
}
