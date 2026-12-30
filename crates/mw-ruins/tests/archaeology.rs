use std::collections::BTreeSet;

use mw_ruins::{
    roll_excavation_drop, ArchaeologySiteState, BreakCause, BrushOutcome, SiteStatus,
    SuspiciousMaterial,
};
use mw_world::{BlockPos, Coord};

#[test]
fn brushing_progresses_decays_on_release_and_unearthes_deterministically() {
    let pos = BlockPos::new(Coord::from(12_000_000_000_i64), 60, -45);
    let mut site = ArchaeologySiteState::new(pos, SuspiciousMaterial::SuspiciousSand, 777);
    assert!(site.material.is_fragile());

    assert_eq!(
        site.brush_tick(24),
        BrushOutcome::InProgress {
            progress_ticks: 24,
            required_ticks: 96,
            stage: 1,
        }
    );
    // Releasing the brush regresses progress (2 ticks per idle tick).
    assert_eq!(
        site.release_tick(5),
        BrushOutcome::InProgress {
            progress_ticks: 14,
            required_ticks: 96,
            stage: 0,
        }
    );
    site.reset_progress();
    assert_eq!(site.progress_ticks, 0);

    let out = site.brush_tick(96);
    let expected = roll_excavation_drop(777, pos, SuspiciousMaterial::SuspiciousSand);
    assert_eq!(out, BrushOutcome::Unearthed(expected));
    assert_eq!(site.status, SiteStatus::Unearthed);
    assert_eq!(site.brush_tick(10), BrushOutcome::AlreadyEmpty);
    assert_eq!(
        site.break_or_drop(BreakCause::WrongTool),
        BrushOutcome::AlreadyEmpty
    );
}

#[test]
fn fragile_archaeology_blocks_shatter_on_wrong_tool_or_fall() {
    let pos = BlockPos::new(10, 62, 20);
    for cause in [
        BreakCause::WrongTool,
        BreakCause::FallImpact,
        BreakCause::FluidWash,
    ] {
        let mut site = ArchaeologySiteState::new(pos, SuspiciousMaterial::SuspiciousGravel, 99);
        assert_eq!(
            site.brush_tick(30),
            BrushOutcome::InProgress {
                progress_ticks: 30,
                required_ticks: 96,
                stage: 1,
            }
        );
        assert_eq!(site.break_or_drop(cause), BrushOutcome::Shattered);
        assert_eq!(site.status, SiteStatus::Shattered);
        assert_eq!(site.progress_ticks, 0);
        assert_eq!(site.brush_tick(96), BrushOutcome::Shattered);
    }
}

#[test]
fn excavation_drop_table_is_deterministic_and_covers_all_categories() {
    let mut categories = BTreeSet::new();
    for i in 0..400_i64 {
        let pos = BlockPos::new(i * 3, 55, -i * 7);
        let a = roll_excavation_drop(12345, pos, SuspiciousMaterial::SuspiciousSand);
        let b = roll_excavation_drop(12345, pos, SuspiciousMaterial::SuspiciousSand);
        assert_eq!(a, b);
        categories.insert(a.category_slug());
    }
    assert!(categories.contains("pottery_sherd"));
    assert!(categories.contains("armor_trim_template"));
    assert!(categories.contains("ancient_egg"));
    assert!(categories.contains("music_disc"));
    assert!(categories.contains("gem"));
}
