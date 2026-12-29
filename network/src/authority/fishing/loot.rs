//! 服务端钓鱼辅助：读取鱼竿词条、5×4×5 露天开放水域与雨天判定、战利品词条构造及空挥钩拉掉落物。

use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_coord::{coord, Coord};
use mw_items::enchant::{encode_ench, EnchantData, EnchantEntry};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::action::ResKey;
use mw_sandbox::fishing::{
    is_open_water, BobberState, CatchRoll, Line, LootTier, ENCHANT_LUCK, ENCHANT_LURE,
    HOOK_RADIUS_MM, MAX_BOBBER_RANGE_MM, ROD_ITEM,
};
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos, LocalPos, CHUNK_SIZE};

use super::super::command::CommandReceipt;
use super::super::state::AuthorityState;
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::Used;

/// 手持鱼竿右键时接手：抛竿（瞄准水面即落水计算开放水域与天气，否则抛物线飞行）或提竿结算。
pub(super) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    st.tools.angling.pending_clear_cast = None;
    let core = views.player.core(player.0).context("player missing")?;
    let holding = core
        .active()
        .held()
        .is_some_and(|s| views.player.registry().get(s.item).key == ROD_ITEM);
    if !holding {
        return Ok(None);
    }
    let is_water = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize))
        .is_some_and(|n| n == "base:water" || n.starts_with("base:water:"));
    let now = st.world.now_ms();
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk = ChunkPos::new(x, y, z);
    let (revision, placements) = {
        let (revision, t) = st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        (revision, t.placements)
    };
    let quiet = Used::Quiet(CommandReceipt {
        chunk,
        revision,
        placements,
    });
    let Some(cast) = st.tools.angling.casts.get(&player.0).copied() else {
        let (eye_mm, dir_milli) = super::step::aim_from_player(st, views, player, pos);
        let mods = read_rod_enchants(views, player);
        st.tools
            .angling
            .start_cast(player, eye_mm, dir_milli, now, mods);
        if is_water {
            let water = BlockPos::new(pos[0], pos[1], pos[2]);
            let (open_water, open_rain) = probe_water_env(st, water);
            let roll = mw_worldgen::hash::hash3(
                st.tools.angling.seed,
                0xF15,
                player.0 as i64,
                now as i64,
                2,
            );
            if let Some(c) = st.tools.angling.casts.get_mut(&player.0) {
                c.bobber_mm = [
                    water.x.saturating_mul(1_000).saturating_add(500),
                    water.y.saturating_mul(1_000).saturating_add(900),
                    water.z.saturating_mul(1_000).saturating_add(500),
                ];
                c.vel_mm_s = [0; 3];
                c.water = Some(water);
                c.open_water = open_water;
                c.phase = BobberState::Floating;
                c.line = Line::new_with_mods(roll, now, open_rain, c.lure);
                c.trail_seed = roll;
            }
        }
        st.online.chat.tell(player, "抛竿了，等鱼咬钩。".into())?;
        return Ok(Some(quiet));
    };
    super::step::reel_in(st, views, player, pos, chunk, quiet, cast, now)
}

/// 读取当前手持鱼竿上的 `(lure, luck_of_the_sea)` 等级（0..=3）。
pub(super) fn read_rod_enchants(views: &BaseViews<'_>, player: PlayerId) -> (u8, u8) {
    let Some(core) = views.player.core(player.0) else {
        return (0, 0);
    };
    let Some(held) = core.active().held() else {
        return (0, 0);
    };
    let Ok(Some(data)) = views.player.registry().enchant_data(held) else {
        return (0, 0);
    };
    let lure = data.level_of(ENCHANT_LURE).unwrap_or(0).min(3);
    let luck = data.level_of(ENCHANT_LUCK).unwrap_or(0).min(3);
    (lure, luck)
}

/// 从 `TerrainSnapshot` 读取方块名称（区块未加载返回 `None`）。
pub(super) fn snapshot_block_name<'a>(
    terrain: &TerrainSnapshot,
    block_names: &'a [String],
    pos: BlockPos,
) -> Option<&'a str> {
    let cpos = ChunkPos::new(
        pos.x.div_euclid(CHUNK_SIZE as Coord),
        pos.y.div_euclid(CHUNK_SIZE as Coord),
        pos.z.div_euclid(CHUNK_SIZE as Coord),
    );
    let chunk = terrain.chunks.get(&cpos)?;
    let lx = pos.x.rem_euclid(CHUNK_SIZE as Coord) as u8;
    let ly = pos.y.rem_euclid(CHUNK_SIZE as Coord) as u8;
    let lz = pos.z.rem_euclid(CHUNK_SIZE as Coord) as u8;
    let id = chunk.get(LocalPos::new(lx, ly, lz));
    block_names.get(id.0 as usize).map(String::as_str)
}

/// 从 `TerrainSnapshot` 判断 `(x, z)` 在 `min_y` 及以上已加载区块内是否无实心遮挡。
pub(super) fn has_open_sky(
    terrain: &TerrainSnapshot,
    block_names: &[String],
    x: i64,
    z: i64,
    min_y: i64,
) -> bool {
    let cx = x.div_euclid(CHUNK_SIZE as Coord);
    let cz = z.div_euclid(CHUNK_SIZE as Coord);
    let lx = x.rem_euclid(CHUNK_SIZE as Coord) as u8;
    let lz = z.rem_euclid(CHUNK_SIZE as Coord) as u8;
    let min_cy = min_y.div_euclid(CHUNK_SIZE as Coord);
    for (cpos, chunk) in &terrain.chunks {
        if cpos.x != cx || cpos.z != cz || cpos.y < min_cy {
            continue;
        }
        let start_ly = if cpos.y == min_cy {
            min_y.rem_euclid(CHUNK_SIZE as Coord) as u8
        } else {
            0
        };
        for ly in start_ly..(CHUNK_SIZE as u8) {
            let id = chunk.get(LocalPos::new(lx, ly, lz));
            let name = block_names.get(id.0 as usize).map(String::as_str);
            if !matches!(name, None | Some("base:air") | Some("air")) {
                return false;
            }
        }
    }
    true
}

