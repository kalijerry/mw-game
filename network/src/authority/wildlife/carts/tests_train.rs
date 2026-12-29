//! 动力炉车列推动、炸药矿车引信起爆与加速轨信号通断电回归测试。

use super::tests::{install_floor, make_auth, put_block};
use super::*;
use mw_sandbox::rail::{BOOSTER_BLOCK, RAIL_BLOCK};
use mw_transport::{CART_CHEST_KIND, CART_FURNACE_KIND, CART_TNT_KIND};
use mw_world::{BlockPos, ChunkPos};

#[test]
fn furnace_cart_pushes_coupled_cart_and_tnt_fuse_detonates() {
    let (mut st, items) = make_auth();
    install_floor(&mut st, ChunkPos::new(0, 0, 0));
    for x in 1..12 {
        put_block(&mut st, BlockPos::new(x, 1, 5), RAIL_BLOCK);
    }
    let loco = st
        .wildlife
        .spawn_vehicle(CART_FURNACE_KIND, [2_500, 1_125, 5_500], 90_000)
        .unwrap();
    let rec = st
        .wildlife
        .carts
        .ensure(loco, CART_FURNACE_KIND, &items)
        .unwrap();
    assert!(refuel_furnace_cart(rec, "coal").is_some());

    let cargo = st
        .wildlife
        .spawn_vehicle(CART_CHEST_KIND, [3_500, 1_125, 5_500], 90_000)
        .unwrap();
    st.wildlife.carts.ensure(cargo, CART_CHEST_KIND, &items);

    let tnt = st
        .wildlife
        .spawn_vehicle(CART_TNT_KIND, [8_500, 1_125, 8_500], 0)
        .unwrap();
    let trec = st
        .wildlife
        .carts
        .ensure(tnt, CART_TNT_KIND, &items)
        .unwrap();
    trec.fuse_ms = Some(100);

    for _ in 0..20 {
        st.world.advance(50).unwrap();
        st.step_adrift().unwrap();
    }
    let cargo_pos = st.wildlife.vehicle(cargo).unwrap().1.pos_mm;
    assert!(
        cargo_pos[0] > 4_000,
        "动力炉矿车应推动前方运输箱矿车前行，实际位置={cargo_pos:?}"
    );
    assert!(
        st.wildlife.vehicle(tnt).is_none(),
        "炸药矿车引信归零后应起爆并销毁实体"
    );
    assert!(
        st.wildlife.carts.get(tnt).is_none(),
        "炸药矿车起爆后应清理扩展状态"
    );
}

#[test]
fn wired_booster_accelerates_when_powered_and_brakes_when_unpowered() {
    let (mut st, _) = make_auth();
    install_floor(&mut st, ChunkPos::new(0, 0, 0));
    for x in 1..12 {
        let blk = if (3..=5).contains(&x) {
            BOOSTER_BLOCK
        } else {
            RAIL_BLOCK
        };
        put_block(&mut st, BlockPos::new(x, 1, 7), blk);
    }
    // 接上关闭的拉杆：断电加速轨必须将矿车刹停。
    put_block(&mut st, BlockPos::new(4, 1, 8), "base:lever");
    let cart = st
        .wildlife
        .spawn_vehicle(mw_transport::CART_KIND, [3_500, 1_125, 7_500], 90_000)
        .unwrap();
    for _ in 0..20 {
        st.world.advance(50).unwrap();
        st.step_adrift().unwrap();
        st.step_circuit().unwrap();
    }
    let stopped = st.wildlife.vehicle(cart).unwrap().1.pos_mm;
    assert!(
        stopped[0] < 5_000,
        "断电加速轨不应加速驶离，实际={stopped:?}"
    );

    // 换为开启的拉杆：通电加速轨将矿车推出制动区。
    put_block(&mut st, BlockPos::new(4, 1, 8), "base:lever_on");
    for _ in 0..25 {
        st.world.advance(50).unwrap();
        st.step_circuit().unwrap();
        st.step_adrift().unwrap();
    }
    let launched = st.wildlife.vehicle(cart).unwrap().1.pos_mm;
    assert!(
        launched[0] > 6_000,
        "通电加速轨应提速推出，实际={launched:?}"
    );
}
