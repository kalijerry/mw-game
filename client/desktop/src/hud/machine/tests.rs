use super::*;
use egui::{Event, Modifiers, PointerButton, RawInput};
use serde_json::json;

fn click(
    pos: Pos2,
    button: PointerButton,
    shift: bool,
    mut draw: impl FnMut(&mut Ui) -> Option<Action>,
) -> Option<Action> {
    let ctx = Context::default();
    let modifiers = Modifiers {
        shift,
        ..Modifiers::default()
    };
    let mut output = None;
    for press in [None, Some(true), Some(false)] {
        let mut events = vec![Event::PointerMoved(pos)];
        if let Some(pressed) = press {
            events.push(Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            });
        }
        let input = RawInput {
            screen_rect: Some(rect(Pos2::ZERO, 960., 600.)),
            events,
            modifiers,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| output = draw(ui));
        });
    }
    output
}

#[test]
fn face_buttons_change_only_the_clicked_side_and_channel() {
    let m = Machine {
        cell: [2, 0, 0],
        block: Block::Assembler,
        items: [Mode::Both; 6],
        power: [Mode::Input; 6],
        neighbors: [None; 6],
    };
    let v = json!({"assembly_auto":true});
    let draw = |ui: &mut Ui| sides::draw(ui, Pos2::ZERO, &v, m, Channel::Item);
    for (p, button, shift, action) in [
        (
            (168., 258.),
            PointerButton::Primary,
            false,
            Action::Face(Face::Front, Change::Next),
        ),
        (
            (53., 345.),
            PointerButton::Secondary,
            false,
            Action::Face(Face::Back, Change::Previous),
        ),
        (
            (283., 258.),
            PointerButton::Primary,
            true,
            Action::Face(Face::Right, Change::Disable),
        ),
        (
            (458., 93.),
            PointerButton::Primary,
            false,
            Action::ToggleOutput,
        ),
        (
            (185., 93.),
            PointerButton::Primary,
            false,
            Action::Open(Panel::Machine(m.cell, Some(Channel::Power))),
        ),
    ] {
        assert_eq!(click(pos2(p.0, p.1), button, shift, draw), Some(action));
    }
    let power = |ui: &mut Ui| sides::draw(ui, Pos2::ZERO, &v, m, Channel::Power);
    assert_eq!(
        click(pos2(458., 93.), PointerButton::Primary, false, power),
        None
    );
}

#[test]
fn manual_eject_requires_a_finished_batch_and_available_destination() {
    for (progress, auto, blocker, expected) in [
        (9999, false, None, None),
        (10000, true, None, None),
        (10000, false, Some("pipe_broken"), None),
        (10000, false, Some("queue_full"), None),
        (10000, false, None, Some(Action::EjectOnce)),
    ] {
        let view = json!({
            "press_duration_ms":10_000,"press_progress_ms":progress,
            "pressing":100,"press_auto":auto,"links":31,
            "press_output_blocker":blocker,
        });
        let state = Status {
            panel: Panel::Machine([-2, 0, 0], None),
            machine: None,
            plan: None,
            view: &view,
            power: true,
            paused: false,
            speed: 5,
            selected: 0,
            flying: false,
            target: Some(Block::Press),
            toast: "",
            locked: false,
        };
        let draw = |ui: &mut Ui| process::draw(ui, Pos2::ZERO, &state, Block::Press);
        assert_eq!(
            click(pos2(456., 194.), PointerButton::Primary, false, draw),
            expected
        );
        assert_eq!(
            click(pos2(104., 194.), PointerButton::Primary, false, draw),
            None
        );
    }
}

#[test]
fn an_assembly_slot_needs_a_full_batch_of_space_and_an_open_connection() {
    use mw_scene::world::{Change, Channel, Face, World};
    let mut line = World::new(true);
    let cell = [1, 0, 0];
    line.command("order", 100).unwrap();
    line.advance(852_000);
    line.toggle_output(cell).unwrap();
    let eject = |world: &World| {
        let view = world.panel_view();
        let state = Status {
            panel: Panel::Machine(cell, None),
            machine: world.machine(cell),
            plan: None,
            view: &view,
            power: true,
            paused: false,
            speed: 5,
            selected: 0,
            flying: false,
            target: Some(Block::Assembler),
            toast: "",
            locked: false,
        };
        click(pos2(456., 194.), PointerButton::Primary, false, |ui| {
            process::draw(ui, Pos2::ZERO, &state, Block::Assembler)
        })
    };
    line.command("collect", 50).unwrap();
    assert_eq!(line.panel_view()["stock"], 9950);
    assert_eq!(eject(&line), None);
    line.command("collect", 50).unwrap();
    assert_eq!(eject(&line), Some(Action::EjectOnce));
    line.change_face(cell, Channel::Item, Face::Right, Change::Disable)
        .unwrap();
    assert_eq!(eject(&line), None);
}

#[test]
fn warehouse_buttons_match_actual_capacity_and_stock() {
    let mut v = json!({"raw":26700,"raw_capacity":30000,"stock":100,"capacity":10000,"links":31});
    for (supply, collect) in [
        (
            Some(Action::Command("supply", 3300)),
            Some(Action::Command("collect", 0)),
        ),
        (None, None),
    ] {
        let draw = |ui: &mut Ui| warehouse(ui, Pos2::ZERO, &v);
        assert_eq!(
            click(pos2(137., 385.), PointerButton::Primary, false, draw),
            supply
        );
        assert_eq!(
            click(pos2(423., 385.), PointerButton::Primary, false, draw),
            collect
        );
        v["raw"] = json!(30000);
        v["stock"] = json!(0);
    }
}
