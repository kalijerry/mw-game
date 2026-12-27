//! 两台设备吃进和吐出的物品。

use mw_endgame::dense_works::{Aim, Material, MATERIALS};

/// 装粉用的粉套。
pub const SLEEVE: &str = "powder_sleeve";
/// 烧结完还烫着的粉套，水冷后再用。
pub const HOT_SLEEVE: &str = "powder_sleeve_hot";

/// 一种原料的各样物品。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Parts {
    pub ordinary: u32,
    pub clean: u32,
    pub blank: u32,
    /// 与 [`Aim::ALL`] 同序；没有设备认的取向没有物品。
    pub cores: [Option<u32>; 3],
}

/// 解析好的宿主编号。
#[derive(Clone, Copy, Debug)]
pub struct DenseIds {
    pub(crate) parts: [Parts; MATERIALS.len()],
    pub(crate) sleeve: u32,
    pub(crate) hot_sleeve: u32,
}

impl DenseIds {
    /// 普通粉的物品键。
    pub fn ordinary(m: &Material) -> String {
        match m.key {
            "iron" | "copper" | "basalt" => format!("{}_dust", m.key),
            // 赤晶本身就是散晶，不用再磨。
            "red_crystal" => m.key.to_owned(),
            key => format!("powder_{key}"),
        }
    }

    /// 压机眼下要的粉。
    pub fn powder(m: &Material, pure: bool) -> String {
        match pure {
            true => format!("clean_{}", m.key),
            false => Self::ordinary(m),
        }
    }

    /// 压好待烧的坯。
    pub fn blank(m: &Material) -> String {
        format!("dense_blank_{}", m.key)
    }

    /// 某个取向的核。
    pub fn core(m: &Material, aim: Aim) -> String {
        let kind = match aim {
            Aim::Storage => "dense",
            Aim::Bearing => "bearing",
            Aim::Thermal => "thermal",
        };
        format!("{kind}_core_{}", m.key)
    }

    /// 把稳定键名换成宿主编号；缺一样就都不开工。
    pub fn resolve(item: impl Fn(&str) -> Option<u32>) -> Option<Self> {
        let mut parts = [Parts::default(); MATERIALS.len()];
        for (p, m) in parts.iter_mut().zip(&MATERIALS) {
            p.ordinary = item(&Self::ordinary(m))?;
            p.clean = item(&Self::powder(m, true))?;
            p.blank = item(&Self::blank(m))?;
            for (core, aim) in p.cores.iter_mut().zip(Aim::ALL) {
                if m.takes(aim) {
                    *core = Some(item(&Self::core(m, aim))?);
                }
            }
        }
        Some(Self {
            parts,
            sleeve: item(SLEEVE)?,
            hot_sleeve: item(HOT_SLEEVE)?,
        })
    }
}
