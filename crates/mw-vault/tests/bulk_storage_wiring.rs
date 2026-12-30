use mw_vault::bulk::{self, CELL_CAPACITY, LAYER_CELLS, MAX_LAYERS};
use mw_vault::media::{Medium, Refusal, Store};
use mw_vault::vault::{PortAccess, Vault};
use mw_vault::Key;

const IRON: Key = 10;
const COPPER: Key = 11;
const WATER: Key = 20;
const OIL: Key = 21;

fn item_bulk(layers: u32, key: Key) -> Store {
    let mut s = bulk::store(Medium::Item);
    s.limits = bulk::limits(layers);
    assert!(bulk::lock(&mut s, Some(key)));
    s
}

fn fluid_bulk(layers: u32) -> Store {
    let mut s = bulk::store(Medium::Fluid);
    s.limits = bulk::limits(layers);
    s
}

#[test]
fn layer_limits_scale_exactly_and_clamp_at_max_layers() {
    assert_eq!(bulk::limits(0).kinds, 1);
    assert_eq!(bulk::limits(0).total, 0);

    for layers in 1..=MAX_LAYERS {
        let lim = bulk::limits(layers);
        let expected = u64::from(layers) * u64::from(LAYER_CELLS) * CELL_CAPACITY;
        assert_eq!(lim.kinds, 1);
        assert_eq!(lim.total, expected);
    }

    let full = bulk::limits(MAX_LAYERS);
    assert_eq!(full.total, 500_000_000_000);
    assert_eq!(bulk::limits(MAX_LAYERS + 1), full);
    assert_eq!(bulk::limits(u32::MAX), full);
}

#[test]
fn initial_bulk_stores_and_disk_guards() {
    let mut item = bulk::store(Medium::Item);
    assert!(bulk::is_bulk(&item));
    assert_eq!(item.priority, 9);
    assert_eq!(bulk::locked(&item), None);
    assert!(!item.void_overflow);
    assert_eq!(item.limits, bulk::limits(0));
    assert_eq!(
        item.insert(IRON, 1),
        mw_vault::media::Stored {
            taken: 0,
            reason: Some(Refusal::NotAllowed),
        }
    );
    assert!(!bulk::set_void(&mut item, true));

    let mut fluid = bulk::store(Medium::Fluid);
    assert!(bulk::is_bulk(&fluid));
    assert_eq!(fluid.priority, -9);
    assert!(fluid.whitelist.is_none());
    assert!(!fluid.void_overflow);
    assert!(!bulk::lock(&mut fluid, Some(WATER)));
    assert!(!bulk::set_void(&mut fluid, true));

    let mut disk = Store::disk(Medium::Item, 1).unwrap();
    assert!(!bulk::is_bulk(&disk));
    assert!(!bulk::lock(&mut disk, Some(IRON)));
    assert!(!bulk::set_void(&mut disk, true));
}

#[test]
fn lock_rebinding_and_void_reset_after_empty() {
    let mut s = item_bulk(1, IRON);
    assert!(bulk::set_void(&mut s, true));
    assert!(s.void_overflow);

    let cap = bulk::limits(1).total;
    assert_eq!(s.insert(IRON, 500).taken, 500);
    assert_eq!(s.count(IRON), 500);

    // 非空时禁止改绑，原有锁与超量销毁状态保持不变。
    assert!(!bulk::lock(&mut s, Some(COPPER)));
    assert!(!bulk::lock(&mut s, None));
    assert_eq!(bulk::locked(&s), Some(IRON));
    assert!(s.void_overflow);

    // 重复绑定同一种物品视为无变更，保留超量销毁开关。
    assert!(bulk::lock(&mut s, Some(IRON)));
    assert!(s.void_overflow);

    // 清空后允许改绑，且自动关闭超量销毁防止误删新物品。
    assert_eq!(s.extract(IRON, cap), 500);
    assert_eq!((s.used(), s.kinds()), (0, 0));
    assert!(bulk::lock(&mut s, Some(COPPER)));
    assert_eq!(bulk::locked(&s), Some(COPPER));
    assert!(!s.void_overflow);
    assert_eq!(s.insert(IRON, 1).reason, Some(Refusal::NotAllowed));
    assert_eq!(s.insert(COPPER, 42).taken, 42);

    // 清空后也可取消绑定回到拒收状态。
    assert_eq!(s.extract(COPPER, 42), 42);
    assert!(bulk::lock(&mut s, None));
    assert_eq!(bulk::locked(&s), None);
    assert_eq!(s.insert(COPPER, 1).reason, Some(Refusal::NotAllowed));
}

