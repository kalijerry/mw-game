//! 便携流体盘、熵变臂和充能手杖：拿在手上点下去，世界里跟着变。

use super::rig::*;
use mw_player::FrameInput;
use mw_world::BlockRegistry;

const TANK: [i32; 3] = [1, 0, 1];
const PORT: [i32; 3] = [2, 0, 1];
const SPOT: [i32; 3] = [-2, 0, 1];

fn sneak_use(rig: &mut Rig, rel: [i32; 3]) {
    let [x, y, z] = rel.map(|v| v as f32);
    rig.aim([x + 0.5, y + 0.5, z]);
    let mut input = FrameInput::default();
    input.movement.sneak = true;
    // 服务端要先收到下蹲的姿势。
    for _ in 0..10 {
        rig.frame(input);
        rig.server_tick();
    }
    input.use_pressed = true;
    input.use_held = true;
    rig.frame(input);
    input.use_pressed = false;
    input.use_held = false;
    for _ in 0..10 {
        rig.frame(input);
        rig.server_tick();
    }
    rig.beats(10);
}

fn use_with(rig: &mut Rig, key: &str, rel: [i32; 3]) {
    rig.hold(key, 1);
    rig.use_block(rel);
    rig.beats(10);
}

/// 网络里的水，毫升。
fn water(rig: &mut Rig) -> u64 {
    let view = rig.server_view(TERM);
    let fluid = view.lines.iter().filter(|l| l.fluid);
    fluid.map(|l| l.count).sum()
}

/// 储罐旁边放导入口收一阵，返回网络里的水，再把口拆掉。
fn drain_into_network(rig: &mut Rig) -> u64 {
    rig.set_block(PORT, "base:vault_port_in");
    rig.beats(60);
    let got = water(rig);
    rig.set_block(PORT, "base:air");
    got
}

/// 围住一格水，水泵经两节管道给储罐灌水，灌完拆掉挨着储罐的那节。
fn tank_of_water(rig: &mut Rig) {
    for rel in [[-3, 0, 0], [-3, 0, 2]] {
        rig.set_block(rel, "base:stone");
    }
    rig.set_block([-3, 0, 1], "base:water");
    rig.set_block([-2, 0, 1], "base:water_pump_t0");
    rig.set_block([-1, 0, 1], "base:fluid_pipe_t0");
    rig.set_block([0, 0, 1], "base:fluid_pipe_t0");
    rig.set_block(TANK, "base:tank");
    rig.beats(10);
    for rel in [[-1, 0, 1], [0, 0, 1]] {
        rig.point_pipe(rel, "arrow:0");
    }
    rig.beats(600);
    rig.set_block([0, 0, 1], "base:air");
    rig.beats(10);
}

#[test]
fn the_fluid_disk_empties_a_tank_and_fills_it_again() {
    let mut rig = Rig::open();
    rig.build();
    // 机柜换成线缆，储罐旁的导入口才接得上库网。
    rig.set_block(CABINET, "base:vault_line_light");
    rig.hold("vault_disk_fluid_1", 1);
    rig.use_block(RACK);
    rig.until("盘离手", |r| r.count("vault_disk_fluid_1") == 0);
    tank_of_water(&mut rig);

    use_with(&mut rig, "vault_pocket_disk_fluid", TANK);
    rig.beats(20);
    assert_eq!(drain_into_network(&mut rig), 0, "罐里没水了");

    rig.hold("vault_pocket_disk_fluid", 0);
    sneak_use(&mut rig, TANK);
    rig.beats(20);
    assert!(drain_into_network(&mut rig) > 0, "水回到了罐里");
}

#[test]
fn the_entropy_tool_heats_and_cools_a_block() {
    let mut rig = Rig::open();
    rig.build();
    rig.set_block(SPOT, "base:cobble");
    let pos = rig.at(SPOT);
    let id = |r: &Rig, name: &str| r.game.registry().lookup(name).unwrap();
    let (stone, cobble) = (id(&rig, "base:stone"), id(&rig, "base:cobble"));
    use_with(&mut rig, "vault_tool_entropy", SPOT);
    rig.until("圆石烧成石头", |r| r.game.block(pos) == Some(stone));
    sneak_use(&mut rig, SPOT);
    rig.until("石头冻裂成圆石", |r| {
        r.game.block(pos) == Some(cobble)
    });
}

#[test]
fn the_charged_staff_fells_a_mob_in_a_few_swings() {
    let mut rig = Rig::open();
    rig.build();
    let at = rig.at([0, 0, 1]);
    rig.hold("vault_tool_staff", 1);
    let line = format!(
        "/summon base:mob_wanderer {} {} {} persistent",
        at.x as f64 + 0.5,
        at.y,
        at.z as f64 + 0.5
    );
    let mob = |r: &Rig| {
        let all = r.game.actor_instances(1.0);
        all.iter()
            .find(|a| a.kind_name == "base:mob_wanderer")
            .map(|a| a.pos)
    };
    rig.command(line, |r| mob(r).is_some());
    let mut swings = 0;
    while let Some(p) = mob(&rig) {
        assert!(swings < 6, "手杖几下就该打倒");
        swings += 1;
        let origin = rig.at([0, 0, 0]);
        rig.aim([
            (p[0] - origin.x as f64) as f32,
            (p[1] - origin.y as f64) as f32 + 0.9,
            (p[2] - origin.z as f64) as f32,
        ]);
        rig.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        rig.beats(20);
    }
}
