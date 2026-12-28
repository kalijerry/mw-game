use super::super::super::life_tick_tests::{host, P, SPOT};
use super::super::super::terrain::TerrainModule;
use super::*;
use crate::authority::hash_ticket;
use mw_mod_diet::Intensity;
use mw_mod_player::PlayerRead;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_world::{Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

const DIM: &str = "base:near";
const SITE: [i64; 3] = [2, 0, 2];

/// 石头地上一个 3×3×2 的气密小间，控制台嵌在地板里；屋外一排日照板和设备。
fn chunk(names: &NameTable, hole: bool) -> Chunk {
    let mut chunk = Chunk::default();
    let mut put = |x: u8, y: u8, z: u8, name: &str| {
        let id = names.names().iter().position(|n| n == name).unwrap();
        chunk.set(LocalPos::new(x, y, z), BlockId(id as u32));
    };
    for x in 0..16 {
        for z in 0..16 {
            put(x, 0, z, "base:stone");
        }
    }
    for x in 1..=5 {
        for z in 1..=5 {
            put(x, 3, z, "base:stone");
            if x == 1 || x == 5 || z == 1 || z == 5 {
                put(x, 1, z, "base:stone");
                put(x, 2, z, "base:stone");
            }
        }
    }
    if hole {
        put(3, 3, 3, "base:air");
    }
    put(2, 0, 2, CONSOLE);
    let outside = outpost::blocks().filter(|b| *b != CONSOLE && *b != outpost::SOLAR);
    for (z, block) in (0..).zip(outside) {
        put(7, 1, z, block);
    }
    for z in 0..4 {
        put(8, 1, z, outpost::SOLAR);
    }
    chunk
}

/// 站在外域小间里的玩家。
fn inside(hole: bool) -> AuthorityState {
    let mut st = host(Intensity::Standard, 20);
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    mw_sandbox::append_tool_tail(&mut catalog).unwrap();
    let (all, recipes) = catalog.build().unwrap();
    st.players = crate::authority::players::Players::new(Arc::new(all), Arc::new(recipes));
    st.admit_player(P, None, SPOT, 0);
    st.players.give(P, "coal", 1, 0).unwrap();
    let mut all_names: Vec<String> = vec!["base:air".into(), "base:stone".into()];
    all_names.extend(outpost::blocks().map(String::from));
    let names = NameTable::from_names(all_names.clone());
    st.catalog.block_names = all_names;
    let mut set = ModuleSet::new();
    let home = (ChunkPos::new(0, 0, 0), chunk(&names, hole));
    set.add(TerrainModule::new(names, [home].into()));
    let world = set.build(WorldConfig::default()).unwrap();
    let id = DimensionId::parse(DIM).unwrap();
    st.add_extra_dim_for_test(id.clone(), world, Default::default());
    st.route.dims.mount(id.clone());
    st.route.dims.switch(P, id.clone()).unwrap();
    st.players.change_dimension(P, DIM, Some(SPOT));
    let ticket = hash_ticket(&[P.0 as u8; 32]);
    st.grants
        .grant(ticket, P, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.stand_for_test(P, SPOT);
    st
}

fn open(st: &mut AuthorityState, op: u64) {
    let who = (P, OpId(op), 0, Digest(0));
    let id = DimensionId::parse(DIM).unwrap();
    st.in_dim(&id, |st| use_console(st, who, SITE))
        .unwrap()
        .unwrap();
}

fn run(st: &mut AuthorityState, secs: u64) {
    for _ in 0..secs {
        st.step_outposts().unwrap();
        st.tick_protection(P, 1000, 0).unwrap();
    }
}

fn dried(st: &AuthorityState) -> u32 {
    let snap = st.players.snap(P, Some(SPOT));
    let id = snap.registry().id("dried_berry").unwrap();
    snap.core(P.0).unwrap().active().inv.count(id)
}

/// 气密的前哨里不耗防护额度，种植舱攒下的口粮能取成浆果干。
#[test]
fn a_sealed_outpost_shelters_and_feeds() {
    let mut st = inside(false);
    open(&mut st, 1);
    run(&mut st, 900);
    assert!(
        !st.route.dims.current(P).dim.is_main(),
        "没有防护服也住得下"
    );
    open(&mut st, 2);
    assert!(dried(&st) > 0);
}

/// 屋顶漏了就没有庇护，额度耗尽被送回本土。
#[test]
fn a_leaking_room_does_not_shelter() {
    let mut st = inside(true);
    open(&mut st, 1);
    run(&mut st, 201);
    assert!(st.route.dims.current(P).dim.is_main());
}

#[test]
fn a_returning_pod_carries_ice_from_the_home_chest() {
    let mut st = inside(false);
    let items = st.chests.items().clone();
    let ice = items.id("ice").unwrap();
    let mut site = outpost::fresh();
    site.water = 0;
    st.story
        .voyage
        .outposts
        .insert((DIM.to_owned(), SITE), site);
    let mut chest = mw_mod_containers::Chest::new(9, items);
    chest.give(mw_items::ItemStack::new(ice, 64));
    let mut chests = [([0, 0, 0], chest)];
    let water = |st: &AuthorityState| st.story.voyage.outposts[&(DIM.to_owned(), SITE)].water;

    // 没有货舱到家，或者到家的是别处的舱，这里都收不到。
    st.resupply_outposts(DIM, 0, &mut chests, Some(ice));
    st.resupply_outposts("base:far", 1, &mut chests, Some(ice));
    assert_eq!((water(&st), chests[0].1.count_of(ice.0)), (0, 64));

    // 一舱的冰够装满大半个水箱，装不下的留在箱子里。
    st.resupply_outposts(DIM, 1, &mut chests, Some(ice));
    assert_eq!((water(&st), chests[0].1.count_of(ice.0)), (3600, 4));
}

#[test]
fn stations_read_this_second_share_water() {
    let mut st = inside(false);
    let (rich, dry) = ((DIM.to_owned(), SITE), (DIM.to_owned(), [40, 0, 2]));
    let mut full = outpost::fresh();
    full.water = 3600;
    let mut empty = outpost::fresh();
    empty.water = 0;
    st.story.voyage.outposts.insert(rich.clone(), full);
    st.story.voyage.outposts.insert(dry.clone(), empty);
    let water = |st: &AuthorityState, k| st.story.voyage.outposts[k].water;

    // 有一座没读到（区块没载着）时不匀。
    st.share_outposts(std::slice::from_ref(&dry));
    assert_eq!((water(&st, &rich), water(&st, &dry)), (3600, 0));
    st.share_outposts(&[rich.clone(), dry.clone()]);
    assert_eq!((water(&st, &rich), water(&st, &dry)), (3590, 9));
}
