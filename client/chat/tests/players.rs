use mw_chat::complete::{hints, Names};
use mw_chat::{parse, Command, GameMode, TpOther};

fn cmd(line: &str) -> Command {
    parse(line).unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn on(who: &str, cmd: Command) -> Command {
    Command::For {
        who: who.into(),
        cmd: Box::new(cmd),
    }
}

#[test]
fn commands_can_name_a_player() {
    let creative = Command::Gamemode(GameMode::Creative);
    assert_eq!(cmd("/gamemode creative Bob"), on("Bob", creative.clone()));
    assert_eq!(cmd("/gamemode creative @s"), creative);
    let stone = |count| Command::Give {
        item: "stone".into(),
        count,
        tags: Vec::new(),
    };
    assert_eq!(cmd("/give Bob stone"), on("Bob", stone(1)));
    assert_eq!(cmd("/give @a stone 8"), on("@a", stone(8)));
    assert_eq!(cmd("/give stone 8"), stone(8));
    assert_eq!(
        cmd("/give Bob iron_pickaxe 1 can_destroy=stone,iron_ore can_place_on=dirt"),
        on(
            "Bob",
            Command::Give {
                item: "iron_pickaxe".into(),
                count: 1,
                tags: vec![
                    "can_destroy=stone,iron_ore".into(),
                    "can_place_on=dirt".into()
                ],
            }
        )
    );
    assert_eq!(cmd("/clear Bob"), on("Bob", Command::Clear));
    assert_eq!(cmd("/kill @a"), on("@a", Command::Kill));
    assert_eq!(cmd("/heal Bob 5"), on("Bob", Command::Heal(Some(5))));
    assert_eq!(cmd("/heal 5"), Command::Heal(Some(5)));
    assert_eq!(
        cmd("/tp Alice Bob"),
        Command::TpOther {
            who: "Alice".into(),
            to: TpOther::Named("Bob".into())
        }
    );
    assert!(matches!(cmd("/tp Bob ~ ~1 ~"), Command::TpOther { .. }));
    assert!(matches!(cmd("/tp @s 1 2 3"), Command::Tp(_)));
}

#[test]
fn online_players_are_completed_where_a_player_fits() {
    let names = Names {
        players: vec!["Alice".into(), "Bob".into()],
        ..Names::default()
    };
    let lines = |line: &str| -> Vec<String> {
        let found = hints(line, true, &names);
        found.into_iter().map(|h| h.line).collect()
    };
    assert_eq!(lines("/tp b"), ["/tp Bob"]);
    assert_eq!(lines("/gamemode creative Al"), ["/gamemode creative Alice"]);
    assert!(lines("/give ").contains(&"/give Alice".to_owned()));
    assert!(lines("/tp Alice ").contains(&"/tp Alice Bob".to_owned()));
}
