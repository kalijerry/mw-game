//! 目标选择器、计分板/队伍、Boss 血条、标题与创作方块快照编解码跨模块集成测试。

use mw_cheats::creator_blocks::{
    crc32_ieee, decode_snapshot as dec_cb, encode_snapshot as enc_cb, BlockFacing,
    CommandBlockKind as Cbk, CommandBlockState as Cbs, CommandTriggerResult as Ctr,
    CreatorBlockPolicy as Pol, CreatorBlockSnapshot as Cbsnap, JigsawConfig as Jg,
    SnapshotCodecError as Sce, StructureBlockConfig as St, StructureError as Se, StructureMirror,
    StructureMode, StructureRotation, MAX_INTEGRITY_BP, SNAPSHOT_VERSION,
};
use mw_cheats::scoreboard::codec::{
    decode_hud_snapshot as dec_h, encode_hud_snapshot as enc_h, CommandHudSnapshot as Hud,
};
use mw_cheats::{
    BossBarColor, BossBarRegistry, BossBarStyle, CollisionRule, DisplaySlot, EntitySnapshot as Ent,
    GameMode as Gm, ObjectiveCriterion as Crit, RangeBound, Scoreboard, SelectorContext,
    TargetSelector, TeamColor, TeamRegistry, TitlePhase, TitleState, TitleTimes,
};
use mw_coord::Coord;

fn ent(id: u64, ty: &str, p: bool, x: f64, tm: Option<&str>, gm: Option<Gm>, s: i64) -> Ent {
    let scores = vec![("pts".into(), s)];
    Ent {
        id,
        entity_type: ty.into(),
        is_player: p,
        pos: [x, 0.0, 0.0],
        tags: vec![],
        team: tm.map(Into::into),
        gamemode: gm,
        scores,
    }
}

fn mut_cb(base: &[u8], idx: usize, val: u8) -> Result<Cbsnap, Sce> {
    let mut b = base.to_vec();
    b[idx] = val;
    let end = b.len() - 4;
    let crc = crc32_ieee(&b[..end]);
    b[end..].copy_from_slice(&crc.to_le_bytes());
    dec_cb(&b)
}

fn ord<T, const N: usize>(mut a: [T; N], rev: bool) -> [T; N] {
    if rev {
        a.reverse();
    }
    a
}

fn build_hud(r: bool) -> Vec<u8> {
    let (mut scoreboard, mut teams, mut bossbars) = (
        Scoreboard::new(),
        TeamRegistry::new(),
        BossBarRegistry::new(),
    );
    for (n, c) in ord([("zeta", Crit::Dummy), ("alpha", Crit::Trigger)], r) {
        scoreboard.add_objective(n, c, n).unwrap();
    }
    for (h, v) in ord([("p9", 9), ("p1", 1), ("p5", 5)], r) {
        scoreboard.set_score("zeta", h, v).unwrap();
        scoreboard.enable_trigger("alpha", h).unwrap();
    }
    scoreboard
        .set_display(DisplaySlot::List, Some("zeta"))
        .unwrap();
    for t in ord(["team_b", "team_a"], r) {
        teams.create(t).unwrap();
    }
    for (t, m) in ord([("team_b", "p9"), ("team_a", "p5"), ("team_a", "p1")], r) {
        teams.join(t, m).unwrap();
    }
    for id in ord(["bar:z", "bar:a"], r) {
        let b = bossbars.create(id, id, 100).unwrap();
        for tg in ord(["p9", "p1", "p5"], r) {
            b.add_target(tg).unwrap();
        }
    }
    enc_h(&Hud {
        scoreboard,
        teams,
        bossbars,
    })
    .unwrap()
}

