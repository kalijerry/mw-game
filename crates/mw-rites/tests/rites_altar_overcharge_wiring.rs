//! mw-rites 核心子模块接线集成测试：祭台、熬釜、生质、超限、复制与失稳保护。

use mw_rites::*;

fn roundtrip<T: RiteState + std::fmt::Debug + Eq>(state: &T) -> T {
    let bytes = state.to_bytes();
    let decoded = T::from_bytes(&bytes).expect("有效状态应可无损往返");
    assert_eq!(&decoded, state);
    decoded
}

fn plant(count: u32, weight: u32) -> Plant {
    Plant { count, weight }
}

#[test]
fn altar_scan_truncation_spend_and_circle_wiring() {
    assert_eq!(ALTAR_RADIUS, 8);
    assert_eq!(
        altar_score(&[plant(9, u32::MAX / 2), plant(6, u32::MAX)]),
        u32::MAX
    );

    let plants = [plant(8, 2), plant(2, 3)];
    let mut coarse = EnvAltar::new(&plants);
    let mut fine = coarse.clone();
    assert_eq!((coarse.cap(), coarse.regen_per_s()), (1800, 18));

    coarse.step(10_000);
    for _ in 0..40 {
        fine.step(250);
    }
    assert_eq!(coarse, fine);
    assert_eq!(coarse.to_bytes(), fine.to_bytes());
    assert_eq!(coarse.cur(), 180);

    // 储量不足时原子拒收，不改动现有储量与毫单位小数。
    coarse.step(1);
    let before = coarse.clone();
    assert_eq!(coarse.spend(181), Err(RiteError::Insufficient(1)));
    assert_eq!(coarse, before);

    // 缩减植物得分会立刻将内部毫单位截断到新上限。
    coarse.step(200_000);
    assert_eq!(coarse.cur(), 1800);
    coarse.update(&[plant(1, 5)]);
    assert_eq!((coarse.cur(), coarse.cap()), (500, 500));
    roundtrip(&coarse);

    // 篡改存档使毫单位超出上限应被校验拒绝。
    let bad = br#"[1,{"score":1,"milli":100001}]"#;
    assert!(EnvAltar::from_bytes(bad).is_err());

    // 法阵半径与阶数边界核对。
    for radius in 0..=8u32 {
        let tier = circle_tier(radius);
        assert!(check_circle(radius, tier).is_ok());
        if tier < 3 {
            assert!(matches!(
                check_circle(radius, tier + 1),
                Err(RiteError::TierTooLow(_))
            ));
        }
    }
}

#[test]
fn cauldron_mod_cost_capacity_and_overflow_rejection() {
    let mods = [
        (Mod::Base, 2u32),
        (Mod::Delay, 1),
        (Mod::Boost, 2),
        (Mod::Spread, 2),
        (Mod::Concentrate, 2),
    ];
    for (m, cost) in mods {
        assert_eq!(mod_cost(m), cost);
        assert_eq!(add_mod(u32::MAX, m), Err(RiteError::NoCapacity));
        for used in 0..=6u32 {
            let expected = used
                .checked_add(cost)
                .filter(|&n| n <= 6)
                .ok_or(RiteError::NoCapacity);
            assert_eq!(add_mod(used, m), expected);
        }
    }
    let used = add_mod(0, Mod::Base).unwrap();
    let used = add_mod(used, Mod::Concentrate).unwrap();
    let used = add_mod(used, Mod::Delay).unwrap();
    assert_eq!(add_mod(used, Mod::Delay), Ok(6));
    assert_eq!(add_mod(6, Mod::Concentrate), Err(RiteError::NoCapacity));
}

