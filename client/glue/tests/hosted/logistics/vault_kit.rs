//! 库网测试的摆放和读数：摆一套设备、插盘、存取、看终端里有什么、数箱子。
use mw_net::{Carried, GearOp, RemotePage, TerminalView, VaultOp};
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

/// 按相对 `base` 的位置逐个摆下，再走几拍让服务端的工厂和库网认得它们。
pub fn build(b: &mut Stepper, base: [i32; 3], parts: &[([i32; 3], &str)]) {
    for &(at, name) in parts {
        b.set([base[0] + at[0], base[1] + at[1], base[2] + at[2]], name)
            .unwrap();
    }
    b.beats(20).unwrap();
}

/// 终端（或盘架、各种口）此刻的内容。
pub fn view(b: &mut Stepper, at: BlockPos) -> TerminalView {
    b.vault(at, None).unwrap().expect("那里是在线的库网设备")
}

/// 网络里某种物品的数量。
pub fn stored(b: &mut Stepper, term: BlockPos, key: &str) -> u64 {
    let lines = view(b, term).lines;
    lines.iter().filter(|l| l.key == key).map(|l| l.count).sum()
}

/// 网络里所有东西的总数。
pub fn total(b: &mut Stepper, term: BlockPos) -> u64 {
    view(b, term).lines.iter().map(|l| l.count).sum()
}

/// 盘架第 `bay` 格里那张盘的物品名和已用量。
pub fn disk(b: &mut Stepper, rack: BlockPos, bay: usize) -> Option<(String, u64)> {
    let Some(RemotePage::Drive(bays)) = view(b, rack).page else {
        panic!("不是盘架窗口");
    };
    let slot = bays.get(bay).cloned().flatten();
    slot.map(|d| (d.item, d.used))
}

/// 主背包里第一格 `key` 的格号。
pub fn slot_of(b: &Stepper, key: &str) -> u16 {
    let item = b.items.id(key).expect(key);
    let slots = b.inv.inv.slots();
    let at = slots.iter().position(|s| s.is_some_and(|s| s.item == item));
    at.unwrap_or_else(|| panic!("背包里没有 {key}")) as u16
}

/// 要一张盘插进盘架。
pub fn insert_disk(b: &mut Stepper, rack: BlockPos, key: &str, bay: u8) {
    b.hold(key, 1).unwrap();
    let op = GearOp::RackInsert {
        slot: slot_of(b, key),
        bay,
        disk: Carried::default(),
    };
    b.vault_op(rack, VaultOp::Gear(op)).unwrap();
    b.until("盘离手", |b| b.count(key) == 0).unwrap();
}

/// 从背包往网络里存 `qty` 个。
pub fn put(b: &mut Stepper, term: BlockPos, key: &str, qty: u32) -> Result<(), String> {
    let op = VaultOp::Put {
        slot: slot_of(b, key),
        item: key.into(),
        qty,
    };
    b.vault_op(term, op)
}

/// 要 `qty` 个并全部存进网络。一次最多一叠。
pub fn stock(b: &mut Stepper, term: BlockPos, key: &str, qty: u32) {
    assert_eq!(b.count(key), 0, "存之前背包里不该有 {key}");
    b.hold(key, qty).unwrap();
    put(b, term, key, qty).unwrap();
    b.until("存完离手", |b| b.count(key) == 0).unwrap();
}

/// 从网络取到背包。
pub fn take(b: &mut Stepper, term: BlockPos, key: &str, qty: u32) -> Result<(), String> {
    let item = key.into();
    b.vault_op(term, VaultOp::Take { item, qty })
}

/// 要 `qty` 个 `key`，整格快移进箱子。
pub fn fill(b: &mut Stepper, chest: BlockPos, key: &str, qty: u32) {
    b.hold(key, qty).unwrap();
    let op = SlotOp {
        region: Region::Player,
        kind: KIND_QUICK,
        slot: slot_of(b, key),
        slot2: 0,
        button: 0,
        count: qty,
    };
    let at = [chest.x, chest.y, chest.z];
    b.slots(Window::Container(at), &[op]).unwrap();
    b.until("进了箱子", |b| b.count(key) == 0).unwrap();
}

/// 箱子里某种物品的数量。
pub fn in_chest(b: &mut Stepper, chest: BlockPos, key: &str) -> u32 {
    let data = b.chest(chest).unwrap().expect("那里是个箱子");
    b.game.install_remote_chest(chest, &data).unwrap();
    let id = b.items.id(key).expect(key).0;
    let store = b.game.chest_at(chest).unwrap();
    let n = store.read().unwrap().count_of(id);
    n
}
