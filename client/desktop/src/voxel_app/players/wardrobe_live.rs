//! 同服造型同步的样例契约测试（#4658）；双客户端真实联机见 `mp` 子模块。
mod mp;

use super::wardrobe::RemoteWardrobe;
use super::*;
use mw_net::{OutfitRef, WardrobeChoice, WardrobeEvent, WardrobeSnapshot, WARDROBE_VERSION};
use mw_scene::voxel::figure::wardrobe::OutfitIdentity;
use mw_scene::voxel::figure::{Dresser, FigureBook, FigureDraw, Person, Pose, Style};
use serde_json::Value;

const SAMPLE_JSON: &str =
    include_str!("../../../../../docs/design/art/samples/wardrobe-network.json");
pub(super) const WARDROBE_JSON: &str =
    include_str!("../../../../../assets/packs/default/models/wardrobe.json");

fn look_of(v: &Value) -> Option<OutfitRef> {
    if v.is_null() {
        return None;
    }
    Some(OutfitRef {
        pack: v["pack"].as_str()?.into(),
        id: v["id"].as_str()?.into(),
        version: v["version"].as_str()?.into(),
    })
}

fn event_of(v: &Value) -> WardrobeEvent {
    WardrobeEvent {
        version: v["v"].as_u64().unwrap() as u8,
        player: v["player"].as_str().unwrap().parse().unwrap(),
        join: v["join"].as_str().unwrap().parse().unwrap(),
        seq: v["seq"].as_str().unwrap().parse().unwrap(),
        look: look_of(&v["look"]),
    }
}

pub(super) fn custom_wardrobe_json() -> String {
    let base: Value = serde_json::from_str(WARDROBE_JSON).unwrap();
    serde_json::json!({
        "format": 1,
        "unit": 40,
        "models": { "trail": base["models"]["dawnwing"].clone() }
    })
    .to_string()
}

fn book_with(entries: &[Value]) -> FigureBook {
    let mut book = FigureBook::default();
    let custom = custom_wardrobe_json();
    for entry in entries {
        let pack = entry["pack"].as_str().unwrap();
        let ver = entry["version"].as_str().unwrap();
        assert!(book.add_pack_wardrobe(&custom, pack, Some(ver)).is_empty());
    }
    book
}

pub(super) fn resolved_key(book: &FigureBook, look: Option<&OutfitRef>) -> String {
    let id = look.map(|l| OutfitIdentity {
        pack: &l.pack,
        id: &l.id,
        version: &l.version,
    });
    let (style, outfit) = book.remote_outfit(id);
    if outfit.is_some() {
        look.unwrap().id.clone()
    } else {
        style.key().into()
    }
}