/// 查询当前水面格是否满足 5×4×5 露天开放水域，以及是否处于露天雨天。
pub(super) fn probe_water_env(st: &AuthorityState, water: BlockPos) -> (bool, bool) {
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return (false, false);
    };
    let names = &st.catalog.block_names;
    let open_water = is_open_water(
        water,
        |p| snapshot_block_name(terrain, names, p),
        |x, z, y| has_open_sky(terrain, names, x, z, y),
    );
    let weather = mw_world::environment::WeatherRegistry::new();
    let raining = st.wildlife.environment().view(&weather).precipitation >= 50;
    let open_rain =
        raining && has_open_sky(terrain, names, water.x, water.z, water.y.saturating_add(1));
    (open_water, open_rain)
}

/// 把 `CatchRoll` 转为可交给 `PlayerDomain` 的 `ResKey`（宝藏卷轴/弓/钓竿附带 `ench.v1`）。
pub(super) fn build_catch_key(catch: CatchRoll) -> Result<ResKey> {
    let Some((ench_id, level)) = catch.enchant else {
        return Ok(ResKey::plain(catch.item.to_owned()));
    };
    let data = EnchantData {
        entries: vec![EnchantEntry::new(ench_id, level)],
        ..EnchantData::default()
    };
    let encoded = encode_ench(&data).map_err(|e| anyhow!("encode fishing enchant: {e:?}"))?;
    Ok(ResKey::new(
        catch.item.to_owned(),
        vec![(mw_items::ENCH_DATA_KEY.to_owned(), encoded)],
    ))
}

/// 面向玩家的简短渔获提示。
pub(super) fn catch_notice(catch: CatchRoll) -> String {
    let label = match catch.item {
        "raw_fish" => "生鱼",
        "raw_salmon" => "生鲑鱼",
        "tropical_fish" => "热带鱼",
        "pufferfish" => "毒河豚",
        "inscribed_scroll" => "铭文卷轴",
        "bow" => "铭刻弓",
        "fishing_rod" => "铭刻鱼竿",
        "name_tag" => "命名牌",
        "saddle" => "鞍",
        "nautilus_shell" => "鹦鹉螺壳",
        "leather" => "皮革",
        "bowl" => "木碗",
        "stick" => "木棍",
        "ink_sac" => "墨囊",
        "bone" => "骨头",
        "tripwire_hook" => "绊线钩",
        "water_bottle" => "水瓶",
        other => other,
    };
    match catch.tier {
        LootTier::Treasure => format!("钓到宝藏：{label}！"),
        LootTier::Junk => format!("钓到杂物：{label}。"),
        LootTier::Fish => format!("钓到一条{label}！"),
    }
}

/// 空挥提竿时把浮漂附近 `HOOK_RADIUS_MM` 内最近的一堆掉落物拉向玩家。
pub(super) fn pull_hooked_drop(
    st: &mut AuthorityState,
    bobber_mm: [Coord; 3],
    target_mm: [Coord; 3],
) -> bool {
    if super::super::wildlife::within_range_mm(bobber_mm, target_mm, MAX_BOBBER_RANGE_MM).is_none()
    {
        return false;
    }
    let Some((_, snap)) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
        return false;
    };
    let cur_dim = st.route.cur_dim.as_str();
    let mut best: Option<(i128, u64, [Coord; 3], mw_mod_drops::DropLocation)> = None;
    for d in &snap.drops {
        let loc = snap.location_of(d.id);
        if loc.space.is_some() || loc.dim != cur_dim {
            continue;
        }
        let pos_mm: [Coord; 3] = d.pos.map(|v| (v * 1_000.0).round() as Coord);
        let Some(d2) = super::super::wildlife::within_range_mm(pos_mm, bobber_mm, HOOK_RADIUS_MM)
        else {
            continue;
        };
        if best.as_ref().is_none_or(|(bd, ..)| d2 < *bd) {
            best = Some((d2, d.id, pos_mm, loc));
        }
    }
    let Some((_, id, pos_mm, loc)) = best else {
        return false;
    };
    let dx = (i128::from(target_mm[0]) - i128::from(pos_mm[0])) as f64;
    let dy = (i128::from(target_mm[1]).saturating_add(800) - i128::from(pos_mm[1])) as f64;
    let dz = (i128::from(target_mm[2]) - i128::from(pos_mm[2])) as f64;
    let dist = (dx * dx + dy * dy + dz * dz).sqrt().max(200.0);
    let speed = (dist * 1.4).clamp(3_000.0, 8_500.0);
    let vx = (dx / dist * speed).round() as i32;
    let vy = (dy / dist * speed).clamp(2_600.0, 6_000.0).round() as i32;
    let vz = (dz / dist * speed).round() as i32;
    let line = format!(
        "move_loc {id} {} {} {} {vx} {vy} {vz} {} 0 {}",
        pos_mm[0], pos_mm[1], pos_mm[2], loc.dim, loc.frame
    );
    st.land_drops_host(super::super::writers::FISHING, line.into_bytes())
        .unwrap_or(false)
}
