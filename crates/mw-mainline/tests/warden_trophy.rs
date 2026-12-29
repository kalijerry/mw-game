//! 守卫首杀非玩家击杀（如发射器箭矢）不消耗一次性奖杯资格的回归测试。

use mw_mainline::{MainlineLedger, WardenState, MS_TROPHY_GRANTED};

#[test]
fn non_player_warden_defeat_does_not_consume_trophy_grant() {
    let mut ledger = MainlineLedger::new();
    ledger.warden = Some(WardenState::spawn(50_000));
    let emitter_kill = ledger.record_warden_defeat_for(false);
    assert!(emitter_kill.newly_defeated);
    assert!(emitter_kill.open_return_portal);
    assert!(!emitter_kill.grant_trophy);
    assert!(!ledger.trophy_granted);
    assert!(!ledger.has_milestone(MS_TROPHY_GRANTED));

    let player_kill = ledger.record_warden_defeat_for(true);
    assert!(!player_kill.newly_defeated);
    assert!(!player_kill.open_return_portal);
    assert!(player_kill.grant_trophy);
    assert!(ledger.trophy_granted);
    assert!(ledger.has_milestone(MS_TROPHY_GRANTED));

    let repeat_kill = ledger.record_warden_defeat_for(true);
    assert!(!repeat_kill.grant_trophy);
}
