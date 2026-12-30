//! 经济模组（mw-mod-economy）联动集成测试：
//! 任务奖励与收件仓提取、队伍钱包与周期限购、事件发布、编解码拒收、
//! 步长无关确定性及 64 位远坐标隔离。

use mw_economy::Help;
use mw_mod_economy::host::{
    elite_bag_tier, horizontal_blocks, EconomyHost, ELITE_EVENT_BASE, MAX_TIER,
};
use mw_mod_economy::{
    BagIssued, BagOpened, EconomyModule, EconomySnapshot, EconomySystem, ExchangeBought,
    TrophyAwarded, ECONOMY_ID,
};
use mw_runtime::{
    BuildError, Builder, Context, MemoryStore, Module, ModuleSet, RawCmd, Reader, Stage, System,
    Wake, World, WorldConfig,
};
use std::sync::{Arc, Mutex};

const DAY_MS: u64 = 1_200_000;
const OBS_ID: &str = "base:eco_wiring_obs";

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 73,
        tick_ms: 50,
        threads,
    }
}
fn raw(w: &World, player: u64, op: u64, payload: Vec<u8>) -> RawCmd {
    RawCmd {
        target: ECONOMY_ID.into(),
        player,
        op,
        expected_revision: w.snapshot::<EconomySnapshot>().unwrap().0,
        payload,
    }
}
fn ok(w: &mut World, p: u64, op: u64, text: &str) -> Vec<u8> {
    let c = raw(w, p, op, text.as_bytes().to_vec());
    w.submit(c)
        .unwrap_or_else(|e| panic!("{text}: {e:?}"))
        .output
}
fn err(w: &mut World, p: u64, op: u64, text: &str) {
    let c = raw(w, p, op, text.as_bytes().to_vec());
    assert!(w.submit(c).is_err(), "expected error: {text}");
}
fn snap(w: &World) -> &EconomySnapshot {
    w.snapshot::<EconomySnapshot>().unwrap().1
}
fn word(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap())
}

