//! 底座与玩法包生物种类的装配辅助：种类名按登记顺序编号，规格与渲染方块按名称查。

use crate::actors::{WANDERER_KIND, WANDERER_SPEC, WANDERER_TILE_BLOCK};
use crate::pack::{ActorTypeReg, GameplayPack};
use mw_runtime::ActorSpec;
use std::collections::BTreeMap;

pub(crate) struct BuiltActors {
    /// 种类名与规格，按名称排序：新世界的名称表编号与旧注册表冻结后的编号相同，存档字节不变。
    pub kinds: Vec<(String, ActorSpec)>,
    pub tile_blocks: BTreeMap<String, String>,
}

pub(crate) fn build_registry(packs: &[Box<dyn GameplayPack>]) -> Result<BuiltActors, String> {
    let mut regs = vec![ActorTypeReg {
        kind: WANDERER_KIND,
        spec: WANDERER_SPEC,
        tile_block: WANDERER_TILE_BLOCK,
    }];
    regs.push(ActorTypeReg {
        kind: crate::vehicles::BOAT_KIND,
        spec: crate::vehicles::BOAT_SPEC,
        tile_block: crate::vehicles::BOAT_TILE,
    });
    regs.push(ActorTypeReg {
        kind: crate::vehicles::CART_KIND,
        spec: crate::vehicles::CART_SPEC,
        tile_block: crate::vehicles::CART_TILE,
    });
    regs.push(ActorTypeReg {
        kind: crate::village::VILLAGER_KIND,
        spec: crate::village::VILLAGER_SPEC,
        tile_block: crate::village::VILLAGER_TILE,
    });
    regs.push(ActorTypeReg {
        kind: crate::village::WANDERING_TRADER_KIND,
        spec: crate::village::WANDERING_SPEC,
        tile_block: crate::village::WANDERING_TILE,
    });
    regs.push(ActorTypeReg {
        kind: crate::village::PACK_BEAST_KIND,
        spec: crate::village::PACK_BEAST_SPEC,
        tile_block: crate::village::PACK_BEAST_TILE,
    });
    regs.push(ActorTypeReg {
        kind: crate::vehicles::MOUNT_KIND,
        spec: crate::vehicles::MOUNT_SPEC,
        tile_block: crate::vehicles::MOUNT_TILE,
    });
    // 底座四幕主线实体（规格须与决策 0016 及权威服务端 `mainline::combat_boss` 一致）。
    regs.push(ActorTypeReg {
        kind: "base:rift_sentinel",
        spec: ActorSpec {
            half_width_mm: 400,
            height_mm: 1_900,
            speed_mm_s: 3_200,
            residency: mw_runtime::Residency::Persistent,
        },
        tile_block: "base:rift_stone",
    });
    regs.push(ActorTypeReg {
        kind: "base:sanctum_warden",
        spec: ActorSpec {
            half_width_mm: 900,
            height_mm: 2_800,
            speed_mm_s: 2_800,
            residency: mw_runtime::Residency::Persistent,
        },
        tile_block: "base:sanctum_brick",
    });
    // 纯底座生态 7 物种（规格与服务端 `network/src/authority/wildlife/ecology/rules.rs` 一致）。
    for (kind, hw, h, speed, residency, tile_block) in [
        (
            "base:bone_archer",
            320,
            1_900,
            2_400,
            mw_runtime::Residency::Ephemeral,
            "base:sand",
        ),
        (
            "base:farm_fowl",
            240,
            700,
            2_100,
            mw_runtime::Residency::Persistent,
            "base:sand",
        ),
        (
            "base:meadow_cow",
            450,
            1_400,
            1_900,
            mw_runtime::Residency::Persistent,
            "base:clay",
        ),
        (
            "base:meadow_sheep",
            450,
            1_250,
            2_000,
            mw_runtime::Residency::Persistent,
            "base:clay",
        ),
        (
            "base:night_stalker",
            350,
            1_900,
            2_800,
            mw_runtime::Residency::Ephemeral,
            "base:stone",
        ),
        (
            "base:ridge_boar",
            450,
            950,
            2_200,
            mw_runtime::Residency::Persistent,
            "base:dirt",
        ),
        (
            "base:spark_burst",
            350,
            1_700,
            2_600,
            mw_runtime::Residency::Ephemeral,
            "base:leaves",
        ),
    ] {
        regs.push(ActorTypeReg {
            kind,
            spec: ActorSpec {
                half_width_mm: hw,
                height_mm: h,
                speed_mm_s: speed,
                residency,
            },
            tile_block,
        });
    }
    for pack in packs {
        regs.extend(pack.register_actors());
    }
    let mut kinds: Vec<(String, ActorSpec)> = Vec::new();
    let mut tile_blocks = BTreeMap::new();
    for reg in regs {
        if kinds.iter().any(|(k, _)| k == reg.kind) {
            return Err(format!("登记生物种类失败：重复的种类 {}", reg.kind));
        }
        kinds.push((reg.kind.to_owned(), reg.spec));
        tile_blocks.insert(reg.kind.to_owned(), reg.tile_block.to_owned());
    }
    kinds.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(BuiltActors { kinds, tile_blocks })
}
