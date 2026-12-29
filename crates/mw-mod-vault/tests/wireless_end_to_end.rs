//! 无头端到端验收：玩家在远外域通过便携无线库网终端下成自动合成订单并取回成品，
//! 同时覆盖分档解锁、常驻区块协作、中继频道隔离、断电保护、确定性与存档往返。

use mw_mod_vault::{VaultModule, VaultSystem, VAULT_ID};
use mw_runtime::{ModuleSet, RawCmd, System, World, WorldConfig};

const INGOT: u32 = 10;
const GEAR: u32 = 20;

fn run_cmd(w: &mut World, op: u64, player: u64, text: &str) -> Result<Vec<u8>, String> {
    let rev = w.revision(VAULT_ID).unwrap();
    w.submit(RawCmd {
        target: VAULT_ID.into(),
        player,
        op,
        expected_revision: rev,
        payload: text.as_bytes().to_vec(),
    })
    .map(|r| r.output)
    .map_err(|e| format!("{e:?}"))
}

fn setup_base(threads: usize) -> (World, u64) {
    let mut mods = ModuleSet::new();
    mods.add(VaultModule);
    let mut w = mods
        .build(WorldConfig {
            seed: 91,
            tick_ms: 50,
            threads,
        })
        .unwrap();
    let cmds = [
        "place 0 0 0 vault_hub_core",
        "place 1 0 0 vault_line_trunk",
        "place 1 1 0 vault_term",
        "place 2 0 0 vault_rack",
        "disk_add 2 0 0 item 2 0",
        &format!("insert 1 1 1 0 item {INGOT} 20"),
        "ap_add 1 0 0 0 0 4 1",
        &format!("wt_card_add 1 1 {INGOT} 2 {GEAR} 1 1000"),
        "wt_bind 1 100 1 0 0 0 0",
    ];
    let mut op = 1;
    for c in cmds {
        run_cmd(&mut w, op, 1, c).unwrap();
        op += 1;
    }
    (w, op)
}

#[test]
fn outer_dimension_remote_order_crafting_and_retrieval_end_to_end() {
    let (mut w, mut op) = setup_base(1);
    let far = "2 100000 64 -100000 1 1 0";

    // Local/Base 档均禁止在远外域访问或下单。
    assert!(run_cmd(
        &mut w,
        op,
        1,
        &format!("wt_query 1 100 1 {far} item {INGOT}")
    )
    .is_err());
    op += 1;
    run_cmd(&mut w, op, 1, "wt_upgrade 1 100 base").unwrap();
    op += 1;
    assert!(run_cmd(
        &mut w,
        op,
        1,
        &format!("wt_order 1 100 2 {far} {GEAR} 2 1 1")
    )
    .is_err());
    op += 1;

    // 升级至 CrossDim，但主基地核心区块尚未同步常驻票据时仍被拒绝。
    run_cmd(&mut w, op, 1, "wt_upgrade 1 100 cross_dim").unwrap();
    op += 1;
    assert!(run_cmd(
        &mut w,
        op,
        1,
        &format!("wt_order 1 100 2 {far} {GEAR} 2 1 1")
    )
    .is_err());
    op += 1;

    // 同步来自 LoadTickets 的常驻区块票据后，成功在远外域下单。
    run_cmd(&mut w, op, 1, "ticket_sync 0 0 0 0 1 1 perm").unwrap();
    op += 1;
    let bat_before = u32::from_le_bytes(
        run_cmd(&mut w, op, 1, "wt_battery 1 100")
            .unwrap()
            .try_into()
            .unwrap(),
    );
    op += 1;
    let job_bytes = run_cmd(
        &mut w,
        op,
        1,
        &format!("wt_order 1 100 2 {far} {GEAR} 3 2 1"),
    )
    .unwrap();
    let job_id = u64::from_le_bytes(job_bytes.try_into().unwrap());
    op += 1;

    // 推进前原料已预留（20 - 6 = 14），任务运行中，且跨维直连扣 3 点电。
    let rem_ingot = u64::from_le_bytes(
        run_cmd(
            &mut w,
            op,
            1,
            &format!("wt_query 1 100 3 {far} item {INGOT}"),
        )
        .unwrap()
        .try_into()
        .unwrap(),
    );
    op += 1;
    assert_eq!(rem_ingot, 14);
    assert_eq!(
        run_cmd(&mut w, op, 1, &format!("wt_job 1 {job_id}")).unwrap(),
        vec![0]
    );
    op += 1;
    let bat_after = u32::from_le_bytes(
        run_cmd(&mut w, op, 1, "wt_battery 1 100")
            .unwrap()
            .try_into()
            .unwrap(),
    );
    op += 1;
    assert_eq!(bat_before - bat_after, 6);

    // 推进游戏时间：2 路处理核并行处理 3 批 1000ms 配方，2000ms 完成。
    w.advance(2_050).unwrap();
    assert_eq!(
        run_cmd(&mut w, op, 1, &format!("wt_job 1 {job_id}")).unwrap(),
        vec![1]
    );
    op += 1;

    // 远外域通过便携终端取回全部 3 个成品。
    let got = u64::from_le_bytes(
        run_cmd(
            &mut w,
            op,
            1,
            &format!("wt_extract 1 100 4 {far} item {GEAR} 3"),
        )
        .unwrap()
        .try_into()
        .unwrap(),
    );
    op += 1;
    assert_eq!(got, 3);
    let left = u64::from_le_bytes(
        run_cmd(
            &mut w,
            op,
            1,
            &format!("wt_query 1 100 5 {far} item {GEAR}"),
        )
        .unwrap()
        .try_into()
        .unwrap(),
    );
    assert_eq!(left, 0);

    // 完成后系统回到空闲态，不空转。
    w.step().unwrap();
    assert_eq!(w.step().unwrap().systems_run, 0);
}

