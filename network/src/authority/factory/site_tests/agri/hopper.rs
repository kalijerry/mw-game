//! 鱼篓只向正下方的漏斗出货，满载、上锁、手取与日志重放都共用同一份库存。
use super::*;
use crate::authority::chests::ChestHost;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use mw_mod_containers::hopper::{HOPPER_PERIOD_MS, HOPPER_SLOTS};
use mw_mod_containers::Access;

const TRAP: BlockPos = BlockPos::new(5, 4, 5);
const HOP: [Coord; 3] = [5, 3, 5];

fn ready() -> (tempfile::TempDir, AuthorityState) {
    let (dir, mut st, snap) = state_with_blocks(&[
        (TRAP, "base:fish_trap"),
        (TRAP.offset([1, 0, 0]), "base:water"),
        (TRAP.offset([0, -1, 0]), "base:hopper_floor"),
        (TRAP.offset([0, -2, 0]), "base:chest"),
    ]);
    let items = st.players.registry().fresh();
    st.chests = ChestHost::new(Arc::new(items));
    st.chests
        .containers
        .set_slots(HOP, vec![None; HOPPER_SLOTS]);
    st.chests.containers.set_slots([5, 2, 5], vec![None; 27]);
    let revs = [([0, 0, 0], 1)].into();
    st.world.advance(1_200_000).unwrap();
    st.factory
        .as_mut()
        .unwrap()
        .step(&snap, &revs, 1_200_000)
        .unwrap();
    st.step_hoppers().unwrap();
    assert_eq!(counts(&st), (2, 0, 0));
    (dir, st)
}

fn counts(st: &AuthorityState) -> (u32, u32, u32) {
    let tray = st.factory.as_ref().unwrap().state().site_tray(TRAP);
    let raw = st.chests.items().id("fish_raw").unwrap();
    let count = |pos| {
        st.chests
            .containers
            .get(pos)
            .unwrap()
            .slots()
            .iter()
            .flatten()
            .filter(|s| s.item == raw)
            .map(|s| s.count)
            .sum()
    };
    (
        tray.iter().map(|(_, n)| *n).sum(),
        count(HOP),
        count([5, 2, 5]),
    )
}

fn beat(st: &mut AuthorityState) {
    st.world.advance(HOPPER_PERIOD_MS).unwrap();
    st.step_hoppers().unwrap();
}

#[test]
fn hopper_and_tray_replay_together_and_hand_takes_only_the_remainder() {
    let (_dir, mut st) = ready();
    let logs = tempfile::tempdir().unwrap();
    st.storage.handoff = Some(HandoffLog::open(logs.path()).unwrap());
    beat(&mut st);
    assert_eq!(counts(&st), (1, 1, 0));
    let (_other, mut after) = ready();
    after.storage.handoff = st.storage.handoff.take();
    recover(&mut after, 0).unwrap();
    assert_eq!(counts(&after), (1, 1, 0));
    let player = PlayerId(11);
    admit_near(&mut st, player, TRAP);
    prep_op(&mut st, player, 101, OpId(1), Digest(1));
    run_factory_cmd(
        &mut st,
        &[0; 32],
        (player, OpId(1), Digest(1)),
        &take_cmd(TRAP, "fish_raw", 1, 0),
        10,
    )
    .unwrap();
    beat(&mut st);
    assert_eq!(counts(&st), (0, 0, 1));
    let fish = st.players.registry().id("fish_raw").unwrap();
    assert_eq!(st.players.core(player).unwrap().active().inv.count(fish), 1);
}

#[test]
fn locked_or_full_hopper_leaves_the_tray_intact() {
    let (_dir, mut st) = ready();
    let mut lock = Access::placed(11);
    assert!(lock.install(11, true));
    st.chests
        .containers
        .locks
        .set([5, 4, 5], Some(Arc::new(lock)));
    beat(&mut st);
    assert_eq!(counts(&st), (2, 0, 0));
    st.chests.containers.locks.set([5, 4, 5], None);
    let stone = st.chests.items().id("stone").unwrap();
    let full = Some(ItemStack::new(stone, st.chests.items().max_stack(stone)));
    st.chests
        .containers
        .set_slots(HOP, vec![full; HOPPER_SLOTS]);
    st.chests.containers.set_slots([5, 2, 5], vec![full; 27]);
    beat(&mut st);
    assert_eq!(counts(&st), (2, 0, 0));
    assert_eq!(st.factory.as_ref().unwrap().rev(), 0);
}
