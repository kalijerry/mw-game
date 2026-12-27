//! 外域生成用到的矿表整理、风化层地表和特产植物阶段。

use crate::far::Land;
use mw_oredist::{builtin_tables, RegionTable};
use mw_world::AIR;
use mw_worldgen::hash::{below, hash2};
use mw_worldgen::palette::BlockId;
use mw_worldgen::{ChunkAccess, GenCtx, Palette, Stage};

/// 生效的区域矿表。主矿/伴生/痕量方块均在调色板里时保留（未挂扩展矿表的 `v1` 调色板自动跳过 `far_uranium`）。
pub(crate) fn region_table(region: &str, p: &Palette) -> Result<RegionTable, String> {
    let mut table = builtin_tables()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|t| t.region == region)
        .ok_or_else(|| format!("缺少矿表 {region}"))?;
    table.kinds.retain_mut(|k| {
        let ready = block(p, &k.main.0).is_some()
            && k.companions.iter().all(|(b, _)| block(p, b).is_some())
            && k.trace.as_ref().is_none_or(|(b, _)| block(p, b).is_some());
        if !ready {
            return false;
        }
        // `far_uranium` 在矿表里没有显式露头字段；有 `outcrop_uranium` 时显式绑定，否则留空由 `outcrop_generic` 回退到矿石本身。
        if k.outcrop.is_none() && k.main.0 == "ore_uranium" && block(p, "outcrop_uranium").is_some()
        {
            k.outcrop = Some("outcrop_uranium".to_owned());
        }
        true
    });
    Ok(table)
}

/// 矿表里的名称对应到方块表。先查外域表与扩展矿表，再回退基础矿表；没有专用露头方块的矿床，露头用其矿石。
pub(crate) fn block(p: &Palette, name: &str) -> Option<BlockId> {
    const PLAIN: [&str; 8] = mw_worldgen::palette::ORE_NAMES;
    let ore = |kind: &str| PLAIN.iter().position(|n| *n == kind).map(|i| p.ore[i]);
    if let Some(found) = p.outer.block(name).or_else(|| p.extended_ores.get(name)) {
        return Some(found);
    }
    if name == "outcrop_generic" {
        return p.extended_ores.get("ore_uranium");
    }
    let outcrop = name.strip_prefix("outcrop_");
    // 不开玩法包时没有专用露头方块，银这类矿石由外域表登记，露头回退到它。
    let own_ore = |m: &str| {
        let ore = format!("ore_{m}");
        p.outer.block(&ore).or_else(|| p.extended_ores.get(&ore))
    };
    if let Some(found) = outcrop.and_then(own_ore) {
        return Some(found);
    }
    name.strip_prefix("ore_")
        .or_else(|| name.strip_prefix("outcrop_"))
        .and_then(ore)
}

/// 把地表几层土石换成风化层。放在矿体之前，矿脉仍只长在岩石里。
pub(crate) struct Regolith {
    top: BlockId,
    under: BlockId,
    ground: Vec<BlockId>,
    water: Vec<BlockId>,
}

/// 风化层的厚度，格。
const SKIN: i64 = 4;

impl Regolith {
    pub(crate) fn new(land: &Land, p: &Palette) -> Result<Self, String> {
        let outer = |n: &str| p.outer.block(n).ok_or_else(|| format!("方块表里没有 {n}"));
        let mut ground = vec![
            p.stone,
            p.dirt,
            p.grass,
            p.sand,
            p.red_sand,
            p.gravel,
            p.snow,
            p.decor.clay,
            p.decor.silt,
            p.decor.permafrost,
            p.decor.limestone,
            p.decor.sandstone,
            p.decor.moss_stone,
            p.land.topsoil_loam,
        ];
        ground.extend((0..mw_worldgen::land::SURFACE_NAMES.len()).map(|i| p.land.surface_at(i)));
        Ok(Self {
            water: vec![p.water, p.decor.ice],
            top: outer(land.top)?,
            under: outer(land.under)?,
            ground,
        })
    }
}

impl Stage for Regolith {
    fn name(&self) -> &'static str {
        "regolith"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let size = mw_worldgen::access::SIZE;
        // 外域是干的：本土地形灌进来的水全部抽走。
        for z in oz..oz + size {
            for x in ox..ox + size {
                for y in oy..oy + size {
                    if chunk.get(x, y, z).is_some_and(|b| self.water.contains(&b)) {
                        chunk.set(x, y, z, AIR);
                    }
                }
            }
        }
        for z in oz..oz + size {
            for x in ox..ox + size {
                let h = ctx.height.surface(ctx.seed, x, z);
                for y in (h - SKIN).max(oy)..=h.min(oy + size - 1) {
                    if !chunk.get(x, y, z).is_some_and(|b| self.ground.contains(&b)) {
                        continue;
                    }
                    let patchy = below(hash2(ctx.seed, 0xFA4, x, z), 100) < 12;
                    let skin = if y == h && !patchy {
                        self.top
                    } else {
                        self.under
                    };
                    chunk.set(x, y, z, skin);
                }
            }
        }
    }
}

/// 地表零星长着本区域的特产。
pub(crate) struct Flora(Vec<BlockId>);

/// 每一列长出每种特产的千分比。
const PER_MILLE: u64 = 6;

impl Flora {
    pub(crate) fn new(land: &Land, p: &Palette) -> Result<Self, String> {
        let plant = |n: &&str| p.outer.block(n).ok_or_else(|| format!("方块表里没有 {n}"));
        land.plants
            .iter()
            .map(plant)
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

impl Stage for Flora {
    fn name(&self) -> &'static str {
        "outer-flora"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let size = mw_worldgen::access::SIZE;
        for z in oz..oz + size {
            for x in ox..ox + size {
                let y = ctx.height.surface(ctx.seed, x, z) + 1;
                if y < oy || y >= oy + size || chunk.get(x, y, z) != Some(AIR) {
                    continue;
                }
                let roll = below(hash2(ctx.seed, 0xF10A, x, z), 1000);
                if let Some(&b) = self.0.get((roll / PER_MILLE) as usize) {
                    chunk.set(x, y, z, b);
                }
            }
        }
    }
}
