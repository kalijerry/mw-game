//! 阴影、云雾、水面和材质细节各用哪一级，以及每一级对应的取样次数、贴图尺寸和阴影图。
//!
//! 每一级的数值都取自现成的五档：取样次数在 `shaders/top/steps_*.wgsl`，贴图大小在
//! [`Tier::detail`]，这里不另写一份。没单独改过的项和原来的档位逐字节相同，
//! 只有真的改了某一项才会多编一次管线，不预先编译各种组合。
use super::detail::Detail;
use super::effects::Effects;
use super::pack::{ShaderPack, Tier};
use crate::caps::{resolve, tier_index, DeviceSupply, Item, Level, PackSupply, Request};

mod apply;
#[cfg(test)]
mod tests;

/// 归这里管的四项，顺序与 [`Scene`] 里的一致。
pub const ITEMS: [Item; 4] = [
    Item::Shadows,
    Item::CloudsFog,
    Item::Water,
    Item::MaterialDetail,
];

/// 每一项管着哪几个取样常量，顺序同 [`ITEMS`]。没列出来的跟着档位走。
const STEPS: [&[&str]; 4] = [
    &["SUN_SEARCH", "SUN_TAPS"],
    &[
        "CLOUD_STEPS",
        "CLOUD_SUN_STEPS",
        "CLOUD_SUN_GROW",
        "CLOUD_DRIFT",
        "AIR_STEPS",
        "AIR_CELLS",
        "BEAM_STEPS",
    ],
    &["ECHO_STEPS", "TAPS_WAVE", "PLANAR_STEPS"],
    &[
        "BUMPS",
        "CONTACT_SLICES",
        "CONTACT_STEPS",
        "SMOOTH_STEPS",
        "SMOOTH_SUN_STEPS",
    ],
];

/// 关掉太阳阴影时的阴影图。绑定不能空着，留一个纹素。
const NO_SHADOW: (u32, f32) = (1, 48.);

impl Tier {
    /// 阴影图的边长（纹素）和覆盖半径（格）；基础档没有阴影图。
    pub fn shadow_map(self) -> Option<(u32, f32)> {
        match self {
            Self::Baseline => None,
            Self::Low => Some((1024, 48.)),
            Self::Medium | Self::High | Self::Top => Some((2048, super::shadow::RADIUS)),
        }
    }
}

/// 一个着色器包里这四项各用哪一级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    tier: Tier,
    levels: [Level; ITEMS.len()],
}

impl Scene {
    /// 整档，没有单独改过的项。
    pub fn preset(tier: Tier) -> Self {
        Self {
            tier,
            levels: ITEMS.map(|item| item.spec().preset[tier_index(tier)]),
        }
    }

    /// 某一项用哪一级，不归这里管的为 `None`。
    pub fn level(&self, item: Item) -> Option<Level> {
        let at = ITEMS.iter().position(|i| *i == item)?;
        Some(self.levels[at])
    }

    /// 某一项的数值从哪一档取。没改过就是原来的档位，关掉的取最省的。
    fn source(&self, at: usize) -> Tier {
        if self.levels[at] == Self::preset(self.tier).levels[at] {
            return self.tier;
        }
        match self.levels[at] {
            Level::Off | Level::Low => Tier::Low,
            Level::Medium => Tier::Medium,
            Level::High => Tier::High,
            Level::Top => Tier::Top,
        }
    }

    /// 某一项是不是单独关掉的。基础档本来就没有这些项，不算。
    fn off(&self, item: Item) -> bool {
        self.tier.layered() && self.level(item) == Some(Level::Off)
    }

    /// 贴图大小和射线数。射线数始终跟着档位。
    pub fn detail(&self) -> Detail {
        let [_, clouds, water, _] = [0, 1, 2, 3].map(|at| self.source(at).detail());
        Detail {
            cloud_shrink: clouds.cloud_shrink,
            planar: water.planar,
            ..self.tier.detail()
        }
    }

    /// 近处阴影图的边长和覆盖半径。
    pub fn shadow_map(&self) -> Option<(u32, f32)> {
        if self.off(Item::Shadows) {
            return Some(NO_SHADOW);
        }
        self.source(0).shadow_map()
    }

    /// 画不画太阳阴影。
    pub(super) fn casts_sun(&self) -> bool {
        !self.off(Item::Shadows)
    }

    /// 单独关掉的项要关哪些效果。阴影不在内：那一位连灯影一起关，
    /// 太阳阴影改由 [`Self::casts_sun`] 单独停。
    pub(super) fn hushed(&self, effects: Effects) -> Effects {
        let bits = [
            (Item::CloudsFog, Effects::CLOUDS),
            (Item::Water, Effects::WATER),
            (Item::MaterialDetail, Effects::RELIEF),
        ];
        let off = bits.into_iter().filter(|(item, _)| self.off(*item));
        off.fold(effects, |left, (_, bit)| left.without(bit))
    }

    /// 把着色器里的取样次数从 `self` 换成 `to`，没变的项一个字节都不动。
    fn rewrite(&self, to: &Self, source: &str) -> String {
        let mut out = source.to_owned();
        for (at, names) in STEPS.iter().enumerate() {
            if self.source(at) == to.source(at) {
                continue;
            }
            let table = steps(to.source(at));
            for name in *names {
                if let (Some(new), Some(old)) = (value(table, name), value(&out, name)) {
                    out.replace_range(old, &table[new]);
                }
            }
        }
        out
    }
}

/// 一档的取样次数表。
fn steps(tier: Tier) -> &'static str {
    match tier {
        Tier::Baseline | Tier::Low => include_str!("shaders/top/steps_low.wgsl"),
        Tier::Medium => include_str!("shaders/top/steps_medium.wgsl"),
        Tier::High => include_str!("shaders/top/steps_high.wgsl"),
        Tier::Top => include_str!("shaders/top/steps_top.wgsl"),
    }
}

/// 常量 `name` 的数值写在哪一段。
fn value(source: &str, name: &str) -> Option<std::ops::Range<usize>> {
    let head = format!("const {name} = ");
    let start = source.find(&head)? + head.len();
    Some(start..start + source[start..].find(';')?)
}

impl ShaderPack {
    /// 这四项现在各用哪一级。
    pub fn scene(&self) -> Scene {
        self.scene
    }

    /// 按请求换掉这四项的取样次数和贴图尺寸，其余不变。换档时先套上再交给渲染器，
    /// 只编译一次。基础画面和资源包自带的着色器不能单独调，原样返回。
    #[must_use]
    pub fn fitted(&self, request: &Request) -> Self {
        if !self.caps().deferred {
            return self.clone();
        }
        let report = resolve(request, &PackSupply::of(self), &DeviceSupply::FULL);
        let scene = Scene {
            tier: self.tier,
            levels: ITEMS.map(|item| report.get(item).effective),
        };
        let mut pack = self.clone();
        pack.source = self.scene.rewrite(&scene, &self.source);
        pack.scene = scene;
        pack
    }
}
