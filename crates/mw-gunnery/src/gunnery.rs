//! 弹药、炮塔和在飞炮弹的总账，以及除开火外的指令。

use crate::angle::Angle;
use crate::flight::Flight;
use crate::mount::Mount;
use crate::scene::HullId;
use crate::spec::{Ammo, Round};
use std::collections::BTreeMap;

/// 炮塔编号，由宿主分配。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TurretId(pub u64);

/// 炮弹编号，按开火顺序递增。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ShellId(pub u64);

/// 炮膛状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breech {
    /// 空膛。
    Empty,
    /// 装填中。
    Loading {
        /// 弹种。
        ammo: Ammo,
        /// 还差几步。
        left: u32,
    },
    /// 可以开火。
    Loaded(Ammo),
}

/// 一座在用的炮塔。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turret {
    /// 所在的船。
    pub hull: HullId,
    /// 拼装结果。
    pub mount: Mount,
    /// 此刻相对静止朝向的回转角。
    pub yaw: Angle,
    /// 此刻仰角。
    pub pitch: Angle,
    /// 正在转向的回转角。
    pub goal_yaw: Angle,
    /// 正在抬向的仰角。
    pub goal_pitch: Angle,
    /// 炮膛。
    pub breech: Breech,
}

impl Turret {
    /// 膛里（含装填中）的那发弹。
    #[must_use]
    pub fn chambered(&self) -> Option<Round> {
        match self.breech {
            Breech::Empty => None,
            Breech::Loading { ammo, .. } | Breech::Loaded(ammo) => Some(Round {
                caliber: self.mount.caliber(),
                ammo,
            }),
        }
    }
}

/// 某种弹药的去向。任何时候 `supplied` 等于其余五项之和。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// 累计补给。
    pub supplied: u64,
    /// 还在弹药库里。
    pub stocked: u64,
    /// 在炮膛里或正在装填。
    pub chambered: u64,
    /// 在飞。
    pub flying: u64,
    /// 已打出并结束飞行。
    pub spent: u64,
    /// 随船一起损失。
    pub lost: u64,
}

/// 指令被拒的原因。被拒的指令什么都不改。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError {
    /// 没有这座炮塔。
    NoTurret,
    /// 编号已被占用。
    Taken,
    /// 超出回转或俯仰范围。
    OutOfArc,
    /// 炮膛不空。
    NotEmpty,
    /// 弹药库里没有这种弹。
    NoAmmo,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Shell {
    pub round: Round,
    pub owner: HullId,
    pub flight: Flight,
    pub age: u32,
    /// 是否已经飞出过本船包围盒；之前不与本船相撞。
    pub clear: bool,
    /// 入水后还能走的格数；`None` 表示还没入水。
    pub water_left: Option<f64>,
}

/// 一局里的全部舰炮状态。
#[derive(Clone, Debug, Default)]
pub struct Gunnery {
    pub(crate) step: u64,
    pub(crate) magazines: BTreeMap<(HullId, Round), u64>,
    pub(crate) turrets: BTreeMap<TurretId, Turret>,
    pub(crate) shells: BTreeMap<ShellId, Shell>,
    pub(crate) next_shell: u64,
    /// 每种弹的累计补给、用掉和损失。
    pub(crate) books: BTreeMap<Round, [u64; 3]>,
}

impl Gunnery {
    /// 空局，停在第 0 步。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 已经推进到第几步。
    #[must_use]
    pub const fn step(&self) -> u64 {
        self.step
    }

    /// 查一座炮塔。
    #[must_use]
    pub fn turret(&self, id: TurretId) -> Option<&Turret> {
        self.turrets.get(&id)
    }

