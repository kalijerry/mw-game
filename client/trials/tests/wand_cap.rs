//! 谐导棒场景进场后：组装机通着电，放青铜板和控制板能装出端帽。

mod served;

use served::{at, Served};

#[test]
fn the_assembler_makes_a_wand_cap() {
    let trial = Served::trial("wand");
    let assembler = at(2, 1, -4);
    trial.feed(assembler, "plate_bronze", 2);
    trial.feed(assembler, "control_board_t1", 1);
    trial.frames(1_800);
    let taken = trial.stage(move |s| {
        let factory = s.factory().unwrap();
        let id = factory.industry.items().id("wand_cap_t1").unwrap();
        // 和玩家从出料格取走走同一处。
        factory
            .industry
            .with_machine(assembler, |m| m.output.extract(id.0, 1))
    });
    assert_eq!(taken, Some(1), "端帽出料");
}
