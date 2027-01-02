//! Integration tests for `mw-pack-view` default-feature public API.

use mw_items::{Catalog, DataError, ItemRegistry};
use mw_pack_view::packs::append_builtin_packs;
use mw_pack_view::{
    ActorTypeReg, CombatVictorySummary, EliteTargetView, GameplayPack, LookLine, TrialHudPhase,
};
use mw_packs::PackPhysics;
use mw_runtime::{ActorSpec, PackManifest, Residency, SemVer};
use mw_world::{BlockPos, Registry, World};

struct MinimalPack(&'static str);

impl GameplayPack for MinimalPack {
    fn id(&self) -> &'static str {
        self.0
    }
}

const FULL_MANIFEST: PackManifest = PackManifest {
    id: "custom_view_pack",
    version: SemVer::new(1, 2, 3),
    engine_min: SemVer::new(0, 1, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["custom_view"],
    domains: &["custom_view_state"],
};

struct FullHookPack;

impl GameplayPack for FullHookPack {
    fn id(&self) -> &'static str {
        "custom_view_pack"
    }
    fn manifest(&self) -> Option<PackManifest> {
        Some(FULL_MANIFEST)
    }
    fn register_actors(&self) -> Vec<ActorTypeReg> {
        let spec = ActorSpec {
            half_width_mm: 350,
            height_mm: 1_200,
            speed_mm_s: 2_400,
            residency: Residency::Persistent,
        };
        vec![ActorTypeReg {
            kind: "custom_view:scout",
            spec,
            tile_block: "base:stone",
        }]
    }
    fn look_block(
        &self,
        pos: BlockPos,
        block_id: &str,
        _w: &World,
        _r: &Registry,
        _i: &ItemRegistry,
    ) -> Vec<LookLine> {
        let coords = format!("pos:{},{},{}", pos.x, pos.y, pos.z);
        vec![LookLine::brief(block_id), LookLine::detail(coords)]
    }
    fn actor_down(&self, id: u64, now_ms: u64) -> bool {
        id == 7 && now_ms >= 5_000
    }
    fn look_actor(&self, id: u64, kind: &str, _w: &World, _i: &ItemRegistry) -> Vec<LookLine> {
        vec![LookLine::brief(format!("{kind}#{id}"))]
    }
    fn combat_elite_target(&self, id: u64, kind: &str) -> Option<EliteTargetView> {
        (id == 42).then(|| EliteTargetView {
            name: kind.into(),
            affixes: vec!["base:affix_sturdy".into()],
            hp: 180,
            max_hp: 250,
        })
    }
    fn combat_shield_status(&self, player: u64, now_ms: u64) -> Option<(u32, u32, bool, bool)> {
        (player == 1).then_some((80, 100, now_ms % 2 == 0, false))
    }
    fn combat_trial_hud(&self, now_ms: u64) -> Option<TrialHudPhase> {
        match now_ms {
            0..=999 => Some(TrialHudPhase::Prep {
                remaining_ms: 1_000 - now_ms,
            }),
            1_000..=4_999 => Some(TrialHudPhase::Wave {
                index: 1,
                total: 3,
                remaining_ms: 5_000 - now_ms,
            }),
            _ => Some(TrialHudPhase::Boss {
                phase: 2,
                hp: 400,
                max_hp: 1_000,
                affixes: vec!["base:affix_swift".into()],
                enrage_remaining_ms: 30_000,
            }),
        }
    }
    fn combat_victory_summary(&self) -> Option<CombatVictorySummary> {
        Some(CombatVictorySummary {
            run_id: 9,
            first_clear: true,
            cleared_at_ms: 12_345,
            kills: 18,
            reward_items: 4,
        })
    }
}

struct FailingRegPack;

impl GameplayPack for FailingRegPack {
    fn id(&self) -> &'static str {
        "failing_reg_pack"
    }
    fn register_blocks(&self, _r: &mut Registry) -> Result<(), String> {
        Err("block registration failed".into())
    }
    fn register_items(&self, _c: &mut Catalog) -> Result<(), DataError> {
        Err(DataError("item registration failed".into()))
    }
}

#[test]
fn look_line_brief_and_detail_preserve_text_and_flag() {
    let brief = LookLine::brief("summary");
    let detail = LookLine::detail(String::from("expanded info"));
    let empty = LookLine::brief("");
    assert_eq!((brief.text.as_str(), brief.detail), ("summary", false));
    assert_eq!(
        (detail.text.as_str(), detail.detail),
        ("expanded info", true)
    );
    assert_eq!((empty.text.as_str(), empty.detail), ("", false));
    assert_eq!(brief.clone(), brief);
    assert_ne!(brief, detail);
}

#[test]
fn combat_hud_and_actor_snapshots_default_and_round_trip() {
    let elite = EliteTargetView::default();
    assert_eq!((elite.name.as_str(), elite.hp, elite.max_hp), ("", 0, 0));
    assert!(elite.affixes.is_empty());

    let prep = TrialHudPhase::Prep { remaining_ms: 0 };
    let wave = TrialHudPhase::Wave {
        index: 2,
        total: 4,
        remaining_ms: 15_000,
    };
    let boss = TrialHudPhase::Boss {
        phase: 1,
        hp: 900,
        max_hp: 1_000,
        affixes: vec!["base:affix_sturdy".into()],
        enrage_remaining_ms: 60_000,
    };
    assert_eq!(prep.clone(), prep);
    assert_ne!(prep, wave);
    assert_ne!(wave, boss);
    let summary = CombatVictorySummary {
        run_id: 101,
        first_clear: false,
        cleared_at_ms: 99_000,
        kills: 0,
        reward_items: 0,
    };
    assert_eq!(summary.clone(), summary);

    let spec = |residency, speed_mm_s| ActorSpec {
        half_width_mm: 300,
        height_mm: 1_000,
        speed_mm_s,
        residency,
    };
    let p = ActorTypeReg {
        kind: "base:sample_persistent",
        spec: spec(Residency::Persistent, 1_500),
        tile_block: "base:stone",
    };
    let e = ActorTypeReg {
        kind: "base:sample_ephemeral",
        spec: spec(Residency::Ephemeral, 3_000),
        tile_block: "base:stone",
    };
    assert_eq!(p.clone(), p);
    assert_ne!(p, e);
}