#[test]
fn life_altar_runes_account_conservation_and_upkeep_determinism() {
    for (capacity_ml, speed_per_s) in [(0, 5), (2000, 0), (u32::MAX, 5)] {
        let bad = Runes {
            capacity_ml,
            speed_per_s,
        };
        assert!(Altar::with_runes(AltarTier::T2, 1, 1, bad).is_err());
    }

    let altar = Altar::new(AltarTier::T2, 0, 0).unwrap();
    assert_eq!((altar.cap_ml(), altar.speed_per_s()), (10_000, 20));
    assert_eq!(altar.run_ms(0, 0, 0), 0);
    // 供给速率 >= 灌注速率时，直接按灌注速率结算。
    assert_eq!(altar.run_ms(400, 0, 20), 20_000);
    assert_eq!(altar.run_ms(400, 0, 50), 20_000);
    // 初始存量超过祭坛上限时，快速阶段最多使用 cap_ml()。
    assert_eq!(altar.run_ms(10_100, 50_000, 10), 500_000 + 10_000);

    // 账户边界、拒收原子性与粗细步长确定性。
    assert_eq!(Account::new(0, 0), Err(RiteError::NoCapacity));
    assert_eq!(Account::new(4, 0), Err(RiteError::NoCapacity));
    assert_eq!(Account::new(1, 5_001), Err(RiteError::NoCapacity));
    assert_eq!(reactor_ml(u32::MAX), u32::MAX);

    let mut acc = Account::new(1, 4_999).unwrap();
    assert_eq!(acc.deposit(2), Err(RiteError::NoCapacity));
    assert_eq!(acc.balance_ml(), 4_999);
    assert!(!acc.tick_upkeep(5_000));
    assert_eq!(acc.balance_ml(), 4_999);
    assert!(matches!(acc.start_zone(), Err(RiteError::Refused(_))));
    assert_eq!(acc.balance_ml(), 4_999);

    acc.deposit(1).unwrap();
    acc.start_zone().unwrap();
    acc.deposit(2_000).unwrap();
    let mut fine = acc.clone();
    assert!(acc.tick_upkeep(10_000));
    for _ in 0..100 {
        assert!(fine.tick_upkeep(100));
    }
    assert_eq!(acc, fine);
    assert_eq!(roundtrip(&acc).balance_ml(), 1_900);

    assert!(Account::from_bytes(br#"[1,{"orb":1,"milli_ml":5000001,"started":false}]"#).is_err());
    assert!(Account::from_bytes(br#"[1,{"orb":0,"milli_ml":0,"started":false}]"#).is_err());
}

#[test]
fn overcharge_rejection_refund_and_snapshot_wiring() {
    for (regular_max, over_cost, load_max) in [(2, [16, 32], 3), (3, [0, 32], 3), (3, [16, 32], 2)]
    {
        let rules = ModuleRules {
            regular_max,
            over_cost,
            load_max,
        };
        assert!(Tool::with_rules(vec![], rules).is_err());
    }
    assert!(Tool::new(vec![Module { level: 3, over: 1 }]).is_err());
    assert!(Tool::new(vec![Module { level: 6, over: 3 }]).is_err());
    assert!(Tool::new(vec![Module { level: 5, over: 2 }; 2]).is_err());

    let mut tool = Tool::new(vec![Module { level: 3, over: 0 }, Module::default()]).unwrap();
    let mut stock = [0u32; 10];
    assert!(matches!(
        tool.raise(9, &mut stock),
        Err(RiteError::Refused(_))
    ));
    assert!(matches!(
        tool.undo_over(9, &mut stock),
        Err(RiteError::Refused(_))
    ));
    assert!(matches!(
        tool.undo_over(0, &mut stock),
        Err(RiteError::Refused(_))
    ));

    // 单项谐质不足时原子拒收，不扣除另一项库存。
    stock[RIGID] = 20;
    stock[HEAT] = 10;
    assert_eq!(tool.raise(0, &mut stock), Err(RiteError::Insufficient(6)));
    assert_eq!((stock[RIGID], stock[HEAT], tool.load()), (20, 10, 0));

    // 正常升级不消耗谐质，超限后回退返还一半消耗。
    tool.raise(1, &mut stock).unwrap();
    assert_eq!(tool.modules()[1].level, 1);
    assert_eq!((stock[RIGID], stock[HEAT]), (20, 10));

    stock[HEAT] = 20;
    tool.raise(0, &mut stock).unwrap();
    assert_eq!(
        (tool.modules()[0].over, stock[RIGID], stock[HEAT]),
        (1, 4, 4)
    );
    roundtrip(&tool);

    // 返还发生 u32 溢出时原子拒收。
    let mut max_stock = [u32::MAX; 10];
    assert_eq!(
        tool.undo_over(0, &mut max_stock),
        Err(RiteError::NoCapacity)
    );
    assert_eq!(tool.modules()[0].over, 1);

    tool.undo_over(0, &mut stock).unwrap();
    assert_eq!(tool.modules()[0].over, 0);
    assert_eq!((stock[RIGID], stock[HEAT]), (12, 12));
}

#[test]
fn replicate_order_rejection_conservation_and_display() {
    let mut spec = [0u32; 10];
    spec[FLOW] = 3;
    spec[ASH] = 2;
    let mut stock = [10u32; 10];

    let zero = reserve_order(&spec, 0, &mut stock, true);
    assert_eq!(zero, Reply::Ready { ms: 0, energy: 0 });
    assert_eq!(zero.to_string(), "需要 0 毫秒和 0 能量");
    assert_eq!(stock, [10; 10]);

    let huge_n = reserve_order(&spec, u32::MAX, &mut stock, true);
    assert_eq!(huge_n, Reply::Refuse("订单过大"));
    assert_eq!(huge_n.to_string(), "订单过大");
    assert_eq!(stock, [10; 10]);

    // 溢出发生在谐质翻倍阶段时同样被拒绝，copy_cost 则保持饱和预览。
    let big_spec = [u32::MAX; 10];
    assert_eq!(copy_cost(&big_spec)[0], u32::MAX);
    assert_eq!(
        plan_order(&big_spec, 1, &stock, true),
        Reply::Refuse("订单过大")
    );

    // 多个谐质同时不足时返回首个缺口，且不部分扣除前序谐质。
    stock[FLOW] = 5;
    stock[ASH] = 0;
    let wait = reserve_order(&spec, 1, &mut stock, true);
    assert_eq!(wait, Reply::Wait { lacking: (FLOW, 1) });
    assert_eq!(wait.to_string(), "缺流 1");
    assert_eq!(stock, [10, 5, 10, 10, 10, 10, 10, 10, 10, 0]);

    stock[FLOW] = 10;
    let wait_ash = reserve_order(&spec, 1, &mut stock, true);
    assert_eq!(wait_ash, Reply::Wait { lacking: (ASH, 4) });
    assert_eq!(wait_ash.to_string(), "缺烬 4");
    assert_eq!(stock[FLOW], 10);

    // 完整预订与分解守恒。
    stock[ASH] = 4;
    let before = stock;
    let ready = reserve_order(&spec, 1, &mut stock, true);
    assert_eq!(
        ready,
        Reply::Ready {
            ms: 6_000,
            energy: 120
        }
    );
    let (refund, energy) = dissolve(&spec);
    assert_eq!(energy, 40);
    for i in 0..10 {
        assert_eq!(stock[i] + refund[i] + spec[i], before[i]);
    }
}

#[test]
fn warp_table_halted_inflight_and_protection_wiring() {
    let mut table = Table::default();
    assert!(table.can_start());
    assert_eq!(table.on_craft(19, true, 0), Ok(WarpNotice::None));
    assert_eq!(table.on_craft(1, true, 0), Ok(WarpNotice::Warn));
    assert_eq!(table.on_craft(19, true, 0), Ok(WarpNotice::Warn));
    assert_eq!(table.on_craft(1, true, 0), Ok(WarpNotice::Stop));
    assert!(!table.can_start());

    // 停机后即使本次不产生失稳也拒绝启动新批次。
    assert_eq!(table.on_craft(0, false, 10), Err(BatchRefuse::Halted));
    assert_eq!(BatchRefuse::Halted.to_string(), "失稳停机，需要稳谐砖");
    assert_eq!(BatchRefuse::OutputProtected.to_string(), "输出保护");

    // 停机后已开始批次仍受输出保护约束，拒绝时不改动计数器。
    assert_eq!(
        table.finish_started(5, false, 4),
        Err(BatchRefuse::OutputProtected)
    );
    assert_eq!(table.counter(), 40);
    table.wipe_cloth();
    assert_eq!(roundtrip(&table).counter(), 40);

    // 极端溢出饱和。
    assert_eq!(
        table.finish_started(u32::MAX, true, 0),
        Ok(WarpNotice::Stop)
    );
    assert_eq!(table.counter(), u32::MAX);
    table.stabilize();
    assert_eq!(table.counter(), 0);
    assert!(table.can_start());
}
