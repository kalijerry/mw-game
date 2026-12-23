//! 工作犬点击交互：自然刷出的工作犬喂错重置、连喂三次油脂驯服、生存模式挨打不死且倒下期间不跟随。
//! `/summon` 未登记与打工作犬缺倒下提示/客户端姿态同步的缺陷另建子单跟进。
use super::motion::catch_up;
use crate::{view, world};
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_world::Coord;

const HOUND: &str = "base:fauna_work_hound";

/// 复刻 `mw_combat::judge` 选择刷出工作犬的骰位序号，仅用于布置测试场景。
fn judge(seed: u64, keys: &[u64]) -> u32 {
    const STEP: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut h = seed;
    for &key in keys {
        let mut z = (h ^ key.wrapping_mul(STEP)).wrapping_add(STEP);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        h = z ^ (z >> 31);
    }
    (h % 10_000) as u32
}

/// 找一个按安稳期概率刷出工作犬的刷怪序号。
fn hound_counter(seed: u64) -> u64 {
    (0..10_000u64)
        .find(|&idx| {
            judge(seed, &[idx, 20]) % 100 >= 5
                && judge(seed, &[idx, 21]) % 100 >= 12
                && judge(seed, &[idx, 22]) % 100 >= 8
                && judge(seed, &[idx, 23]) % 100 < 3
        })
        .expect("骰序里应有工作犬")
}

/// 准星对着编号为 `id` 的工作犬身体中部。
fn aim_actor(b: &mut Stepper, id: u64) {
    catch_up(b);
    let pos = b.game.actor_record(id).expect("工作犬还在").pose.pos_mm;
    let origin = b.at(0, 0, 0);
    let rel = |mm: Coord, from: Coord| ((mm - from * 1_000) as f64 / 1_000.0) as f32;
    b.aim([
        rel(pos[0], origin.x),
        rel(pos[1], origin.y) + 0.4,
        rel(pos[2], origin.z),
    ]);
}

/// 切到快捷栏里拿着 `key` 的那格。
fn select(b: &mut Stepper, key: &str) {
    let item = b.items.id(key).expect(key);
    let slot = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .expect("在快捷栏里");
    b.frame(FrameInput {
        slot_key: Some(slot),
        ..Default::default()
    });
    b.settle().unwrap();
}

