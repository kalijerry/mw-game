//! 从 `plan` 拆出：`plan_use`、`settle`。

use super::*;

/// 主手点方块：开垦、种植或收获。不属于农耕的交互返回 `None`，交给基础规则。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    expect_rev: u64,
    now: u64,
) -> Result<Option<Planned>> {
    if st.farm.is_none() {
        return Ok(None);
    }
    let Some(name) = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize).cloned())
    else {
        return Ok(None);
    };
    let core = views.player.core(player.0).context("player missing")?;
    let held = core.active().held();
    let registry = views.player.registry();
    let held_key = held.map(|s| registry.get(s.item).key.clone());
    let held_data: Vec<(String, Vec<u8>)> = held
        .and_then(|s| s.data)
        .and_then(|d| registry.try_item_data(d))
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    // 催长棒头点作物等于施一次堆肥，付的是棒里的谐。
    let wand = crate::authority::factory::wand::grow_op(views, player, &name)?;
    let kind = match &wand {
        Some(_) => Some(UseKind::Feed),
        None => use_kind(&name, held_key.as_deref()),
    };
    let Some(kind) = kind else {
        return Ok(None);
    };
    let creative = core.mode == Mode::Creative;
    let eye = views.eye(player.0).context("player missing")?;
    // 作物和树苗挡不住视线：否则一块田里前排种下后，后排既种不了也收不到。
    let boxes = |p: [Coord; 3]| {
        let blocks = if p == pos {
            views.terrain.selectable(p)
        } else {
            views.terrain.solid(p) && !plant_plan::is_plant(views, &st.catalog.block_names, p)
        };
        if blocks {
            vec![mw_world::state::Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let chunk = ChunkPos::new(
        pos[0].div_euclid(coord(CHUNK_SIZE)),
        pos[1].div_euclid(coord(CHUNK_SIZE)),
        pos[2].div_euclid(coord(CHUNK_SIZE)),
    );
    if expect_rev != 0 && views.terrain.chunk_rev([chunk.x, chunk.y, chunk.z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }
    let farm = st.dim.farm.as_mut().context("farm")?;
    let mut draft = farm.host.clone();
    let (_, snap) = st
        .dim
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    let grid = ServerGrid {
        terrain: snap,
        water: &farm.water,
        opaque: &farm.opaque,
        emission: &farm.emission,
    };
    let view = st.dim.wildlife.environment().view(&farm.weather);
    let env = Env {
        seed: farm.seed,
        weather: &farm.weather,
        view: &view,
    };
    let mut stages = BaseStages::default();
    let set = |stages: &mut BaseStages, at: [Coord; 3], block: u32| {
        stages.terrain.set(at, BlockId(block))
    };
    let key = |name: &str| ResKey::plain(name.to_owned());
    match kind {
        UseKind::Till => {
            set(&mut stages, pos, farm.farmland);
            draft.till(bp(pos), now);
            draft.mark_dirty(bp(pos).chunk());
            stages.player = player_stage(views, player, super::super::specs::hoe_wear(creative))?;
        }
        UseKind::Plant(crop) => {
            let above = [pos[0], pos[1] + 1, pos[2]];
            if views.terrain.block(above) != Some(AIR) {
                return Ok(None);
            }
            let traits = held_data.iter().find(|(k, _)| k == TRAITS_KEY);
            let traits = seed_traits(traits.map(|(_, v)| v.as_slice()));
            let ops = if creative {
                Vec::new()
            } else {
                // 按手里这叠的附加数据扣，带性状的种子和普通种子是两种物品。
                vec![Op::Take {
                    key: ResKey::new(crop.seed, held_data.clone()),
                    count: 1,
                }]
            };
            stages.player = player_stage(views, player, ops)?;
            // 耕地没有记录（崩溃重放后丢了状态）时先补开垦。
            if draft.cell(bp(pos)).is_none() {
                draft.till(bp(pos), now);
            }
            draft.plant_traited(bp(pos), crop, traits, now);
            let (_, stage) = draft.refresh(&grid, env, bp(pos), now);
            let name = crop.blocks[usize::from(stage.unwrap_or(1).clamp(1, 4)) - 1];
            let id = block_id(&st.catalog.block_names, name)?;
            set(&mut stages, above, id);
        }
        UseKind::PlaceStick => {
            let above = [pos[0], pos[1] + 1, pos[2]];
            if views.terrain.block(above) != Some(AIR) {
                return Ok(None);
            }
            let ops = if creative {
                Vec::new()
            } else {
                vec![Op::Take {
                    key: key(CROP_STICK),
                    count: 1,
                }]
            };
            stages.player = player_stage(views, player, ops)?;
            draft.place_stick(bp(pos), now);
            draft.refresh(&grid, env, bp(pos), now);
            let id = block_id(&st.catalog.block_names, CROP_STICK_BLOCK)?;
            set(&mut stages, above, id);
        }
        other => {
            let ctx = plant_plan::PlantCtx {
                chat: &mut st.online.chat,
                views,
                block_names: &st.catalog.block_names,
                stages: &mut stages,
                draft: &mut draft,
                grid: &grid,
                env,
                player,
                creative,
                pos,
                name: &name,
                now,
                wand,
            };
            if !plant_plan::apply_plant_use(ctx, other)? {
                return Ok(None);
            }
        }
    }
    farm.pending = Some(draft);
    Ok(Some(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    }))
}

/// 命令提交成功后：换入草稿，并把拆除同步给宿主。
pub(in crate::authority) fn settle(st: &mut AuthorityState, broken: Option<Broken>, now: u64) {
    let Some(farm) = st.farm.as_mut() else {
        return;
    };
    if let Some(draft) = farm.pending.take() {
        farm.host = draft;
    }
    let Some(Broken { pos, name }) = broken else {
        return;
    };
    if name == CROP_STICK_BLOCK {
        farm.host
            .remove_stick(bp([pos[0], pos[1] - 1, pos[2]]), now);
        return;
    }
    if let Some(stage) = crop_stage_of(&name) {
        farm.host.break_crop(bp(pos), stage, now);
        return;
    }
    if plant_plan::remove_plant(&mut farm.host, bp(pos), &name) {
        return;
    }
    if farm.host.break_farmland(bp(pos), now) == Some(true) {
        let above = [pos[0], pos[1] + 1, pos[2]];
        if block_name(st, above)
            .is_some_and(|n| crop_stage_of(&n).is_some() || n == CROP_STICK_BLOCK)
        {
            if let Err(e) = st.farm_write(&[(above, st.catalog.block_names[0].clone())]) {
                eprintln!("farm: removing the crop above a broken field failed: {e}");
            }
        }
    }
}
