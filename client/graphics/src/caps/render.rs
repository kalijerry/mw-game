//! 渲染器一侧的入口：收下请求，报告实际情况。
use super::{resolve, Channels, DeviceSupply, Item, Level, PackSupply, Path, Report, Request};
use crate::voxel::pack::Tier;
use crate::voxel::VoxelRenderer;
use crate::Renderer;

impl Renderer {
    /// 记下玩家要的各项画质。只记账，不重建资源；各效果自己来读 [`Self::quality_level`]。
    /// `None` 是当前档位的预设，也是默认值。
    pub fn set_quality_request(&mut self, request: Option<Request>) {
        self.quality_request = request;
    }

    /// 正在用的画质请求。
    pub fn quality_request(&self) -> Request {
        self.quality_request
            .unwrap_or_else(|| Request::preset(self.tier_in_use()))
    }

    /// 某一项该用哪一级，已经算上光影包和设备的限制。
    pub fn quality_level(&self, item: Item) -> Level {
        let pack = self.pack_supply();
        let level = self.quality_request().level(item);
        super::report::one(item, level, &pack, &self.device_supply()).effective
    }

    /// 每项的请求、光影包、设备和场景实际使用情况。
    pub fn quality_report(&self) -> Report {
        let pack = self.pack_supply();
        resolve(&self.quality_request(), &pack, &self.device_supply())
            .observed(|item| self.voxel.is_some() && (item.spec().running)(self))
    }

    /// 正在用的光影包提供什么。
    pub fn pack_supply(&self) -> PackSupply {
        match &self.voxel {
            Some(v) => PackSupply::from_caps(&v.pack_origin, v.caps(), v.tier()),
            None => PackSupply::built_in(Path::Basic, Tier::Baseline),
        }
    }

    /// 当前设备能用哪些通道。打开渲染器时想用的着色器启用失败、现在还停在基础画面上，
    /// 就当附加通道都用不了。
    pub fn device_supply(&self) -> DeviceSupply {
        let failed = |v: &VoxelRenderer| v.fallback().filter(|_| !v.layered()).map(String::from);
        match self.voxel.as_ref().and_then(failed) {
            Some(why) => DeviceSupply {
                channels: Channels::NONE,
                why: Some(why),
            },
            None => DeviceSupply::FULL,
        }
    }

    fn tier_in_use(&self) -> Tier {
        self.voxel.as_ref().map_or(Tier::Baseline, |v| v.tier())
    }
}
