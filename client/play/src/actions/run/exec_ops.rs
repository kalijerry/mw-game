//! 从 `run` 拆出：`exec`。

use super::*;

/// 一条请求：快照、核对、按操作表提交。通过则同时返回被改写的方块坐标。
pub(super) fn exec(
    p: &mut PlayState,
    f: &mut Frame<'_>,
    players: &mut PlayersState,
    specs: &Arc<SpecTable>,
    req: &Req,
    seq: u64,
    now_ms: u64,
) -> Result<(Done, Vec<BlockPos>), Reject> {
    let action = &req.action;
    if let Some(done) = super::super::aboard::exec(p, f, players, specs, action, (seq, now_ms)) {
        return done.map(|d| (d, Vec::new()));
    }
    let eye = f.eye;
    let center = [
        eye.x.floor() as Coord,
        eye.y.floor() as Coord,
        eye.z.floor() as Coord,
    ];
    let items = p.base.items.clone();
    let world = f.streamer.world_mut();
    let aim = match action {
        Action::Break { pos, .. } | Action::Container { pos, .. } => Some(Aim::Block(*pos)),
        Action::UseBlock { pos, face, .. } => {
            let at = mw_actions::face_neighbor(*pos, *face).ok_or(Reject::Invalid("面编号无效"))?;
            Some(Aim::place(eye.to_array(), at))
        }
        _ => None,
    };
    let snap = match aim {
        Some(Aim::Block(pos)) if matches!(action, Action::Container { .. }) => {
            TerrainSnap::container(world, specs.clone(), pos)
        }
        Some(aim) => {
            let (reg, state) = (f.registry, &p.actions.terrain);
            let mut snap = TerrainSnap::capture(world, reg, specs.clone(), state, center, aim);
            let whole = match (aim, req.tag) {
                (Aim::Block(p), _) => home_of(world, reg, BlockPos::new(p[0], p[1], p[2])),
                (_, Tag::Place { at, block, .. }) => Some((at, block)),
                _ => None,
            };
            if let Some(whole) = whole {
                snap.add_body(world, reg, state, whole);
            }
            snap
        }
        None => TerrainSnap::empty(specs.clone()),
    };
    let (box_pos, create) = match action {
        Action::Break { pos, .. } => (Some(*pos), false),
        Action::Container { op, .. }
            if (mw_actions::base::locks::INSTALL..=mw_actions::base::locks::UNINSTALL)
                .contains(&op.kind) =>
        {
            (None, false)
        }
        Action::Container { pos, .. } => (Some(*pos), true),
        _ => (None, false),
    };
    let (mut boxes, mut opened) = match (box_pos, action) {
        (_, Action::FillGrid { containers, .. })
        | (_, Action::ChainCraft(mw_items::craft_plan::ChainCraftSpec { containers, .. })) => {
            open_fill_boxes(&mut p.base.chests, world, &items, containers)
        }
        (Some(pos), _) => {
            let at = BlockPos::new(pos[0], pos[1], pos[2]);
            let (b, sh) = open_boxes(
                (&mut p.base.chests, &mut p.base.furnaces),
                world,
                &items,
                (at, pos),
                create,
            );
            (b, sh.into_iter().map(|s| (at, s)).collect())
        }
        (None, _) => (Containers::new(items.clone()), Vec::new()),
    };
    if let Some(pos) = box_pos {
        boxes.disposals.set(pos, p.base.disposals.get(pos).cloned());
    }
    let request = Request {
        player: LOCAL_PLAYER,
        op: p.actions.next_op + 1,
        now_ms,
        seq,
        action: action.clone(),
        expect: Vec::new(),
    };
    let creative = players
        .core(LOCAL_PLAYER)
        .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative);
    let xp_before =
        super::super::enchant_xp::capture_xp(action, creative, world, f.registry, &boxes, players);
    // 单机容器视图只装一个箱子。权限表在动作期间整体借出，避免复制名单。
    std::mem::swap(&mut boxes.locks, &mut p.base.locks);
    let outcome = {
        #[cfg(feature = "factory")]
        let rules = super::super::place_rules::rules(p.factory.as_ref());
        #[cfg(feature = "factory")]
        let gate = rules.as_ref();
        #[cfg(not(feature = "factory"))]
        let gate = mw_runtime::action::OpenGate;
        let views = BaseViews {
            player: &*players,
            terrain: &snap,
            containers: &boxes,
            drops: p.base.loose.all(),
            gate: &gate,
        };
        match run_base(&views, &request) {
            Ok(out) => out,
            Err(e) => {
                std::mem::swap(&mut boxes.locks, &mut p.base.locks);
                return Err(e);
            }
        }
    };
    let kind = action.kind();
    let BaseStages {
        player,
        terrain,
        containers,
        drops,
    } = outcome.stages;
    // 容器先于地形：世界的编辑检查读单机箱子，清空要先落到箱子上。
    let first = BaseStages {
        containers,
        ..BaseStages::default()
    };
    let rest = BaseStages {
        player,
        terrain,
        drops,
        ..BaseStages::default()
    };
    let reg = f.registry;
    let mut writer = WorldWriter {
        world,
        reg,
        refused: 0,
    };
    for (stage, sync) in [(first, true), (rest, false)] {
        let mut hosts = BaseHosts {
            players: &mut *players,
            terrain_store: &mut writer,
            terrain: &mut p.actions.terrain,
            containers: &mut boxes,
            drops: p.base.loose.drops_mut(),
        };
        commit(stage, kind, &mut hosts, now_ms);
        if sync {
            for (pos, shared) in opened.drain(..) {
                sync_box(&boxes, &shared, pos);
            }
        }
    }
    if let Some(pos) = box_pos {
        p.base.disposals.set(pos, boxes.disposals.get(pos).cloned());
    }
    std::mem::swap(&mut boxes.locks, &mut p.base.locks);
    if writer.refused > 0 {
        eprintln!("动作钩子：世界拒绝了 {} 格已核对的写入", writer.refused);
    }
    let changed = p
        .actions
        .terrain
        .take_changes()
        .into_iter()
        .map(|c| BlockPos::new(c.pos[0], c.pos[1], c.pos[2]))
        .collect::<Vec<_>>();
    super::super::enchant_xp::settle_xp(
        p,
        action,
        xp_before,
        &changed,
        (f.registry, world),
        (&boxes, players),
    );
    Ok(((outcome.output, outcome.handoff), changed))
}