#[test]
fn selector_drives_scoreboard_teams_bossbar_and_title_pipeline() {
    let (sv, av) = (Some(Gm::Survival), Some(Gm::Adventure));
    let roster = [
        ent(1, "player", true, 2.0, Some("alpha"), sv, 15),
        ent(2, "player", true, 6.0, Some("alpha"), sv, 4),
        ent(3, "player", true, 9.0, Some("beta"), av, 25),
        ent(4, "drone", false, 4.0, Some("alpha"), None, 30),
    ];
    let ctx = SelectorContext {
        origin: [0.0; 3],
        sender_id: Some(1),
        seed: 7,
    };
    let sel_a = TargetSelector::parse("@a[team=alpha,scores={pts=10..}]").unwrap();
    let qual: Vec<_> = sel_a
        .eval(&ctx, &roster)
        .iter()
        .map(|e| format!("u{}", e.id))
        .collect();
    let sel_u = TargetSelector::parse("@e[type=!player,distance=..10]").unwrap();
    assert_eq!(
        (qual.as_slice(), sel_u.eval(&ctx, &roster)[0].id),
        (["u1".into()].as_slice(), 4)
    );

    let mut sb = Scoreboard::new();
    sb.add_objective("pts", Crit::Dummy, "赛段积分").unwrap();
    sb.add_objective("gate", Crit::Trigger, "机关门").unwrap();
    sb.set_display(DisplaySlot::Sidebar, Some("pts")).unwrap();
    for e in &roster {
        sb.set_score("pts", &format!("u{}", e.id), e.scores[0].1)
            .unwrap();
    }
    for h in &qual {
        sb.add_score("pts", h, 5).unwrap();
        sb.enable_trigger("gate", h).unwrap();
        assert_eq!(sb.trigger_inc("gate", h).unwrap(), 1);
        assert!(sb.trigger_inc("gate", h).is_err());
    }

    let mut tm = TeamRegistry::new();
    let alpha = tm.create("alpha").unwrap();
    (alpha.color, alpha.friendly_fire) = (TeamColor::Cyan, false);
    (alpha.collision_rule, alpha.prefix) = (CollisionRule::PushOtherTeams, "[甲]".into());
    tm.create("beta").unwrap().color = TeamColor::Gold;
    for (t, m) in [("alpha", "u1"), ("alpha", "u2"), ("beta", "u3")] {
        tm.join(t, m).unwrap();
    }
    assert!(!tm.can_friendly_damage("u1", "u2") && tm.can_friendly_damage("u1", "u3"));
    assert!(!tm.effective_collision("u1", "u2") && tm.effective_collision("u1", "u3"));

    let mut br = BossBarRegistry::new();
    let bar = br.create("arena:stage1", "阶段进度", 40).unwrap();
    (bar.color, bar.style) = (BossBarColor::Blue, BossBarStyle::Notched10);
    for h in &qual {
        bar.add_target(h).unwrap();
    }
    bar.set_value(sb.score("pts", "u1").unwrap().unwrap() as u64);
    assert!((bar.progress() - 0.5).abs() < 1e-12);

    let snap = Hud {
        scoreboard: sb,
        teams: tm,
        bossbars: br,
    };
    let dec = dec_h(&enc_h(&snap).unwrap()).unwrap();
    assert_eq!(
        (
            &dec,
            dec.bossbars.visible_for("u1").len(),
            dec.bossbars.visible_for("u3").len()
        ),
        (&snap, 1, 0)
    );
    let rng = RangeBound {
        min: Some(20),
        max: None,
    };
    let top: Vec<_> = dec
        .scoreboard
        .query_range("pts", rng)
        .unwrap()
        .into_iter()
        .map(|e| (e.holder, e.value))
        .collect();
    assert_eq!(
        top,
        vec![("u4".into(), 30), ("u3".into(), 25), ("u1".into(), 20)]
    );

    let mut title = TitleState::new();
    title.set_times(TitleTimes {
        fade_in_ticks: 4,
        stay_ticks: 6,
        fade_out_ticks: 4,
    });
    title.set_subtitle("已就绪");
    title.show_title("阶段一");
    title.show_actionbar("进度 50%", 5);
    assert_eq!(title.phase(), TitlePhase::FadeIn);
    title.tick(4);
    assert_eq!((title.phase(), title.opacity()), (TitlePhase::Stay, 1.0));
    title.tick(1);
    assert_eq!(title.actionbar(), None);
    title.tick(9);
    assert_eq!((title.phase(), title.title()), (TitlePhase::Hidden, None));
}

#[test]
fn order_independent_determinism_for_hud_snapshot_and_selector() {
    assert_eq!(build_hud(false), build_hud(true));
    let fwd = [
        ent(10, "player", true, 0.0, None, None, 0),
        ent(20, "player", true, 1.0, None, None, 0),
        ent(30, "player", true, 2.0, None, None, 0),
    ];
    let mut rev = fwd.clone();
    rev.reverse();
    let sel = TargetSelector::parse("@a[sort=random]").unwrap();
    let ctx = SelectorContext {
        origin: [0.0; 3],
        sender_id: None,
        seed: 0xDEAD_BEEF,
    };
    let ids = |xs: &[Ent]| sel.eval(&ctx, xs).iter().map(|e| e.id).collect::<Vec<_>>();
    assert_eq!(ids(&fwd), ids(&rev));
}

