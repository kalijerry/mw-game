use mw_packs::quests::{default_layers, Book, Command, Progress, QuestState};

#[test]
fn trials_require_the_chart_and_previous_hall() {
    let plain = default_layers(|_| false).unwrap();
    assert!(Book::build(&plain).0.quest("machine:realm_map").is_none());
    let layers = default_layers(|_| true).unwrap();
    let (book, errors) = Book::build(&layers);
    assert!(errors.is_empty(), "{errors:?}");
    let mut p = Progress::default();
    for key in [
        "mat_gate_lattice",
        "gate_address_book",
        "gate_core_crystal",
        "gate_dial_crystal",
        "realm_map",
    ] {
        p.observe_held(&book, |item| u32::from(item == key), 0);
    }
    for (i, (key, count)) in [
        ("plate_steel", 60),
        ("gear_steel", 40),
        ("control_board_t1", 30),
        ("drive_t2", 20),
        ("cable_t2", 12),
        ("control_board_t3", 8),
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("machine:realm_trial_{}", i + 1);
        let q = book.quest(&id).unwrap();
        assert_eq!(p.state(q), QuestState::Open);
        if i < 5 {
            let following = book
                .quest(&format!("machine:realm_trial_{}", i + 2))
                .unwrap();
            assert_eq!(p.state(following), QuestState::Locked);
        }
        let result = p
            .execute(&book, 1, &Command::Submit { quest: id }, |_| 64, 1)
            .unwrap();
        assert!(result.take.contains(&(key.to_string(), count)));
        assert!(!result.take.iter().any(|(item, _)| item == "realm_map"));
        assert_eq!(p.state(q), QuestState::Done);
    }
}
