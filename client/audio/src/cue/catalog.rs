//! 内置音效清单与中文显示名，供静音列表、试听与完整性校验使用。

use super::{MachineNoise, Sound, Surface};
use crate::Channel;

/// 一条内置音效的静态元数据，供单独静音列表等界面展示。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundInfo {
    /// 规范化命名空间 ID，如 `base:step.stone`。
    pub id: String,
    /// 兼容旧资源表的短键名，如 `step.stone`。
    pub key: String,
    /// 所属混音通道。
    pub channel: Channel,
    /// 面向玩家的中文名，如“脚步（石头）”。
    pub name: String,
}

impl Surface {
    /// 全部方块材质类别。
    pub const ALL: [Self; 8] = [
        Self::Stone,
        Self::Dirt,
        Self::Grass,
        Self::Sand,
        Self::Wood,
        Self::Metal,
        Self::Glass,
        Self::Water,
    ];

    /// 材质的中文名。
    pub fn name(self) -> &'static str {
        match self {
            Self::Stone => "石头",
            Self::Dirt => "泥土",
            Self::Grass => "草地",
            Self::Sand => "沙子",
            Self::Wood => "木头",
            Self::Metal => "金属",
            Self::Glass => "玻璃",
            Self::Water => "水",
        }
    }

    /// 按键名解析材质类别。
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "stone" => Some(Self::Stone),
            "dirt" => Some(Self::Dirt),
            "grass" => Some(Self::Grass),
            "sand" => Some(Self::Sand),
            "wood" => Some(Self::Wood),
            "metal" => Some(Self::Metal),
            "glass" => Some(Self::Glass),
            "water" => Some(Self::Water),
            _ => None,
        }
    }
}

impl Sound {
    /// 给玩家看的中文名（穷举匹配，新增变体漏写中文名会在编译期失败）。
    pub fn name(self) -> String {
        match self {
            Self::Step(s) => format!("脚步（{}）", s.name()),
            Self::Dig(s) => format!("挖掘（{}）", s.name()),
            Self::Break(s) => format!("破坏（{}）", s.name()),
            Self::Place(s) => format!("放置（{}）", s.name()),
            Self::Land => "落地".into(),
            Self::Splash => "入水".into(),
            Self::SplashOut => "出水".into(),
            Self::Swim => "游泳".into(),
            Self::Hurt => "受伤".into(),
            Self::Drown => "溺水".into(),
            Self::Death => "死亡".into(),
            Self::Eat => "进食".into(),
            Self::Click => "界面点击".into(),
            Self::ClickBack => "界面返回".into(),
            Self::ClickTab => "界面切页".into(),
            Self::ClickToggle => "界面开关".into(),
            Self::ClickDenied => "界面禁用".into(),
            Self::ClickTick => "滑条刻度".into(),
            Self::Rain => "雨声".into(),
            Self::Thunder => "雷声".into(),
            Self::Horn => "蜂鸣器".into(),
            Self::Bell => "青铜钟".into(),
            Self::Turbine => "汽轮机".into(),
            Self::Machine(noise) => noise.name().into(),
            Self::Blast => "近处爆炸".into(),
            Self::BlastFar => "远处爆炸".into(),
        }
    }

    /// 全部内置音效枚举值，按稳定展示顺序排列。
    pub fn all() -> Vec<Self> {
        let mut out = Vec::with_capacity(Surface::ALL.len() * 4 + MachineNoise::ALL.len() + 21);
        for s in Surface::ALL {
            out.push(Self::Step(s));
        }
        for s in Surface::ALL {
            out.push(Self::Dig(s));
        }
        for s in Surface::ALL {
            out.push(Self::Break(s));
        }
        for s in Surface::ALL {
            out.push(Self::Place(s));
        }
        out.extend([
            Self::Land,
            Self::Splash,
            Self::SplashOut,
            Self::Swim,
            Self::Hurt,
            Self::Drown,
            Self::Death,
            Self::Eat,
            Self::Click,
            Self::ClickBack,
            Self::ClickTab,
            Self::ClickToggle,
            Self::ClickDenied,
            Self::ClickTick,
            Self::Rain,
            Self::Thunder,
            Self::Horn,
            Self::Bell,
            Self::Turbine,
        ]);
        out.extend(MachineNoise::ALL.into_iter().map(Self::Machine));
        out.extend([Self::Blast, Self::BlastFar]);
        out
    }

    /// 按短键名（如 `step.stone`）解析内置音效。
    pub fn from_key(key: &str) -> Option<Self> {
        if let Some(tail) = key.strip_prefix("step.") {
            return Surface::from_key(tail).map(Self::Step);
        }
        if let Some(tail) = key.strip_prefix("dig.") {
            return Surface::from_key(tail).map(Self::Dig);
        }
        if let Some(tail) = key.strip_prefix("break.") {
            return Surface::from_key(tail).map(Self::Break);
        }
        if let Some(tail) = key.strip_prefix("place.") {
            return Surface::from_key(tail).map(Self::Place);
        }
        if let Some(tail) = key.strip_prefix("machine.") {
            return MachineNoise::ALL
                .into_iter()
                .find(|n| n.key() == tail)
                .map(Self::Machine);
        }
        match key {
            "land" => Some(Self::Land),
            "splash" => Some(Self::Splash),
            "splash_out" => Some(Self::SplashOut),
            "swim" => Some(Self::Swim),
            "hurt" => Some(Self::Hurt),
            "drown" => Some(Self::Drown),
            "death" => Some(Self::Death),
            "eat" => Some(Self::Eat),
            "click" => Some(Self::Click),
            "click.back" => Some(Self::ClickBack),
            "click.tab" => Some(Self::ClickTab),
            "click.toggle" => Some(Self::ClickToggle),
            "click.denied" => Some(Self::ClickDenied),
            "click.tick" => Some(Self::ClickTick),
            "rain" => Some(Self::Rain),
            "thunder" => Some(Self::Thunder),
            "horn" => Some(Self::Horn),
            "bell" => Some(Self::Bell),
            "turbine" => Some(Self::Turbine),
            "blast.near" => Some(Self::Blast),
            "blast.far" => Some(Self::BlastFar),
            _ => None,
        }
    }

    /// 按规范化命名空间 ID（如 `base:step.stone`）解析内置音效。
    pub fn from_id(id: &str) -> Option<Self> {
        id.strip_prefix("base:").and_then(Self::from_key)
    }
}

/// 返回全部内置音效的完整清单（含稳定 ID、短键名、通道与中文显示名）。
pub fn all_sounds() -> Vec<SoundInfo> {
    Sound::all()
        .into_iter()
        .map(|s| SoundInfo {
            id: s.id(),
            key: s.key(),
            channel: s.channel(),
            name: s.name(),
        })
        .collect()
}
