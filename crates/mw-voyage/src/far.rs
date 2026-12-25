//! 远外域地形：本土的起伏与洞穴，风化层地表，远外域矿表的矿床与零散矿点。

use mw_oredist::{builtin_tables, RegionDeposits, RegionTable, ScatterStage};
use mw_world::AIR;
use mw_worldgen::hash::{below, hash2};
use mw_worldgen::palette::BlockId;
use mw_worldgen::{ChunkAccess, GenCtx, Palette, Stage, WorldGen};

/// 远外域在生成器目录里的预设名。
pub const FAR_PRESET: &str = "far";
/// 远外域的维度标识。
pub const FAR_DIMENSION: &str = "base:far";

/// 保留自标准生成器的阶段；树木、花草和本土特产在外域没有。
const KEPT: [&str; 5] = ["terrain", "caves", "lava", "ores", "support"];

/// 按种子造远外域生成器。
pub fn far_world(seed: i64, palette: Palette) -> Result<WorldGen, String> {
    let table = far_table(&palette)?;
    let resolve = |name: &str| block(&palette, name);
    let deposits = RegionDeposits::standard(&table, &resolve).map_err(|e| e.to_string())?;
    let trace = block(&palette, "ore_nickel").ok_or("方块表里没有镍矿")?;
    let scatter = ScatterStage::from_table(&table, trace).map_err(|e| e.to_string())?;
    let skin = Regolith::new(&palette)?;
    let mut gen = WorldGen::standard(seed, palette);
    gen.deposits = Box::new(deposits);
    gen.stages.retain(|s| KEPT.contains(&s.name()));
    gen.insert_after("ores", Box::new(scatter));
    gen.insert_after("lava", Box::new(skin));
    Ok(gen)
}

/// `(x, z)` 四周 `reach` 格内最近的钨矿床中心；没有返回 `None`。`gen` 须是 [`far_world`] 造的。
pub fn nearest_tungsten(gen: &WorldGen, x: i64, z: i64, reach: i64) -> Option<(i64, i64)> {
    let ore = gen.palette.outer.block("ore_tungsten")?;
    let ctx = gen.ctx();
    let kinds = ctx.deposits.kinds();
    ctx.deposits
        .anchors_in(
            ctx.seed,
            ctx.height,
            x - reach,
            z - reach,
            x + reach,
            z + reach,
        )
        .into_iter()
        .filter(|d| kinds[d.kind].main.0 == ore)
        .map(|d| (d.x, d.z))
        .min_by_key(|&(dx, dz)| ((dx - x).pow(2) + (dz - z).pow(2), dx, dz))
}

/// 生效的远外域矿表。主矿/伴生/痕量方块均在调色板里时保留（未挂扩展矿表的 `v1` 调色板自动跳过 `far_uranium`）。
fn far_table(p: &Palette) -> Result<RegionTable, String> {
    let mut table = builtin_tables()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|t| t.region == "far")
        .ok_or("缺少远外域矿表")?;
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
fn block(p: &Palette, name: &str) -> Option<BlockId> {
    const PLAIN: [&str; 8] = mw_worldgen::palette::ORE_NAMES;
    let ore = |kind: &str| PLAIN.iter().position(|n| *n == kind).map(|i| p.ore[i]);
    if let Some(found) = p.outer.block(name).or_else(|| p.extended_ores.get(name)) {
        return Some(found);
    }
    if name == "outcrop_generic" {
        return p.extended_ores.get("ore_uranium");
    }
    name.strip_prefix("ore_")
        .or_else(|| name.strip_prefix("outcrop_"))
        .and_then(ore)
}

/// 把地表几层土石换成风化层。放在矿体之前，矿脉仍只长在岩石里。
struct Regolith {
    top: BlockId,
    under: BlockId,
    ground: Vec<BlockId>,
    water: Vec<BlockId>,
}

/// 风化层的厚度，格。
const SKIN: i64 = 4;

