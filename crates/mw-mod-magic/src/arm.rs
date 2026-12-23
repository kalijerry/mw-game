//! 注谐机械臂站点：从贴着的箱子取一份配方的材料，逐件摆上贴着的注谐台，再启动注谐。
//!
//! 节拍与耗电取自 `mw-magic::magic_automation_arms`（每件 500 毫秒、每秒 5 能），配方就是注谐台的
//! 配方表。产物照旧进注谐台的出货盘，由管道或搬运臂取走。
//!
//! 臂不碰箱子和注谐台：取料经 `mw_runtime::sites::craft_link`（箱子泵），放料经
//! `mw_runtime::sites::supply_link`，都由宿主办。四个水平邻格里的箱子都可以供料。
//!
//! 站点命令：`next`（换下一种配方，最后回到停机）、`power 0|1`、`crafted 批次`（料取到了）、
//! `done`（刚才那个动作做成了）、`recipe 产物名`（二、三级套用预设卡）。拆除回执 `items:物品,…` 是手里还没放下的料。

use crate::table_craft::{InfusionRecipe, INFUSION_RECIPES};
use mw_runtime::sites::craft_link::BesideChest;
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::supply_link::{Hand, Hands};
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

use crate::tuning::ARM_TIERS;

/// 站点系统与存档域标识。
pub const ARM_ID: &str = "base:infusion_arm";

/// 一份配方按摆放顺序的材料：主材在前，副材按种类连着放，好成对。
pub(crate) fn materials(r: &InfusionRecipe) -> Vec<&'static str> {
    let sides = r
        .sides
        .iter()
        .flat_map(|&(item, n)| std::iter::repeat_n(item, n));
    std::iter::once(r.main).chain(sides).collect()
}

/// 手上这一份：哪个配方、做到第几步、这一步攒了多久。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Job {
    pub(crate) recipe: usize,
    pub(crate) step: usize,
    pub(crate) waited_ms: u64,
}

/// 一台注谐机械臂。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfusionArm {
    pub(crate) tier: u8,
    pub(crate) recipe: Option<usize>,
    pub(crate) job: Option<Job>,
    pub(crate) batch: u32,
    pub(crate) powered: bool,
}

/// 机械臂的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmView {
    /// 选中的配方（产物名），停机为 `None`。
    pub recipe: Option<&'static str>,
    /// 手里还没摆下的件数。
    pub held: usize,
    /// 是否通电。
    pub powered: bool,
    tier: u8,
    job: Option<Job>,
    batch: u32,
}

impl ArmView {
    /// 这一级能不能用布局预设卡。
    pub fn takes_card(&self) -> bool {
        self.tier >= 1
    }
}

impl Powered for ArmView {
    fn demand_per_s(&self) -> u64 {
        if self.recipe.is_some() || self.job.is_some() {
            ARM_TIERS[usize::from(self.tier)].1
        } else {
            0
        }
    }
    fn powered(&self) -> bool {
        self.powered
    }
}

impl Hands for ArmView {
    fn hand(&self) -> Option<Hand> {
        let job = self
            .job
            .filter(|j| self.powered && j.waited_ms >= ARM_TIERS[usize::from(self.tier)].0)?;
        let r = &INFUSION_RECIPES[job.recipe];
        Some(match materials(r).get(job.step) {
            Some(item) => Hand::Put((*item).to_owned()),
            None => Hand::Start(r.id.to_owned()),
        })
    }
}

impl BesideChest for ArmView {
    fn chest_order(&self) -> Option<(Vec<(String, u32)>, (String, u32), u32)> {
        let id = self.recipe.filter(|_| self.powered && self.job.is_none())?;
        let r = INFUSION_RECIPES.iter().find(|r| r.id == id)?;
        let mut inputs = vec![(r.main.to_owned(), 1)];
        inputs.extend(r.sides.iter().map(|&(i, n)| (i.to_owned(), n as u32)));
        // 只取不放：产出件数为零。
        Some((inputs, (r.main.to_owned(), 0), self.batch))
    }
}

impl InfusionArm {
    pub(crate) fn place_ms(&self) -> u64 {
        ARM_TIERS[usize::from(self.tier)].0
    }

    fn held(&self) -> Vec<&'static str> {
        self.job.map_or_else(Vec::new, |j| {
            materials(&INFUSION_RECIPES[j.recipe])
                .into_iter()
                .skip(j.step)
                .collect()
        })
    }
}

impl Site for InfusionArm {
    const ID: &'static str = ARM_ID;
    type View = ArmView;

    fn place(args: &[&str]) -> Result<Self, String> {
        let tier = match args {
            [] | ["1"] => 0,
            ["2"] => 1,
            ["3"] => 2,
            _ => return Err("放置参数应为 [档位 1 至 3]".into()),
        };
        Ok(Self {
            tier,
            recipe: None,
            job: None,
            batch: 0,
            powered: false,
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("next", []) => {
                let next = self.recipe.map_or(0, |i| i + 1);
                self.recipe = (next < INFUSION_RECIPES.len()).then_some(next);
            }
            ("recipe", [id]) if self.tier >= 1 => {
                let found = INFUSION_RECIPES.iter().position(|r| r.id == *id);
                self.recipe = Some(found.ok_or("没有这种配方")?);
            }
            ("power", [on]) => self.powered = parse::<u8>(on)? != 0,
            ("crafted", [batch]) => {
                let recipe = self.recipe.ok_or("机械臂停着")?;
                if self.job.is_some() || parse::<u32>(batch)? != self.batch {
                    return Err("这批料已经取过".into());
                }
                self.batch = self.batch.wrapping_add(1);
                self.job = Some(Job {
                    recipe,
                    step: 0,
                    waited_ms: 0,
                });
            }
            ("done", []) => {
                let job = self.job.as_mut().ok_or("手上没有活")?;
                job.step += 1;
                job.waited_ms = 0;
                // 全部材料之后还有一步启动。
                if job.step > materials(&INFUSION_RECIPES[job.recipe]).len() {
                    self.job = None;
                }
            }
            _ => return Err("不认识的操作或参数".into()),
        }
        Ok(Vec::new())
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        Ok(format!("items:{}", self.held().join(",")).into_bytes())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        let job = self.job.filter(|_| self.powered)?;
        NonZeroU64::new(self.place_ms().saturating_sub(job.waited_ms))
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let (powered, place_ms) = (self.powered, self.place_ms());
        let Some(job) = self
            .job
            .as_mut()
            .filter(|j| powered && j.waited_ms < place_ms)
        else {
            return false;
        };
        job.waited_ms = (job.waited_ms + (to - from)).min(place_ms);
        job.waited_ms == place_ms
    }

    fn view(&self) -> ArmView {
        ArmView {
            recipe: self.recipe.map(|i| INFUSION_RECIPES[i].id),
            held: self.held().len(),
            powered: self.powered,
            tier: self.tier,
            job: self.job,
            batch: self.batch,
        }
    }

    fn encode(&self) -> Vec<u8> {
        crate::arm_codec::encode(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        crate::arm_codec::decode(bytes)
    }
}