#[test]
fn gameplay_pack_default_hooks_are_noop_and_side_effect_free() {
    let pack: Box<dyn GameplayPack> = Box::new(MinimalPack("minimal"));
    let (mut reg, mut cat) = (Registry::new(), Catalog::default());
    let (world, items) = (World::new(), ItemRegistry::default());
    let far = BlockPos::new(5_000_000_000, -128, -5_000_000_000);
    assert_eq!((pack.id(), pack.manifest()), ("minimal", None));
    assert_eq!(pack.register_blocks(&mut reg), Ok(()));
    assert!(pack.register_items(&mut cat).is_ok());
    assert!(pack.register_actors().is_empty());
    let _phys: PackPhysics = pack.physics();
    assert!(pack
        .look_block(far, "base:air", &world, &reg, &items)
        .is_empty());
    assert!(!pack.actor_down(1, 0));
    assert!(pack.look_actor(1, "base:none", &world, &items).is_empty());
    assert_eq!(pack.combat_elite_target(1, "base:none"), None);
    assert_eq!(pack.combat_shield_status(1, 0), None);
    assert_eq!(pack.combat_trial_hud(0), None);
    assert_eq!(pack.combat_victory_summary(), None);
}

#[test]
fn gameplay_pack_custom_hooks_wire_manifest_and_snapshots() {
    let pack: Box<dyn GameplayPack> = Box::new(FullHookPack);
    let (reg, world, items) = (Registry::new(), World::new(), ItemRegistry::default());
    let far = BlockPos::new(3_000_000_000, 64, -3_000_000_000);
    assert_eq!(pack.manifest(), Some(FULL_MANIFEST));
    assert_eq!(pack.register_actors()[0].kind, "custom_view:scout");
    let block_lines = pack.look_block(far, "base:stone", &world, &reg, &items);
    let want = vec![
        LookLine::brief("base:stone"),
        LookLine::detail("pos:3000000000,64,-3000000000"),
    ];
    assert_eq!(block_lines, want);
    assert!(!pack.actor_down(7, 4_999) && pack.actor_down(7, 5_000) && !pack.actor_down(8, 10_000));
    assert_eq!(
        pack.look_actor(7, "custom_view:scout", &world, &items),
        vec![LookLine::brief("custom_view:scout#7")]
    );
    assert_eq!(pack.combat_elite_target(42, "e").map(|e| e.hp), Some(180));
    assert_eq!(pack.combat_elite_target(99, "e"), None);
    assert_eq!(
        pack.combat_shield_status(1, 2),
        Some((80, 100, true, false))
    );
    assert_eq!(
        pack.combat_shield_status(1, 3),
        Some((80, 100, false, false))
    );
    assert_eq!(pack.combat_shield_status(2, 2), None);
    let prep = TrialHudPhase::Prep { remaining_ms: 750 };
    assert_eq!(pack.combat_trial_hud(250), Some(prep));
    assert!(matches!(
        pack.combat_trial_hud(2_000),
        Some(TrialHudPhase::Wave { index: 1, .. })
    ));
    assert!(matches!(
        pack.combat_trial_hud(6_000),
        Some(TrialHudPhase::Boss { phase: 2, .. })
    ));
    assert_eq!(
        pack.combat_victory_summary().map(|v| (v.run_id, v.kills)),
        Some((9, 18))
    );
}

#[test]
fn gameplay_pack_error_propagation_and_builtin_append_determinism() {
    let failing: Box<dyn GameplayPack> = Box::new(FailingRegPack);
    let (mut reg, mut cat) = (Registry::new(), Catalog::default());
    assert!(failing.register_blocks(&mut reg).is_err());
    assert!(failing.register_items(&mut cat).is_err());

    let mut empty: Vec<Box<dyn GameplayPack>> = Vec::new();
    append_builtin_packs(&mut empty, &[]);
    append_builtin_packs(&mut empty, &["unknown"]);
    assert!(empty.is_empty());

    let mut mixed: Vec<Box<dyn GameplayPack>> = Vec::new();
    append_builtin_packs(&mut mixed, &["farm", "husbandry", "combat", "unknown"]);
    let expected = usize::from(cfg!(feature = "farm"))
        + usize::from(cfg!(feature = "husbandry"))
        + usize::from(cfg!(feature = "combat"));
    assert_eq!(mixed.len(), expected);

    let seed = || -> Vec<Box<dyn GameplayPack>> {
        vec![
            Box::new(MinimalPack("alpha")),
            Box::new(MinimalPack("beta")),
        ]
    };
    let (mut a, mut b) = (seed(), seed());
    append_builtin_packs(&mut a, &["combat", "husbandry", "farm", "farm"]);
    append_builtin_packs(&mut b, &["farm", "combat", "husbandry"]);
    let ids = |v: &[Box<dyn GameplayPack>]| v.iter().map(|p| p.id()).collect::<Vec<_>>();
    assert_eq!(ids(&a), ids(&b));
    assert_eq!(ids(&a).len(), 2 + expected);
    assert!(ids(&a).starts_with(&["alpha", "beta"]));
}
