//! 精细化宿主岩分类、保护方块判定与接触交代夕卡岩边界检测。
//!
//! 取代仅依赖 `Palette::is_rock()` 的粗粒度筛选，同时严格保护
//! 晶洞外壳、喷口烧结岩、晶簇、菌架、洞穴树根及空气/流体/基岩。

use crate::access::ChunkAccess;
use crate::palette::{BlockId, Palette};
use crate::v2_dispatch::CaveBlocksV2;

/// 精细化宿主岩大类（决定矿脉共生倾向与替换权限）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostRockKind {
    /// 碳酸盐岩（灰岩、钙华岩）：利于铅-锌-银与夕卡岩矿囊。
    Carbonate = 0,
    /// 深层硅酸盐岩（深层岩）：利于铁/硫/钨/铀深部矿脉。
    DeepSilicate = 1,
    /// 基性/火山岩（冷凝玄武岩、玄武岩柱、喷口烧结岩）：利于镍/铬/铜。
    Basaltic = 2,
    /// 砂屑/蒸发岩（砂岩、岩盐、红页岩）：利于石英/铜/砂金。
    Sandstone = 3,
    /// 常规花岗/沉积围岩（普通岩石、苔石）。
    Standard = 4,
    /// 非矿脉宿主（空气、流体、基岩、保护装饰块等）。
    Other = 5,
}

/// 判定方块在给定可选 `CaveBlocksV2` 槽位下的宿主岩类别。
pub fn classify_host(p: &Palette, opt: Option<&CaveBlocksV2>, id: BlockId) -> HostRockKind {
    if is_protected_block(p, opt, id) {
        return HostRockKind::Other;
    }
    if id == p.decor.limestone || opt.is_some_and(|b| b.travertine == Some(id)) {
        return HostRockKind::Carbonate;
    }
    if id == p.lava.basalt || opt.is_some_and(|b| b.basalt_column == Some(id)) {
        return HostRockKind::Basaltic;
    }
    if id == p.decor.deep_stone {
        return HostRockKind::DeepSilicate;
    }
    if id == p.decor.sandstone
        || opt.is_some_and(|b| b.halite == Some(id) || b.red_shale == Some(id))
    {
        return HostRockKind::Sandstone;
    }
    if id == p.stone || id == p.decor.moss_stone {
        return HostRockKind::Standard;
    }
    HostRockKind::Other
}

/// 判断方块是否严禁被矿脉耦合阶段覆盖（含晶洞外壳、喷口烧结岩与各类流体/基岩）。
pub fn is_protected_block(p: &Palette, opt: Option<&CaveBlocksV2>, id: BlockId) -> bool {
    if id == p.air
        || id == p.water
        || id == p.lava.source
        || id == p.bedrock
        || p.root.contains(&id)
    {
        return true;
    }
    opt.is_some_and(|b| {
        [
            b.geode_rind,
            b.vent_sinter,
            b.crystal_cluster,
            b.fungal_shelf,
            b.cave_root,
        ]
        .into_iter()
        .flatten()
        .any(|x| x == id)
    })
}

/// 判定 `(x, y, z)` 是否为可被耦合矿脉置换的宿主岩。
pub fn can_replace_host(p: &Palette, opt: Option<&CaveBlocksV2>, id: BlockId) -> bool {
    classify_host(p, opt, id) != HostRockKind::Other
}

/// 检测接触交代夕卡岩（Skarn）边界：碳酸盐岩格邻接基性岩、熔岩或喷口烧结岩。
pub fn is_skarn_contact(
    chunk: &dyn ChunkAccess,
    p: &Palette,
    opt: Option<&CaveBlocksV2>,
    x: i64,
    y: i64,
    z: i64,
) -> bool {
    let Some(cur) = chunk.get(x, y, z) else {
        return false;
    };
    if classify_host(p, opt, cur) != HostRockKind::Carbonate {
        return false;
    }
    const DIRS: [(i64, i64, i64); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    DIRS.iter().any(|&(dx, dy, dz)| {
        let Some(nb) = chunk.get(x + dx, y + dy, z + dz) else {
            return false;
        };
        nb == p.lava.source
            || nb == p.lava.basalt
            || opt.is_some_and(|b| b.vent_sinter == Some(nb) || b.basalt_column == Some(nb))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::Slab;
    use mw_world::{ChunkPos, Registry, AIR};

    #[test]
    fn host_classification_and_skarn_detection_respect_protection() {
        let mut reg = Registry::new();
        let p = Palette::register(&mut reg).unwrap();
        let rind = BlockId(900);
        let sinter = BlockId(901);
        let v2 = CaveBlocksV2 {
            geode_rind: Some(rind),
            vent_sinter: Some(sinter),
            ..CaveBlocksV2::default()
        };
        assert_eq!(
            classify_host(&p, Some(&v2), p.decor.limestone),
            HostRockKind::Carbonate
        );
        assert_eq!(
            classify_host(&p, Some(&v2), p.lava.basalt),
            HostRockKind::Basaltic
        );
        assert_eq!(classify_host(&p, Some(&v2), rind), HostRockKind::Other);
        assert_eq!(classify_host(&p, Some(&v2), sinter), HostRockKind::Other);
        assert!(!can_replace_host(&p, Some(&v2), p.bedrock));
        assert!(!can_replace_host(&p, Some(&v2), p.air));

        let mut slab = Slab::new(ChunkPos::new(0, 1, 0), AIR);
        slab.set(4, 20, 4, p.decor.limestone);
        slab.set(5, 20, 4, p.lava.basalt);
        assert!(is_skarn_contact(&slab, &p, Some(&v2), 4, 20, 4));
        slab.set(5, 20, 4, p.decor.limestone);
        assert!(!is_skarn_contact(&slab, &p, Some(&v2), 4, 20, 4));
    }
}