/// 写一份 `combat_state`（版本 1，指定刷怪序号，零敌怪）。
fn encode_combat_state(counter: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(24);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&counter.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

/// 在夜间世界里通过自然刷怪得到一只工作犬并传送到它旁边。
fn spawn_natural_hound(b: Stepper, dir: &std::path::Path, seed: u64) -> (Stepper, u64) {
    let reg = b.game.registry_arc();
    b.close(dir).unwrap();
    {
        let mut store = DirStore::open(dir, reg.as_ref()).unwrap();
        store
            .write_state("combat_state", &encode_combat_state(hound_counter(seed)))
            .unwrap();
        store.flush().unwrap();
    }
    let mut b = Stepper::open(dir, view()).unwrap();
    b.command("/time set night".into(), |_| true).unwrap();
    let mut hound_id = None;
    b.beats_until("自然刷出工作犬", 200, |b| {
        hound_id = b
            .game
            .actor_instances(1.0)
            .into_iter()
            .find(|a| a.kind_name == HOUND)
            .map(|a| a.id);
        hound_id.is_some()
    })
    .unwrap();
    let id = hound_id.unwrap();
    let pos = b.game.actor_record(id).unwrap().pose.pos_mm;
    let [x, y, z] = [
        pos[0] as f64 / 1_000.0 - 2.0,
        pos[1] as f64 / 1_000.0,
        pos[2] as f64 / 1_000.0,
    ];
    b.command(format!("/tp {x} {y} {z}"), |_| true).unwrap();
    b.beats(2).unwrap();
    catch_up(&mut b);
    (b, id)
}

#[test]
fn natural_hound_tames_on_three_fat_and_survives_downed_on_hit() {
    let w = world(2026);
    let dir = w.dir.clone();
    let (mut b, id) = spawn_natural_hound(w.bench, &dir, 2026);
    let b = &mut b;

    b.hold("fat", 4).unwrap();
    b.hold("bone", 1).unwrap();
    catch_up(b);
    let hp = b.game.actor_record(id).expect("工作犬还在").pose.pos_mm;
    let [hx, hy, hz] = [
        hp[0] as f64 / 1_000.0 - 1.8,
        hp[1] as f64 / 1_000.0,
        hp[2] as f64 / 1_000.0,
    ];
    b.command(format!("/tp {hx} {hy} {hz}"), |_| true).unwrap();
    let p_cell = b.game.player().body.pos.floor();
    for dy in 0..=2 {
        for dx in 0..=2 {
            let line = format!(
                "/setblock {} {} {} base:air",
                p_cell.x as Coord + dx,
                p_cell.y as Coord + dy,
                p_cell.z as Coord
            );
            b.net.server_command(line);
        }
    }
    b.beats(2).unwrap();
    catch_up(b);

    // 喂错物品：不扣，重置进度。
    select(b, "bone");
    aim_actor(b, id);
    b.net.told.clear();
    b.net.outcomes.clear();
    b.click().unwrap();
    assert!(matches!(b.net.outcomes.values().next(), Some(Ok(()))));
    assert_eq!(b.count("bone"), 1, "喂错物品不扣");
    assert_eq!(b.count("fat"), 4);
    b.until("拒食提示", |b| {
        b.net.told.iter().any(|t| t.contains("不肯吃"))
    })
    .unwrap();

    // 连喂三次油脂：驯服，扣三份；第四次被拒绝。
    select(b, "fat");
    for i in 1..=3 {
        aim_actor(b, id);
        b.net.told.clear();
        b.net.outcomes.clear();
        b.click().unwrap();
        let res = b.net.outcomes.values().next().cloned();
        assert!(matches!(res, Some(Ok(()))), "第 {i} 次喂油脂：{res:?}");
        b.until("扣油脂", |b| b.count("fat") == 4 - i).unwrap();
        let want = if i < 3 {
            format!("（{i}/3）")
        } else {
            "认你做主人了".to_owned()
        };
        b.until("喂食提示", |b| {
            b.net.told.iter().any(|t| t.contains(&want))
        })
        .unwrap();
    }
    aim_actor(b, id);
    b.net.outcomes.clear();
    b.click().unwrap();
    let extra = b.net.outcomes.values().next().cloned();
    assert!(matches!(extra, Some(Err(_))), "已驯服应拒绝再喂：{extra:?}");
    assert_eq!(b.count("fat"), 1);

    // 生存模式左键打工作犬：不会死，且倒下期间不会跟随主人。
    let before = b.game.actor_record(id).expect("工作犬还在").pose.pos_mm;
    aim_actor(b, id);
    b.net.outcomes.clear();
    b.frame(FrameInput {
        attack_held: true,
        ..Default::default()
    });
    b.settle().unwrap();
    let hit = b.net.outcomes.values().next().cloned();
    assert!(matches!(hit, Some(Ok(()))), "左键打工作犬：{hit:?}");
    b.beats(5).unwrap();
    catch_up(b);
    assert!(b.game.actor_record(id).is_some(), "工作犬不会死");

    let [tx, ty, tz] = [
        before[0] as f64 / 1_000.0 - 12.0,
        before[1] as f64 / 1_000.0,
        before[2] as f64 / 1_000.0,
    ];
    b.command(format!("/tp {tx} {ty} {tz}"), |_| true).unwrap();
    b.beats(240).unwrap();
    catch_up(b);
    let after = b.game.actor_record(id).expect("工作犬仍在").pose.pos_mm;
    assert_eq!(after, before, "倒下期间不会跟随主人");
}