#[derive(Clone, Default)]
struct Obs(Arc<Mutex<[usize; 4]>>);
impl System for Obs {
    type Snapshot = [usize; 4];
    fn name(&self) -> &'static str {
        OBS_ID
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut c = self.0.lock().unwrap();
        let d = [
            ctx.events::<ExchangeBought>().count(),
            ctx.events::<BagIssued>().count(),
            ctx.events::<BagOpened>().count(),
            ctx.events::<TrophyAwarded>().count(),
        ];
        if d.iter().any(|&n| n > 0) {
            for (dst, n) in c.iter_mut().zip(d) {
                *dst += n;
            }
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> [usize; 4] {
        *self.0.lock().unwrap()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}
struct ObsMod(Obs);
impl Module for ObsMod {
    fn id(&self) -> &'static str {
        OBS_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

#[test]
fn later_rewards_inbox_take_wallet_exchange_and_events() {
    let obs = Obs::default();
    let mut set = ModuleSet::new();
    set.add(EconomyModule).add(ObsMod(obs.clone()));
    let mut w = set.build(cfg(1)).unwrap();

    for i in 1..=3 {
        ok(&mut w, 0, i, &format!("later_event {i} 1 kill base:wolf"));
    }
    for i in 10..=14 {
        ok(
            &mut w,
            0,
            i,
            &format!("later_event {i} 1 break base:ore_iron"),
        );
    }
    ok(&mut w, 0, 20, "later_event 20 1 tame base:horse");
    assert_eq!(word(&ok(&mut w, 1, 21, "later_confirm"), 0), 1);

    ok(&mut w, 1, 22, "later_claim later_hunt");
    ok(&mut w, 1, 23, "later_claim later_dig 1");
    let all = ok(&mut w, 1, 24, "later_claim_all");
    assert_eq!((word(&all, 0), word(&all, 1)), (2, 0));
    assert!(snap(&w).unlocked_recipes.contains("base:recipe_saddle"));
    assert_eq!(snap(&w).players[&1].coins, 4);

    // 收件仓提取回执校验、边界拒收、提空删除。
    err(&mut w, 1, 25, "take coal 0");
    err(&mut w, 1, 26, "take coal 5");
    err(&mut w, 1, 27, "take missing 1");
    let rcpt = ok(&mut w, 1, 28, "take coal 4");
    let mut r = Reader::new(&rcpt);
    assert_eq!(
        (r.str().unwrap(), r.u32().unwrap(), r.is_empty()),
        ("coal", 4, true)
    );
    assert!(!snap(&w).players[&1].inbox.contains_key("coal"));

    // 团队钱包 + 门槛拦截 + 解锁兑换 + 跨日重置。
    ok(&mut w, 0, 30, "stage_set 1 2");
    ok(&mut w, 0, 31, "team_credit 12");
    ok(&mut w, 0, 32, "online 2");
    ok(&mut w, 1, 33, "wallet_deposit personal team 3");
    assert_eq!(word(&ok(&mut w, 1, 34, "wallet_toggle"), 0), 1);
    ok(&mut w, 0, 35, "gate_set wire crusher");
    err(&mut w, 1, 36, "buy wire 1");
    ok(&mut w, 0, 37, "gate_set wire");
    assert_eq!(word(&ok(&mut w, 1, 38, "buy wire 4"), 0), 128);
    assert_eq!(snap(&w).team_coins, 3);
    err(&mut w, 1, 39, "buy wire 1");
    w.advance(DAY_MS).unwrap();
    ok(&mut w, 1, 40, "buy wire 1");
    assert_eq!(snap(&w).team_coins, 0);

    // 引导栈、奖励袋开启与奖杯事件。
    ok(&mut w, 1, 41, "help base:crusher");
    assert_eq!(
        snap(&w).players[&1].help,
        Help::Guide("base:guide_crusher".into())
    );
    err(&mut w, 1, 42, "help base:unknown_item");
    ok(&mut w, 1, 43, "back");
    assert_eq!(snap(&w).players[&1].help, Help::None);
    ok(&mut w, 0, 44, "bag_issue 50 1 1");
    ok(&mut w, 1, 45, "open 1 0");
    ok(&mut w, 0, 46, "milestone first_wire 60 1");
    w.step().unwrap();
    assert_eq!(w.dropped_events(), 0);
    assert_eq!(*obs.0.lock().unwrap(), [2, 1, 1, 1]);
}

#[test]
fn multiplayer_isolation_and_command_guards() {
    let mut set = ModuleSet::new();
    set.add(EconomyModule);
    let mut w = set.build(cfg(1)).unwrap();
    for (op, (p, c)) in [
        (0, "stage_set 2 2"),
        (0, "reward 2 1"),
        (0, "bag_issue 77 2 1"),
        (2, "buy wire 1"),
    ]
    .into_iter()
    .enumerate()
    {
        ok(&mut w, p, op as u64 + 1, c);
    }
    let before = w.digest();
    err(&mut w, 1, 5, "buy 2 wire 1");
    err(&mut w, 1, 6, "bag_open 2 1 0 1");
    err(&mut w, 1, 7, "take wire 1");
    err(&mut w, 0, 8, &format!("bag_issue {} 2 1", 1u64 << 63));
    assert!(w.submit(raw(&w, 0, 9, vec![0xFF, 0xFE])).is_err());
    assert_eq!(w.digest(), before);

    let mut sys = EconomySystem::empty();
    sys.command_as(0, 5_000, b"reward 1 1").unwrap();
    assert!(sys.command_as(0, 4_999, b"reward 1 1").is_err());
}

fn parse_cmd(item: &str) -> (u64, &str) {
    item.split_once('|')
        .map_or((0, item), |(w, r)| (w.parse().unwrap(), r))
}

#[test]
fn save_restore_round_trip_and_corrupt_payloads_rejected() {
    let mut sys = EconomySystem::empty();
    let cmds = "reward 1 1;stage_set 1 2;team_credit 10;online 2;gate_set wire crusher;station_add st1 base:lever;station_work st1 base:lever 1;1|wallet_toggle;1|fav wire;1|layout;bag_issue 12 1 1;1|bag_boost 0;1|open 1 0;gate_set wire;1|buy wire 1;milestone wired 33 1;1|help base:crusher";
    for (p, c) in cmds.split(';').map(parse_cmd) {
        sys.command_as(p, 1_000, c.as_bytes()).unwrap();
    }
    // 不调用 tick()，确保待发队列事件也参与往返编解码。
    let (saved, v) = (sys.save(), sys.version());
    let restored = sys.restore(v, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert_eq!(restored.snapshot(), sys.snapshot());

    assert!(sys.restore(v + 1, &saved).is_err());
    for cut in [0, 1, 4, 8, saved.len() / 2, saved.len() - 1] {
        assert!(sys.restore(v, &saved[..cut]).is_err(), "cut={cut}");
    }
    let mut extra = saved.clone();
    extra.push(0xAA);
    assert!(sys.restore(v, &extra).is_err());
    let mut bad_len = saved;
    let idx = bad_len.len() - 12;
    bad_len[idx] ^= 0xFF;
    assert!(sys.restore(v, &bad_len).is_err());
}

fn drive(threads: usize, step_ms: u64, reload: bool) -> (u64, EconomySnapshot) {
    let build = || {
        let mut s = ModuleSet::new();
        s.add(EconomyModule);
        s.build(cfg(threads)).unwrap()
    };
    let mut w = build();
    let cmds = "stage_set 1 2;team_credit 15;online 2;1|wallet_toggle;1|buy wire 2;later_event 1 1 kill base:wolf;later_event 2 1 kill base:wolf;later_event 3 1 kill base:wolf;1|later_claim later_hunt;bag_issue 200 1 2;1|open 2 0;1|help base:crusher";
    for (i, (p, c)) in cmds.split(';').map(parse_cmd).enumerate() {
        ok(&mut w, p, i as u64 + 1, c);
    }
    let (mut elapsed, total) = (0u64, DAY_MS * 2);
    while elapsed < total {
        let d = step_ms.min(total - elapsed);
        w.advance(d).unwrap();
        elapsed += d;
        if reload && elapsed == DAY_MS {
            let mut store = MemoryStore::default();
            w.save(&mut store).unwrap();
            let mut next = build();
            next.load(&mut store).unwrap();
            w = next;
        }
    }
    (w.digest(), snap(&w).clone())
}

#[test]
fn step_size_and_thread_determinism_with_midrun_reload() {
    let r = drive(1, DAY_MS * 2, false);
    assert_eq!(drive(1, 20_000, false), r);
    assert_eq!(drive(2, 100_000, true), r);
    assert_eq!(drive(4, 100_000, false), r);
}

#[test]
fn far_64bit_coord_isolation_and_host_dedup() {
    // 使用超出 32 位有符号范围的 64 位毫米坐标验证距离计算无溢出且忽略 y。
    let d_pos = horizontal_blocks([3_000_000_000_000, -999_000_000, 4_000_000_000_000]);
    let d_neg = horizontal_blocks([-3_000_000_000_000, 123_456_789, -4_000_000_000_000]);
    assert_eq!((d_pos, d_neg), (u32::MAX, u32::MAX));
    assert_eq!(elite_bag_tier(1, d_pos), MAX_TIER);

    let mut host = EconomyHost::new(42);
    let near = host.elite_kill(1_000, (10, 1), (1, 0)).unwrap();
    let far = host.elite_kill(1_000, (11, 2), (1, d_pos)).unwrap();
    assert_eq!((near[0].1, far[0].1), (1, 2));

    let bytes = host.save();
    let mut back = EconomyHost::open(42, Some(&bytes)).unwrap();
    assert_eq!(back.save(), bytes);
    assert!(back.elite_kill(2_000, (10, 1), (1, 0)).unwrap().is_empty());
    assert!(back
        .elite_kill(2_000, (ELITE_EVENT_BASE, 1), (1, 0))
        .is_err());
    assert!(back.elite_kill(2_000, (12, 0), (1, 0)).is_err());
    assert!(EconomyHost::open(42, Some(&bytes[..3])).is_err());
    let mut extra = bytes;
    extra.push(1);
    assert!(EconomyHost::open(42, Some(&extra)).is_err());
}