#[test]
fn creator_block_snapshot_roundtrip_and_large_64bit_coords() {
    let mut cmd = Cbs::new(Cbk::Chain, true, false, "  set pts @p 1 \n\n title @a ok ");
    let p = Pol::default();
    let r0 = cmd.evaluate_trigger(p, true, false);
    let r1 = cmd.evaluate_trigger(p, true, true);
    assert_eq!((r0, r1), (Ctr::SkippedCondition, Ctr::Execute));
    cmd.record_outcome(true);
    let cs = Cbsnap::Command(cmd.clone());
    assert_eq!(dec_cb(&enc_cb(&cs).unwrap()).unwrap(), cs);
    assert_eq!(cmd.command_lines(), vec!["set pts @p 1", "title @a ok"]);

    let origin: [Coord; 3] = [12_000_000_000, -4_000_000_000, -9_500_000_000];
    let st = St {
        name: "relay:hall".into(),
        mode: StructureMode::Load,
        offset: [-3_000_000_000, 128, 4_500_000_000],
        size: [8, 4, 6],
        rotation: StructureRotation::Cw90,
        mirror: StructureMirror::LeftRight,
        integrity_bp: MAX_INTEGRITY_BP - 250,
        ..St::default()
    };
    let bytes = enc_cb(&Cbsnap::Structure(st.clone())).unwrap();
    let Cbsnap::Structure(dec) = dec_cb(&bytes).unwrap() else {
        panic!("expected structure")
    };
    let (w1, w2) = (
        dec.resolve_world_coord(origin, [1, 2, 3]),
        st.resolve_world_coord(origin, [1, 2, 3]),
    );
    assert_eq!((&dec, w1), (&st, w2));
    let ov = dec.resolve_world_coord([0, Coord::MAX, 0], [0, 0, 0]);
    assert_eq!(ov, Err(Se::CoordOverflow));

    let jg = Jg {
        target_pool: "world:hall".into(),
        name: "a".into(),
        target_name: "b".into(),
        final_state: "stone".into(),
        facing: BlockFacing::North.rotate_cw(),
    };
    let js = Cbsnap::Jigsaw(jg);
    assert_eq!(dec_cb(&enc_cb(&js).unwrap()).unwrap(), js);
}

#[test]
fn malformed_snapshot_payloads_rejected_for_hud_and_creator_blocks() {
    let hw = enc_h(&Hud::default()).unwrap();
    let (mut bad_crc, mut trail) = (hw.clone(), hw.clone());
    bad_crc[6] ^= 0x01;
    trail.push(0xAA);
    assert!(dec_h(&hw[..4]).is_err() && dec_h(&bad_crc).is_err() && dec_h(&trail).is_err());

    let cmd = Cbs::new(Cbk::Impulse, false, false, "ping");
    let w = enc_cb(&Cbsnap::Command(cmd)).unwrap();
    let v = SNAPSHOT_VERSION + 1;
    assert_eq!(dec_cb(&w[..5]), Err(Sce::TooShort));
    assert!(matches!(mut_cb(&w, 0, b'X'), Err(Sce::BadMagic(_))));
    assert!(matches!(mut_cb(&w, 4, v), Err(Sce::UnsupportedVersion(_))));
    assert_eq!(mut_cb(&w, 5, 99), Err(Sce::UnknownTag(99)));
    let f = mut_cb(&w, 7, 0x80);
    assert!(matches!(f, Err(Sce::InvalidFlags("command", _))));
    let mut crc_bad = w;
    crc_bad[6] ^= 0x02;
    let c = dec_cb(&crc_bad);
    assert!(matches!(c, Err(Sce::ChecksumMismatch { .. })));

    let st_err = enc_cb(&Cbsnap::Structure(St {
        size: [-1, 1, 1],
        ..St::default()
    }));
    assert_eq!(st_err, Err(Sce::NegativeSize([-1, 1, 1])));
    let jg = Jg {
        target_pool: "bad pool".into(),
        name: "p".into(),
        ..Jg::default()
    };
    assert_eq!(
        enc_cb(&Cbsnap::Jigsaw(jg)),
        Err(Sce::InvalidJigsawField("target_pool"))
    );
}