#[test]
fn fluid_bulk_rejects_mixed_kind_and_rebinds_after_empty() {
    let mut s = fluid_bulk(1);
    let cap = bulk::limits(1).total;

    assert_eq!(s.insert(WATER, 1_000).taken, 1_000);
    let mixed = s.insert(OIL, 100);
    assert_eq!((mixed.taken, mixed.reason), (0, Some(Refusal::KindsFull)));
    assert_eq!(s.used(), 1_000);
    assert_eq!(s.count(OIL), 0);

    // 排空后可自由接纳第一种新流入的流体。
    assert_eq!(s.extract(WATER, cap), 1_000);
    assert_eq!((s.used(), s.kinds()), (0, 0));
    let rebound = s.insert(OIL, 2_500);
    assert_eq!((rebound.taken, rebound.reason), (2_500, None));
    assert_eq!(s.count(OIL), 2_500);
    assert_eq!(s.insert(WATER, 1).reason, Some(Refusal::KindsFull));
}

#[test]
fn overflow_truncation_and_void_mode_boundaries() {
    let cap = bulk::limits(1).total;
    let mut s = item_bulk(1, IRON);

    let first = s.insert(IRON, cap - 10);
    assert_eq!((first.taken, first.reason), (cap - 10, None));
    assert!(s.has_space());

    // 未开启超量销毁时按剩余容量截断并报 TotalFull。
    let trunc = s.insert(IRON, 25);
    assert_eq!((trunc.taken, trunc.reason), (10, Some(Refusal::TotalFull)));
    assert_eq!((s.used(), s.count(IRON)), (cap, cap));
    assert!(!s.has_space());

    let rejected = s.insert(IRON, 1);
    assert_eq!(
        (rejected.taken, rejected.reason),
        (0, Some(Refusal::TotalFull))
    );

    // 开启超量销毁后同种物品记为全收但库存封顶；异种物品仍被拒收。
    assert!(bulk::set_void(&mut s, true));
    assert!(s.has_space());
    let voided = s.insert(IRON, 1_000);
    assert_eq!((voided.taken, voided.reason), (1_000, None));
    assert_eq!((s.used(), s.count(IRON)), (cap, cap));

    let wrong = s.insert(COPPER, 100);
    assert_eq!((wrong.taken, wrong.reason), (0, Some(Refusal::NotAllowed)));

    // 零层巨库即使打开超量销毁也不得吞没输入。
    let mut zero = item_bulk(0, IRON);
    assert!(bulk::set_void(&mut zero, true));
    assert!(!zero.has_space());
    let zero_out = zero.insert(IRON, 50);
    assert_eq!(
        (zero_out.taken, zero_out.reason),
        (0, Some(Refusal::TotalFull))
    );
    assert_eq!(zero.used(), 0);
}

#[test]
fn conservation_and_extreme_value_overflow_protection() {
    let cap = bulk::limits(MAX_LAYERS).total;
    let mut s = item_bulk(MAX_LAYERS, IRON);

    let planned = s.room_for(IRON, u64::MAX);
    assert_eq!(
        (planned.taken, planned.reason),
        (cap, Some(Refusal::TotalFull))
    );
    let inserted = s.insert(IRON, u64::MAX);
    assert_eq!(inserted, planned);
    assert_eq!((s.used(), s.count(IRON)), (cap, cap));

    assert!(bulk::set_void(&mut s, true));
    let voided = s.insert(IRON, u64::MAX);
    assert_eq!((voided.taken, voided.reason), (u64::MAX, None));
    assert_eq!((s.used(), s.count(IRON)), (cap, cap));

    let got = s.extract(IRON, u64::MAX);
    assert_eq!(got, cap);
    assert_eq!((s.used(), s.kinds()), (0, 0));

    // 多轮存取守恒校验。
    assert!(bulk::set_void(&mut s, false));
    let mut kept = 0u64;
    for amount in [1u64, 999, 1_000_000, CELL_CAPACITY, cap] {
        let res = s.insert(IRON, amount);
        kept += res.taken;
        assert_eq!(s.used(), kept);
        assert_eq!(s.count(IRON), kept);
    }
    let half = s.extract(IRON, kept / 2);
    kept -= half;
    assert_eq!(s.used(), kept);
    assert_eq!(s.extract(IRON, u64::MAX), kept);
    assert_eq!((s.used(), s.kinds()), (0, 0));
}