#[test]
fn wireless_relay_commands_and_save_restore_roundtrip() {
    let mut sys = VaultSystem::empty();
    for c in [
        "place 0 0 0 vault_hub_core",
        "place 1 0 0 vault_line_trunk",
        "place 1 1 0 vault_term",
        "place 2 0 0 vault_rack",
        "disk_add 2 0 0 item 1 0",
        "ap_add 1 0 0 0 0 4 1",
        "wt_bind 1 7 1 0 0 0 0",
        "wt_upgrade 1 7 cross_dim",
        "ticket_sync 0 0 0 0 1 1 perm",
        "ticket_sync 2 625 4 -625 1 1 perm",
        "relay_add 1 11 1 5 power tx enhanced 0 0 0 0 1 50",
        "relay_add 1 12 1 5 power rx enhanced 2 10000 64 -10000 1 50",
        "relay_add 1 13 1 6 power rx enhanced 2 10000 64 -10000 1 50",
    ] {
        sys.command_as(1, 0, c.as_bytes()).unwrap();
    }
    // 频道 5 不能给频道 6 输电；同频道输电扣除待机与损耗。
    assert!(sys.command_as(1, 0, b"relay_transfer 1 11 13 100").is_err());
    let ok = sys
        .command_as(1, 100, b"relay_transfer 1 11 12 200")
        .unwrap();
    assert_eq!(u64::from_le_bytes(ok[0..8].try_into().unwrap()), 200);
    assert_eq!(u64::from_le_bytes(ok[8..16].try_into().unwrap()), 170);
    assert_eq!(u64::from_le_bytes(ok[16..24].try_into().unwrap()), 12);

    // 存档往返完全一致。
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(1, &[1, 2, 3]).is_err());
}

#[test]
fn remote_order_is_independent_of_step_size_and_threads() {
    let run = |threads: usize, step_ms: Option<u64>| -> u64 {
        let (mut w, mut op) = setup_base(threads);
        for c in [
            "wt_upgrade 1 100 cross_dim",
            "ticket_sync 0 0 0 0 1 1 perm",
            &format!("wt_order 1 100 1 2 100000 64 -100000 1 1 0 {GEAR} 2 1 1"),
        ] {
            run_cmd(&mut w, op, 1, c).unwrap();
            op += 1;
        }
        match step_ms {
            Some(dt) => {
                let mut t = 0;
                while t < 2_000 {
                    w.advance(dt).unwrap();
                    t += dt;
                }
            }
            None => {
                w.advance(2_000).unwrap();
            }
        }
        u64::from_le_bytes(
            run_cmd(
                &mut w,
                op,
                1,
                &format!("wt_query 1 100 2 2 100000 64 -100000 1 1 0 item {GEAR}"),
            )
            .unwrap()
            .try_into()
            .unwrap(),
        )
    };
    let expected = run(1, None);
    assert_eq!(expected, 2);
    assert_eq!(run(1, Some(50)), expected);
    assert_eq!(run(4, Some(250)), expected);
}
