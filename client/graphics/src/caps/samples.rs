//! 五种现成的输入，给各效果的测试直接用。都是独立写出来的数据，不需要显卡。
use super::{resolve, Channel, Channels, DeviceSupply, Item, Level, PackSupply, Path, Report};
use super::{tier_index, Request};
use crate::voxel::pack::Tier;

/// 一种输入：要什么、包给什么、设备能用什么。
#[derive(Clone, Debug)]
pub struct Sample {
    /// 说的是哪种情况。
    pub name: &'static str,
    /// 玩家要什么。
    pub request: Request,
    /// 光影包给什么。
    pub pack: PackSupply,
    /// 设备能用什么。
    pub device: DeviceSupply,
}

impl Sample {
    /// 逐项结果。
    pub fn report(&self) -> Report {
        resolve(&self.request, &self.pack, &self.device)
    }
}

fn sample(name: &'static str, tier: Tier, pack: PackSupply) -> Sample {
    Sample {
        name,
        request: Request::preset(tier),
        pack,
        device: DeviceSupply::FULL,
    }
}

/// 基础画面。
pub fn basic() -> Sample {
    let pack = PackSupply::built_in(Path::Basic, Tier::Baseline);
    sample("基础画面", Tier::Baseline, pack)
}

/// 分层画法，不追踪光线。
pub fn layered_without_rays() -> Sample {
    let pack = PackSupply::built_in(Path::Layered, Tier::Medium);
    sample("分层无光追", Tier::Medium, pack)
}

/// 分层画法，支持体素光追。
pub fn layered_with_rays() -> Sample {
    let pack = PackSupply::built_in(Path::Layered, Tier::Top);
    sample("支持体素光追", Tier::Top, pack)
}

/// 外部输入，只有处理好的显示颜色。
pub fn external_display_only() -> Sample {
    let most = [(Item::CloudsFog, Level::High), (Item::Water, Level::Medium)];
    let pack = PackSupply::external("只有显示颜色", Channels::NONE, &most);
    sample("外部显示颜色", Tier::High, pack)
}

/// 外部输入，有线性颜色和深度。
pub fn external_linear_and_depth() -> Sample {
    let channels = Channels::of(&[Channel::LinearColor, Channel::Depth, Channel::SunShadow]);
    let most = [
        (Item::Shadows, Level::High),
        (Item::CloudsFog, Level::High),
        (Item::Water, Level::Medium),
    ];
    let pack = PackSupply::external("线性颜色和深度", channels, &most);
    sample("外部线性颜色与深度", Tier::High, pack)
}

/// 轻量画法，低档或标准档。
pub fn lite(tier: Tier) -> Sample {
    sample("轻量画法", tier, PackSupply::built_in(Path::Lite, tier))
}

/// 以上全部，轻量画法取标准档。
pub fn all() -> [Sample; 6] {
    [
        basic(),
        layered_without_rays(),
        layered_with_rays(),
        external_display_only(),
        external_linear_and_depth(),
        lite(Tier::Medium),
    ]
}

/// 一档没有单独改过时的有效参数表，每行一项，写成 `名字 级别`。
pub fn table(tier: Tier) -> String {
    let row = |item: Item| {
        let level = item.spec().preset[tier_index(tier)];
        format!("{} {}\n", item.key(), level.key())
    };
    Item::ALL.into_iter().map(row).collect()
}