#[test]
fn vault_wiring_routes_item_and_fluid_bulks_by_priority() {
    let mut v = Vault::new();
    let mut item_disk = Store::disk(Medium::Item, 1).unwrap();
    item_disk.insert(IRON, 30);
    v.add_disk(1, item_disk);
    v.add_disk(2, item_bulk(1, IRON));

    // 物品巨库优先级 9，同种物品优先存入巨库；取出先耗普通盘。
    let dep = v.insert(Medium::Item, IRON, 100);
    assert_eq!((dep.stored, dep.rest, dep.reason), (100, 0, None));
    assert_eq!(v.store(2).unwrap().count(IRON), 100);
    assert_eq!(v.store(1).unwrap().count(IRON), 30);

    assert_eq!(v.extract(Medium::Item, IRON, 50), 50);
    assert_eq!(v.store(1).unwrap().count(IRON), 0);
    assert_eq!(v.store(2).unwrap().count(IRON), 80);

    // 异种物品跳过锁定巨库，落入普通盘。
    let other = v.insert(Medium::Item, COPPER, 40);
    assert_eq!((other.stored, other.rest, other.reason), (40, 0, None));
    assert_eq!(v.store(1).unwrap().count(COPPER), 40);
    assert_eq!(v.store(2).unwrap().count(COPPER), 0);

    // 流体巨库优先级 -9，先填满液盘，溢出才落入巨库；取出先抽巨库。
    v.add_disk(3, Store::disk(Medium::Fluid, 1).unwrap());
    v.add_disk(4, fluid_bulk(1));
    let fdep = v.insert(Medium::Fluid, WATER, 70_000);
    assert_eq!((fdep.stored, fdep.rest, fdep.reason), (70_000, 0, None));
    assert_eq!(v.store(3).unwrap().count(WATER), 64_000);
    assert_eq!(v.store(4).unwrap().count(WATER), 6_000);

    assert_eq!(v.extract(Medium::Fluid, WATER, 10_000), 10_000);
    assert_eq!(v.store(4).unwrap().count(WATER), 0);
    assert_eq!(v.store(3).unwrap().count(WATER), 60_000);
}

#[test]
fn vault_wiring_void_overflow_and_read_only_port() {
    let mut v = Vault::new();
    let mut bulk_store = item_bulk(1, IRON);
    assert!(bulk::set_void(&mut bulk_store, true));
    let cap = bulk::limits(1).total;
    assert_eq!(bulk_store.insert(IRON, cap).taken, cap);
    v.add_disk(1, Store::disk(Medium::Item, 1).unwrap());
    v.add_disk(2, bulk_store);

    // 巨库满且开启超量销毁时，同种物品全部被巨库吞掉，不溢出到普通盘。
    let dep = v.insert(Medium::Item, IRON, 500);
    assert_eq!((dep.stored, dep.rest, dep.reason), (500, 0, None));
    assert_eq!(v.store(1).unwrap().count(IRON), 0);
    assert_eq!(v.store(2).unwrap().count(IRON), cap);

    // 只读外部接口接入巨库时，库存可见但不可写入或取出。
    let mut ro_vault = Vault::new();
    let ro = PortAccess { read_only: true };
    ro_vault.attach(900, 1, ro, || {
        let mut s = fluid_bulk(1);
        s.insert(WATER, 4_000);
        s
    });
    assert_eq!(ro_vault.total(Medium::Fluid, WATER), 4_000);
    assert_eq!(ro_vault.extract(Medium::Fluid, WATER, 4_000), 0);
    let ro_dep = ro_vault.insert(Medium::Fluid, WATER, 100);
    assert_eq!(
        (ro_dep.stored, ro_dep.rest, ro_dep.reason),
        (0, 100, Some(Refusal::ReadOnly))
    );
}
