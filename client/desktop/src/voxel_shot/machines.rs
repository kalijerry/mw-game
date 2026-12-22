//! 有立体造型的机器排成一排，四个朝向各摆一台，核对占格、朝向和线框。

use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 机器和它在这一排里的横向位置，相对玩家，往南数。
const ROW: &[(&str, i32)] = &[
    ("base:press", -11),
    ("base:press_t2", -9),
    ("base:crusher", -7),
    ("base:smelting_furnace_t1", -5),
    ("base:press_t3", -2),
    ("base:press_t4", 2),
    ("base:assembler_t4", 6),
    ("base:lathe_t3", 9),
    ("base:steam_engine_t2", 13),
];

/// 玩家朝南看：前一排正面朝着玩家，后一排依次转向。
pub(super) fn build(game: &mut VoxelGame) {
    let at = game.player().body.pos.floor().as_ivec3();
    let stone = game.registry().lookup("base:stone");
    for x in -14..=16 {
        for z in 0..=16 {
            for y in -1..=6 {
                let id = if y < 0 { stone } else { None };
                let pos = BlockPos::new(at.x + x, at.y + y, at.z + z);
                game.set_block(pos, id.unwrap_or(AIR));
            }
        }
    }
    for (i, (name, x)) in ROW.iter().enumerate() {
        let Some(id) = game.registry().lookup(name) else {
            eprintln!("没有方块 {name}");
            continue;
        };
        game.set_block(BlockPos::new(at.x + x, at.y, at.z + 7), id);
        let turned = game.registry().variant(id, (i % 3 + 1) as u8);
        let pos = BlockPos::new(at.x + x, at.y, at.z + 13);
        game.set_block(pos, turned.unwrap_or(id));
    }
}

/// 足尺寸压板线的各件和它们离加热炉主格几格。
const LINE: [(&str, i32); 6] = [
    ("mill_furnace", 0),
    ("mill_stand", 13),
    ("press_t5", 19),
    ("mill_stand", 25),
    ("mill_cooling", 34),
    ("mill_coiler", 49),
];

/// `MW_DEMO=plate_line`：在玩家南边铺一片水泥地，摆一条三台机架的压板线，接上电、放好料开起来。
pub(super) fn plate_line(game: &mut VoxelGame) {
    let at = game.player().body.pos.floor().as_ivec3();
    let id = |game: &VoxelGame, name: &str| game.registry().lookup(&format!("base:{name}"));
    let floor = id(game, "concrete").or_else(|| id(game, "stone"));
    for x in -34..=44 {
        for z in -14..=40 {
            for y in -1..=18 {
                let block = if y < 0 { floor } else { None };
                let pos = BlockPos::new(at.x + x, at.y + y, at.z + z);
                game.set_block(pos, block.unwrap_or(AIR));
            }
        }
    }
    let home = BlockPos::new(at.x - 24, at.y, at.z + 8);
    // 每件走道下面正中有个接线柜，电接在卷取机的柜子上。
    let end = home.offset([49, 0, -1]);
    let pieces = LINE.map(|(name, x)| (name, home.offset([x, 0, 0])));
    let power = [
        ("cable_t5", end),
        ("creative_source", end.offset([1, 0, 0])),
    ];
    for (name, pos) in pieces.into_iter().chain(power) {
        match id(game, name) {
            Some(id) => drop(game.set_block(pos, id)),
            None => eprintln!("没有方块 {name}"),
        }
    }
    #[cfg(feature = "factory")]
    start(game, home.offset([19, 0, 0]), end.offset([1, 0, 0]));
}

/// 给主机架放好料、选好配方，把电源调到五档。
#[cfg(feature = "factory")]
fn start(game: &mut VoxelGame, press: BlockPos, source: BlockPos) {
    game.frame(&Default::default(), 0.05);
    let Some(ind) = game.industry() else {
        return;
    };
    // 创造电源默认四档，点一下升到五档。
    ind.use_block(source);
    let item = |key: &str| ind.items().id(key).map(|i| i.0);
    if let (Some(ingot), Some(plate)) = (item("iron_ingot"), item("iron_plate")) {
        let recipes = ind.shop.recipes_at(press);
        let rolls = recipes.iter().find(|r| r.outputs[0].0 == plate);
        if let Err(why) = ind.shop.set_recipe_choice(press, rolls.map(|r| r.id)) {
            eprintln!("压板线没选上配方：{why}");
        }
        ind.with_machine(press, |m| m.input.insert(ingot, 512));
    }
}