impl Regolith {
    fn new(p: &Palette) -> Result<Self, String> {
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
            top: outer("regolith_t2")?,
            under: outer("regolith_t1")?,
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

#[cfg(test)]
mod tests {
    use super::*;
    use mw_coord::coord;
    use mw_world::{ChunkPos, Registry};

    fn world(seed: i64) -> (WorldGen, Palette) {
        let p = Palette::register(&mut Registry::new()).unwrap();
        (far_world(seed, p.clone()).unwrap(), p)
    }

    #[test]
    fn keeps_only_the_outer_stages() {
        let (gen, _) = world(7);
        assert_eq!(
            gen.stage_names(),
            [
                "terrain",
                "caves",
                "lava",
                "regolith",
                "ores",
                "region-scatter",
                "support"
            ]
        );
    }

    /// 出生点附近找得到钨矿床，矿床深处是钨矿，地表是风化层、没有草。
    #[test]
    fn has_tungsten_below_and_regolith_on_top() {
        let (gen, p) = world(7);
        let tungsten = p.outer.block("ore_tungsten").unwrap();
        let top = p.outer.block("regolith_t2").unwrap();
        let (x, z) = nearest_tungsten(&gen, 0, 0, 512).expect("512 格内有钨矿床");
        let (mut ore, mut skin, mut grass, mut wet) = (0, 0, 0, 0);
        for cx in -1..=1 {
            for cz in -1..=1 {
                for y in 0..8 {
                    let pos =
                        ChunkPos::new(coord((x >> 4) as i32 + cx), y, coord((z >> 4) as i32 + cz));
                    for (_, b) in gen.chunk(pos).iter() {
                        ore += usize::from(b == tungsten);
                        skin += usize::from(b == top);
                        grass += usize::from(b == p.grass);
                        wet += usize::from(b == p.water);
                    }
                }
            }
        }
        assert!(ore > 50, "钨矿 {ore}");
        assert!(skin > 500, "风化层 {skin}");
        assert_eq!((grass, wet), (0, 0));
    }

    /// 挂上扩展矿表后，远外域保留 `far_uranium` 并产出铀矿与露头（且不丢钨矿）。
    #[test]
    fn generates_uranium_when_extended_ores_are_registered() {
        let mut reg = Registry::new();
        let base = Palette::register(&mut reg).unwrap();
        let ext = mw_worldgen::palette_ore::ExtendedOres::register_missing(&mut reg).unwrap();
        let uranium = ext.get("ore_uranium").unwrap();
        let tungsten = base.outer.block("ore_tungsten").unwrap();
        let p = base.with_extended_ores(ext);
        let gen = far_world(7, p).unwrap();
        let mut u_cells = 0usize;
        let mut w_cells = 0usize;
        for cx in (-16..=16).step_by(2) {
            for cz in (-16..=16).step_by(2) {
                for y in 0..2 {
                    let pos = ChunkPos::new(coord(cx), y, coord(cz));
                    for (_, b) in gen.chunk(pos).iter() {
                        u_cells += usize::from(b == uranium);
                        w_cells += usize::from(b == tungsten);
                    }
                }
            }
        }
        assert!(u_cells > 50, "铀矿 {u_cells}");
        assert!(w_cells > 50, "钨矿 {w_cells}");

        // 仅登记 `ore_uranium`（无 `outcrop_uranium`）时也须通过矿表校验并正常生成（对应 `live_voyage`）。
        let mut reg_only = Registry::new();
        let base_only = Palette::register(&mut reg_only).unwrap();
        let u_only = reg_only
            .register(mw_world::BlockDef::solid("base:ore_uranium", 1))
            .unwrap();
        let ext_only = mw_worldgen::palette_ore::ExtendedOres::from_registry(&reg_only);
        assert!(ext_only.get("outcrop_uranium").is_none());
        let gen_only = far_world(7, base_only.with_extended_ores(ext_only)).unwrap();
        let mut hit = 0usize;
        for cx in (-16..=16).step_by(2) {
            for cz in (-16..=16).step_by(2) {
                for y in 0..2 {
                    hit += gen_only
                        .chunk(ChunkPos::new(coord(cx), y, coord(cz)))
                        .iter()
                        .filter(|&(_, b)| b == u_only)
                        .count();
                }
            }
        }
        assert!(hit > 50, "仅登记铀矿时未生成 {hit}");
    }
}