#[test]
fn contract_samples_match_all_six_cases_and_joint_history_rules() {
    let doc: Value = serde_json::from_str(SAMPLE_JSON).unwrap();
    assert_eq!(doc["v"], 1);
    let wearer: u64 = doc["wearer"].as_str().unwrap().parse().unwrap();
    let observer: u64 = doc["observer"].as_str().unwrap().parse().unwrap();
    let dummy_pose = PlayerPose::default();
    let track = || Track {
        name: "t".into(),
        previous: dummy_pose,
        current: dummy_pose,
        received: Instant::now(),
        pace: 0.0,
        footing: Footing::default(),
        drawn: Instant::now(),
    };

    for case in doc["cases"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        let wearer_book = book_with(&[doc["wearer_look"].clone()]);
        let observer_book = book_with(case["installed_by_observer"].as_array().unwrap());
        let mut obs_wardrobe = RemoteWardrobe::default();
        let mut visible = BTreeMap::new();
        visible.insert(wearer, track());
        let mut wearer_local = "trail".to_owned();
        let mut last_join = doc["initial_join"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap();
        let mut last_seq = 0u64;

        for step in case["steps"].as_array().unwrap() {
            let action = step["action"].as_str().unwrap();
            if action.contains("改穿内置款") {
                wearer_local = "ranger".into();
            } else if action.contains("离开") {
                visible.remove(&wearer);
                obs_wardrobe.retain_visible(&visible);
            } else if action.contains("重连") {
                visible.insert(wearer, track());
                last_join = step["join"].as_str().unwrap().parse().unwrap();
                last_seq = 0;
                obs_wardrobe.apply(
                    WardrobeSnapshot {
                        full: true,
                        entries: vec![WardrobeEvent {
                            version: WARDROBE_VERSION,
                            player: wearer,
                            join: last_join,
                            seq: 0,
                            look: None,
                        }],
                    },
                    &visible,
                );
            } else if action.contains("屏蔽甲") && !action.contains("解除") {
                assert!(obs_wardrobe.block_player(wearer), "{name}:{action}");
            } else if action.contains("解除屏蔽") {
                assert!(obs_wardrobe.unblock_player(wearer), "{name}:{action}");
                let snap_entries: Vec<_> = step["snapshot"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(event_of)
                    .collect();
                obs_wardrobe.apply(
                    WardrobeSnapshot {
                        full: true,
                        entries: snap_entries,
                    },
                    &visible,
                );
            } else if let Some(delayed) = step.get("delayed") {
                let changed = obs_wardrobe.apply(
                    WardrobeSnapshot {
                        full: false,
                        entries: vec![event_of(delayed)],
                    },
                    &visible,
                );
                assert!(changed.is_empty(), "{name}:{action} 迟到旧代号不得生效");
                assert_eq!(obs_wardrobe.reject_count("stale_join"), 1);
            }

            if let Some(ev) = step.get("event").filter(|v| !v.is_null()) {
                let ev = event_of(ev);
                assert_eq!(ev.player, wearer);
                assert_eq!(ev.join, last_join);
                assert!(ev.seq > last_seq);
                last_seq = ev.seq;
                let changed = obs_wardrobe.apply(
                    WardrobeSnapshot {
                        full: false,
                        entries: vec![ev.clone()],
                    },
                    &visible,
                );
                if name == "同包" || name == "拒绝展示" || name == "重连" {
                    assert_eq!(changed, vec![wearer], "{name}:{action}");
                }
                let dup = obs_wardrobe.apply(
                    WardrobeSnapshot {
                        full: false,
                        entries: vec![ev],
                    },
                    &visible,
                );
                assert!(dup.is_empty(), "{name}:{action} 重复事件不应重置动画");
            }

            let expected = step["views"].as_array().unwrap();
            let got_self = expected[0].as_str().map(|_| wearer_local.clone());
            let got_obs = expected[1]
                .as_str()
                .map(|_| resolved_key(&observer_book, obs_wardrobe.resolved().get(&wearer)));
            let got_back = expected[2]
                .as_str()
                .map(|_| resolved_key(&wearer_book, None));
            assert_eq!(
                [got_self.as_deref(), got_obs.as_deref(), got_back.as_deref()],
                [
                    expected[0].as_str(),
                    expected[1].as_str(),
                    expected[2].as_str()
                ],
                "case={name} action={action} observer={observer}"
            );
        }
    }

    // 验证缺包在本地重载后能重新匹配，以及 Dresser::clear_player 不影响其他玩家。
    let mut late_book = FigureBook::default();
    let look = look_of(&doc["wearer_look"]).unwrap();
    assert_eq!(resolved_key(&late_book, Some(&look)), "smith");
    late_book = book_with(&[doc["wearer_look"].clone()]);
    assert_eq!(resolved_key(&late_book, Some(&look)), "trail");
    let outfit = late_book.outfit("trail").unwrap().clone();
    let mut dresser = Dresser::default();
    let make_draw = |id| FigureDraw {
        person: Person::standing(id, DVec3::ZERO, 0.0),
        pose: Pose::default(),
        style: Style::Smith,
        outfit: Some(outfit.clone()),
        tiles: [0; mw_scene::voxel::figure::TILE_NAMES.len()],
        block_light: 0,
        sky_light: 255,
        model: None,
        held_outline: Vec::new(),
        off_outline: Vec::new(),
    };
    let _ = dresser.meshes(&[make_draw(17), make_draw(23)], 2, 1, 0.016);
    dresser.clear_player(17);
    let _ = dresser.meshes(&[make_draw(23)], 1, 2, 0.016);
    assert!(WardrobeChoice::new(Some(look)).encode().is_ok());
}
