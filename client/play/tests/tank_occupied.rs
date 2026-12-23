//! 铸造机罐里剩着别的铁水时，提示写明剩的是什么；照提示拆下重放，罐就空了。

#![cfg(feature = "factory")]

mod factory_bare;

use factory_bare::Site;
use mw_world::BlockPos;

fn held(s: &Site, at: BlockPos) -> Option<(u32, u32)> {
    let read = |m: &mw_machine::Machine| m.tanks_in[0].read().unwrap().contents();
    s.state.industry.read_machine(at, read).unwrap()
}

#[test]
fn a_leftover_melt_is_named_and_replacing_the_caster_clears_it() {
    let mut s = Site::open(303);
    let at = BlockPos::new(5, 1, 8);
    s.set(at, "base:caster_t2");
    s.beats(10);

    // 两条配方要的铁水不同：罐里装甲的，点选乙。
    let ind = &mut s.state.industry;
    let melts: Vec<(u32, u32)> = ind
        .shop
        .recipes_at(at)
        .iter()
        .filter_map(|r| Some((r.id, r.fluids.inputs.first()?.0)))
        .collect();
    let (_, left) = melts[0];
    let &(other, _) = melts.iter().find(|melt| melt.1 != left).unwrap();
    ind.with_machine(at, |unit| {
        unit.tanks_in[0].write().unwrap().fill(left, 100).unwrap();
    });
    ind.set_machine_recipe(at, Some(other)).unwrap();
    s.beats(10);
    let says = s.status(at);
    assert!(says.contains("罐里还剩"), "{says}");
    assert_eq!(held(&s, at), Some((left, 100)));

    s.clear(at);
    s.beats(10);
    s.set(at, "base:caster_t2");
    s.beats(10);
    assert_eq!(held(&s, at), None, "拆下重放后罐是空的");
}
