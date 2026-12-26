//! 用一箱实物反复改装，发射仍走训练局的确认与记账。

use mw_weapon_training::assembly::{AssemblyError, Fault, Kit, Layout, Trigger};
use mw_weapon_training::{Aim, Device, Gate, Outcome, Policy, Reject, Role, Select, Side};

#[test]
fn one_box_rebuilds_without_extra_refunds() {
    let mut kit = Kit::new();
    assert_eq!(kit.remaining().counts(), [2, 2, 4, 2, 2]);
    assert_eq!(kit.ready(), [false, false]);
    kit.build(Layout::Long).unwrap();
    assert_eq!(kit.build(Layout::Twin), Err(AssemblyError::Occupied));
    assert_eq!(kit.remaining().counts(), [1, 1, 0, 1, 0]);
    assert_eq!(kit.ready(), [true, false]);
    kit.set_reversed(Side::Left, 4, true).unwrap();
    for _ in 0..2 {
        kit.set_installed(Side::Left, 2, false).unwrap();
    }
    assert_eq!(kit.fault(Side::Left), Some(Fault::Missing(2)));
    assert_eq!(kit.remaining().counts(), [1, 1, 1, 1, 0]);
    assert_eq!(
        kit.set_reversed(Side::Left, 2, true),
        Err(AssemblyError::Shortage)
    );
    kit.set_installed(Side::Left, 2, true).unwrap();
    assert_eq!(kit.fault(Side::Left), Some(Fault::Reversed(4)));
    assert_eq!(kit.remaining().counts(), [1, 1, 0, 1, 0]);
    kit.set_installed(Side::Left, 3, false).unwrap();
    assert!(kit.dismantle());
    assert!(!kit.dismantle());
    assert_eq!(kit.remaining().counts(), [2, 2, 4, 2, 2]);

    kit.build(Layout::Twin).unwrap();
    assert_eq!(kit.remaining().counts(), [0; 5]);
    for n in [0, 3] {
        assert_eq!(
            kit.set_installed(Side::Right, n, false),
            Err(AssemblyError::NoSlot)
        );
    }
    assert_eq!(kit.ready(), [true, true]);
    assert!(kit.dismantle());
    assert_eq!(kit.remaining().counts(), [2, 2, 4, 2, 2]);
}

#[test]
fn reversed_rail_blocks_only_its_side_and_repair_requires_new_confirmation() {
    let mut kit = Kit::new();
    kit.build(Layout::Twin).unwrap();
    kit.set_reversed(Side::Left, 2, true).unwrap();
    assert_eq!(kit.ready(), [false, true]);
    let mut training = kit.eight_rounds().unwrap();
    let gunner = training.take_seat(Role::Gunner);
    training.aim_at(Some([1, 2, 3]));
    assert_eq!(
        training.fire(gunner, 1, Aim::Direct, Select::Both, Policy::Ready),
        Ok([Outcome::Forbidden, Outcome::Fired])
    );
    let before = training.ledger();
    assert_eq!(
        (before.left, before.right, before.chest, before.fired),
        (3, 2, 2, 1)
    );

    kit.set_reversed(Side::Left, 2, false).unwrap();
    let wall = [0, 1, 0];
    kit.apply_gates(&mut training, [Gate::Blocked(wall), Gate::Open])
        .unwrap();
    assert_eq!(
        training.fire(gunner, 2, Aim::Direct, Select::Left, Policy::Ready),
        Ok([Outcome::Blocked(wall), Outcome::Skipped])
    );
    kit.apply_gates(&mut training, [Gate::Open; 2]).unwrap();
    for old in [1, 2] {
        assert_eq!(
            training.fire(gunner, old, Aim::Direct, Select::Left, Policy::Ready),
            Err(Reject::StaleRequest)
        );
    }
    assert_eq!(training.ledger(), before);
    assert_eq!(
        training.fire(gunner, 3, Aim::Direct, Select::Left, Policy::Ready),
        Ok([Outcome::Fired, Outcome::Skipped])
    );
    assert_eq!(training.ledger().left, 2);
}

#[test]
fn eight_rounds_are_shared_across_actual_outlets_and_box() {
    for (layout, device, right, chest) in [
        (Layout::Handheld, Device::Handheld, 0, 5),
        (Layout::Wall, Device::Wall, 0, 5),
        (Layout::Long, Device::Wall, 0, 5),
        (Layout::Twin, Device::Twin, 3, 2),
    ] {
        let mut kit = Kit::new();
        kit.build(layout).unwrap();
        let training = kit.eight_rounds().unwrap();
        assert_eq!(training.device(), device);
        let ledger = training.ledger();
        assert_eq!(
            (ledger.left, ledger.right, ledger.chest, ledger.fired),
            (3, right, chest, 0)
        );
    }
}

#[test]
fn held_wall_button_never_retries_after_obstruction_clears() {
    let mut kit = Kit::new();
    kit.build(Layout::Wall).unwrap();
    let mut training = kit.eight_rounds().unwrap();
    let gunner = training.take_seat(Role::Gunner);
    training.aim_at(Some([2, 0, 0]));
    let mut button = Trigger::default();
    kit.apply_gates(&mut training, [Gate::Blocked([1, 0, 0]), Gate::Open])
        .unwrap();
    assert!(button.press(true));
    assert_eq!(
        training.fire(gunner, 1, Aim::Direct, Select::Left, Policy::Ready),
        Ok([Outcome::Blocked([1, 0, 0]), Outcome::Skipped])
    );
    kit.apply_gates(&mut training, [Gate::Open; 2]).unwrap();
    assert!(!button.press(true));
    assert!(!button.press(true));
    assert_eq!(training.ledger().left, 3);
    assert!(!button.press(false));
    assert!(button.press(true));
    training
        .fire(gunner, 2, Aim::Direct, Select::Left, Policy::Ready)
        .unwrap();
    assert_eq!(training.ledger().left, 2);
}
