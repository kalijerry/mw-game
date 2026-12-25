//! 大量野生动物同时活动时，服务端一拍和生物同步各段的耗时。默认不跑：
//! `CROWD=64,1000 cargo test --release --lib crowd_bench -- --ignored --nocapture`。
use super::HusbandryServer;
use crate::authority::state::{refresh_publications, AuthorityState};
use crate::authority::wildlife::{Query, Wildlife, WildlifeClient};
use crate::authority::{hash_ticket, TerrainModule};
use mw_mod_husbandry::host::actor_specs;
use mw_runtime::{MemoryStore, ModuleSet, PackPlan, WorldConfig};
use mw_session::PlayerId;
use mw_world::{BlockId, Chunk, ChunkPos, Coord, LocalPos, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

const TICKET: [u8; 32] = [31; 32];
const ME: PlayerId = PlayerId(1);
const HALF: i64 = 18;

fn rig() -> AuthorityState {
    let mut chunks = BTreeMap::new();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 4, z), BlockId(1));
        }
    }
    for x in -HALF..HALF {
        for z in -HALF..HALF {
            chunks.insert(ChunkPos::new(x, 0, z), floor.clone());
        }
    }
    let loaded: BTreeSet<_> = chunks.keys().copied().collect();
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        mw_mod_husbandry::host::TROUGH_BLOCK.into(),
    ]));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
    let world = set
        .build(WorldConfig {
            seed: 7,
            tick_ms: 50,
            ..Default::default()
        })
        .unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names.clone(),
        Default::default(),
        Default::default(),
    );
    let mut store = MemoryStore::default();
    let kinds = actor_specs();
    st.wildlife =
        Wildlife::open_with(&mut store, 7, 0, &loaded, Default::default(), &kinds).unwrap();
    let ordered: Vec<_> = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| m.id == super::HUSBANDRY_PACK)
        .collect();
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    use mw_mod_husbandry::host::{ITEMS_JSON, RECIPES_JSON};
    catalog.append(ITEMS_JSON, RECIPES_JSON).unwrap();
    if !catalog.has_item(super::FLEECE_ITEM) {
        let none = r#"{"recipes":[]}"#;
        let fleece = mw_mod_husbandry::host::FLEECE_ITEM_JSON;
        catalog.append(fleece, none).unwrap();
    }
    let items = catalog.build().unwrap().0;
    st.husbandry = HusbandryServer::open(
        &PackPlan { ordered },
        &mut store,
        &items,
        names.names(),
        7,
        0,
    )
    .unwrap();
    assert!(st.husbandry.is_some(), "畜牧没接上");
    for &c in &loaded {
        st.grants.grant(hash_ticket(&TICKET), ME, 1, c).unwrap();
    }
    st
}

/// `spread` 为真铺满整片地，否则挤在 6×6 个区块里。
fn crowd(st: &mut AuthorityState, n: usize, spread: bool) {
    let kinds = actor_specs();
    let half: Coord = if spread { HALF * 16 - 8 } else { 48 };
    let side = (n as f64).sqrt().ceil() as Coord;
    let step = 2 * half * 1000 / side;
    for i in 0..n as Coord {
        let (x, z) = (i % side, i / side);
        let at = [
            x * step - half * 1000 + 500,
            5_000,
            z * step - half * 1000 + 500,
        ];
        let kind = kinds[i as usize % kinds.len()].0;
        st.wildlife.spawn_kind(kind, at).unwrap();
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn sync(st: &mut AuthorityState, client: &mut WildlifeClient, chunks: &[ChunkPos]) -> [f64; 3] {
    let (mut serve, mut apply, mut bytes) = (0., 0., 0.);
    for batch in chunks.chunks(64) {
        let req = client.query(batch).unwrap();
        let raw = crate::sync::part_encode_request(&TICKET, req.have_table, &req.items);
        let t = Instant::now();
        let query = Query {
            ticket: TICKET,
            body: raw[36..].to_vec(),
            scope: None,
        };
        let out = st.dim.wildlife.reply(&st.grants, query).unwrap();
        serve += ms(t);
        bytes += out.len() as f64;
        let t = Instant::now();
        client.apply(&req, &out).unwrap();
        apply += ms(t);
    }
    [serve, apply, bytes]
}

fn case(n: usize, spread: bool, ticks: usize) {
    let mut st = rig();
    let t = Instant::now();
    crowd(&mut st, n, spread);
    let spawn = ms(t);
    // 所有区块都算强制模拟，确认每一只都在动，不被模拟距离挡掉。
    let all: BTreeSet<_> = st.wildlife.loaded().collect();
    st.set_forced_sim_chunks(all.clone());
    let list: Vec<_> = all.into_iter().collect();
    let mut client = WildlifeClient::default();
    let env = Query {
        ticket: TICKET,
        body: Vec::new(),
        scope: None,
    };
    let env = st.dim.wildlife.reply(&st.grants, env).unwrap();
    client.apply_environment(&env).unwrap();
    let first = sync(&mut st, &mut client, &list);
    let before = st.wildlife.active_actors();
    let mut sum = [0.0_f64; 4];
    let mut delta = [0.0_f64; 3];
    for i in 0..=ticks {
        st.step_world().unwrap();
        let t = Instant::now();
        st.step_wildlife().unwrap();
        let a = ms(t);
        let t = Instant::now();
        st.step_falls().unwrap();
        let b = ms(t);
        let t = Instant::now();
        st.step_husbandry().unwrap();
        let c = ms(t);
        let t = Instant::now();
        refresh_publications(&mut st).unwrap();
        let d = ms(t);
        let s = sync(&mut st, &mut client, &list);
        // 第一拍要给每只停掉旧的游走，不算进平均。
        if i > 0 {
            for (to, v) in sum.iter_mut().zip([a, b, c, d]) {
                *to += v;
            }
            for (to, v) in delta.iter_mut().zip(s) {
                *to += v;
            }
        }
    }
    let after = st.wildlife.active_actors();
    let moved = before.iter().zip(&after).filter(|(a, b)| a.2 != b.2);
    let moved = moved.count();
    let t = Instant::now();
    let seen = client.view().unwrap().actors.len();
    let view = ms(t);
    let k = ticks as f64;
    let total: f64 = sum.iter().sum::<f64>() / k;
    println!(
        "n={n} spread={spread} active={} moved={moved} seen={seen} spawn={spawn:.0} | tick={total:.2} env+actors={:.2} walk+fall={:.2} husbandry={:.2} publish={:.2} | sync serve={:.2} apply={:.2} KB={:.0} first(serve={:.1} KB={:.0}) view={view:.2} hash={:x}",
        after.len(),
        sum[0] / k,
        sum[1] / k,
        sum[2] / k,
        sum[3] / k,
        delta[0] / k,
        delta[1] / k,
        delta[2] / k / 1024.,
        first[0],
        first[2] / 1024.,
        {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            after.hash(&mut h);
            h.finish()
        },
    );
    assert_eq!((after.len(), seen), (n, n));
}

#[test]
#[ignore = "基准，要几十秒"]
fn crowd_bench() {
    let pick = std::env::var("CROWD").unwrap_or_else(|_| "64,1000,5000".into());
    for n in pick.split(',').map(|v| v.parse::<usize>().unwrap()) {
        let ticks = if n > 5_000 { 2 } else { 20 };
        case(n, true, ticks);
        case(n, false, ticks);
    }
}
