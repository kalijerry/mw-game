//! 干式贮存场的可选盐循环。入口中的夹钳、处理机、电池与升级件可重复使用。
//! 取料和交付都在既有的贮存场节拍内完成，两条支路分别处理堵塞。
use crate::device::Run;
use crate::ports::Role::{ItemIn, ItemOut};
use mw_reactor::breeder::{Controls, Cycle};

const SOURCES: [&str; 3] = ["source_rod_t1", "source_rod_t2", "source_rod_t3"];
const DRIVES: [&str; 3] = ["accelerator_t1", "accelerator_t2", "accelerator_t3"];
const OUTPUTS: [&str; 4] = [
    "source_rod_depleted",
    "fission_rod_spent",
    "decay_pellet",
    "decay_pellet_spent",
];

pub(crate) const INPUTS: &[&str] = &[
    "fission_rod_cooled",
    "salt",
    "rod_tongs",
    "regulator",
    "fuel_salt_processor_t4",
    "decay_generator_t1",
    "decay_pellet",
    SOURCES[0],
    SOURCES[1],
    SOURCES[2],
    DRIVES[0],
    DRIVES[1],
    DRIVES[2],
];

// 入口和出口共用设备的物品编号表，不增加独立登记清单。
pub(crate) fn keys() -> impl Iterator<Item = &'static &'static str> {
    INPUTS.iter().chain(OUTPUTS.iter())
}
fn present(r: &Run<'_>, key: &str) -> bool {
    r.ids
        .item(key)
        .is_some_and(|id| r.ports.items_in(ItemIn, id) > 0)
}
fn tier(r: &Run<'_>, keys: [&str; 3]) -> u8 {
    keys.iter()
        .rposition(|key| present(r, key))
        .map_or(0, |i| i as u8 + 1)
}

fn load(c: &mut Cycle, r: &Run<'_>) {
    let Some(need) = c.salt_needed() else { return };
    let Some(salt) = r.ids.item("salt") else {
        return;
    };
    if !present(r, "rod_tongs") || r.ports.items_in(ItemIn, salt) < u32::from(need) {
        return;
    }
    let level = tier(r, SOURCES);
    if level == 0 {
        return;
    }
    let Some(source) = r.ids.item(SOURCES[usize::from(level - 1)]) else {
        return;
    };
    if c.load(level) {
        r.ports.take_items(ItemIn, source, 1);
        r.ports.take_items(ItemIn, salt, u32::from(need));
    }
}

fn flush(c: &mut Cycle, r: &Run<'_>) {
    for (i, count) in c.due().into_iter().enumerate() {
        if count == 0 {
            continue;
        }
        if let Some(id) = r.ids.item(OUTPUTS[i]) {
            let put = r.ports.put_items(ItemOut, id, u32::from(count));
            c.deliver(i, put as u8);
        }
    }
}

pub(crate) fn tick(c: &mut Cycle, r: &Run<'_>) {
    flush(c, r);
    let Some(pellet) = r.ids.item("decay_pellet") else {
        return;
    };
    let controls = Controls {
        drive: tier(r, DRIVES),
        regulate: present(r, "regulator"),
        stock: r.ports.items_out(ItemOut, pellet),
        process: present(r, "fuel_salt_processor_t4"),
    };
    c.regulate(controls);
    load(c, r);
    if c.accepts_pellet()
        && present(r, "decay_generator_t1")
        && r.ports.take_items(ItemIn, pellet, 1) == 1
    {
        c.insert_pellet();
    }
    c.tick(controls);
    flush(c, r);
}

pub(crate) fn power(c: &Cycle, r: &Run<'_>) -> u64 {
    c.power(tier(r, DRIVES))
}