    /// 在飞的炮弹。
    pub fn shells(&self) -> impl Iterator<Item = (ShellId, Round, Flight)> + '_ {
        self.shells.iter().map(|(id, s)| (*id, s.round, s.flight))
    }

    /// 某船弹药库里某种弹的数量。
    #[must_use]
    pub fn stock(&self, hull: HullId, round: Round) -> u64 {
        self.magazines.get(&(hull, round)).copied().unwrap_or(0)
    }

    /// 给某船补给弹药。
    pub fn supply(&mut self, hull: HullId, round: Round, count: u64) {
        *self.magazines.entry((hull, round)).or_default() += count;
        self.books.entry(round).or_default()[0] += count;
    }

    /// 装上一座炮塔，朝向静止位置、仰角为零、空膛。
    ///
    /// # Errors
    ///
    /// 编号已占用时返回 [`CommandError::Taken`]。
    pub fn add_turret(
        &mut self,
        id: TurretId,
        hull: HullId,
        mount: Mount,
    ) -> Result<(), CommandError> {
        if self.turrets.contains_key(&id) {
            return Err(CommandError::Taken);
        }
        let turret = Turret {
            hull,
            mount,
            yaw: 0,
            pitch: 0,
            goal_yaw: 0,
            goal_pitch: 0,
            breech: Breech::Empty,
        };
        self.turrets.insert(id, turret);
        Ok(())
    }

    /// 拆掉或打坏一座炮塔，膛里的弹退回弹药库。
    ///
    /// # Errors
    ///
    /// 没有这座炮塔时返回 [`CommandError::NoTurret`]。
    pub fn remove_turret(&mut self, id: TurretId) -> Result<(), CommandError> {
        self.unload(id)?;
        self.turrets.remove(&id);
        Ok(())
    }

    /// 船沉了：炮塔撤掉，库里和膛里的弹记为损失。已经飞出的弹照常飞。
    pub fn remove_hull(&mut self, hull: HullId) {
        let books = &mut self.books;
        self.turrets.retain(|_, t| {
            if t.hull != hull {
                return true;
            }
            if let Some(round) = t.chambered() {
                books.entry(round).or_default()[2] += 1;
            }
            false
        });
        self.magazines.retain(|(owner, round), count| {
            if *owner != hull {
                return true;
            }
            books.entry(*round).or_default()[2] += *count;
            false
        });
    }

    /// 让炮塔转向给定的回转角（相对静止朝向）和仰角。
    ///
    /// # Errors
    ///
    /// 超出这档口径的射界时返回 [`CommandError::OutOfArc`]。
    pub fn aim(&mut self, id: TurretId, yaw: Angle, pitch: Angle) -> Result<(), CommandError> {
        let turret = self.turrets.get_mut(&id).ok_or(CommandError::NoTurret)?;
        let spec = turret.mount.caliber().spec();
        if !(-spec.half_arc..=spec.half_arc).contains(&yaw)
            || !(spec.min_pitch..=spec.max_pitch).contains(&pitch)
        {
            return Err(CommandError::OutOfArc);
        }
        (turret.goal_yaw, turret.goal_pitch) = (yaw, pitch);
        Ok(())
    }

    /// 从弹药库取一发装填。
    ///
    /// # Errors
    ///
    /// 炮膛不空或没有这种弹时拒绝。
    pub fn load(&mut self, id: TurretId, ammo: Ammo) -> Result<(), CommandError> {
        let turret = self.turrets.get_mut(&id).ok_or(CommandError::NoTurret)?;
        if turret.breech != Breech::Empty {
            return Err(CommandError::NotEmpty);
        }
        let caliber = turret.mount.caliber();
        let stock = self
            .magazines
            .get_mut(&(turret.hull, Round { caliber, ammo }))
            .filter(|n| **n > 0)
            .ok_or(CommandError::NoAmmo)?;
        *stock -= 1;
        turret.breech = Breech::Loading {
            ammo,
            left: caliber.spec().reload_steps,
        };
        Ok(())
    }

    /// 退弹回库；空膛时什么都不做。换弹种先退弹。
    ///
    /// # Errors
    ///
    /// 没有这座炮塔时返回 [`CommandError::NoTurret`]。
    pub fn unload(&mut self, id: TurretId) -> Result<(), CommandError> {
        let turret = self.turrets.get_mut(&id).ok_or(CommandError::NoTurret)?;
        if let Some(round) = turret.chambered() {
            turret.breech = Breech::Empty;
            *self.magazines.entry((turret.hull, round)).or_default() += 1;
        }
        Ok(())
    }

    /// 某种弹药的去向。
    #[must_use]
    pub fn tally(&self, round: Round) -> Tally {
        let [supplied, spent, lost] = self.books.get(&round).copied().unwrap_or_default();
        Tally {
            supplied,
            stocked: self
                .magazines
                .iter()
                .filter(|((_, r), _)| *r == round)
                .map(|(_, n)| n)
                .sum(),
            chambered: self
                .turrets
                .values()
                .filter(|t| t.chambered() == Some(round))
                .count() as u64,
            flying: self.shells.values().filter(|s| s.round == round).count() as u64,
            spent,
            lost,
        }
    }
}
