//! 按第一版布局独立拼出旧档，避免让当前写入器替读取器提供预期。
use mw_controller::Controller;
use mw_program::{from_luau, to_luau};
use mw_world::BlockPos;

fn texts() -> (String, String) {
    let a = format!("{}铜", "a".repeat(23));
    let b = "b".repeat(24);
    let compact = format!("move(\"{a}\",\"{b}\")").repeat(64);
    let saved = format!("  move(\"{a}\", \"{b}\")\n").repeat(64);
    (
        format!("every(1,function(){compact}end)"),
        format!("every(1, function()\n{saved}end)\n"),
    )
}

fn old_save(source: &str) -> Vec<u8> {
    let mut bytes = vec![1];
    bytes.extend(u16::try_from(source.len()).unwrap().to_le_bytes());
    bytes.extend(source.as_bytes());
    bytes.extend(750_u64.to_le_bytes());
    bytes.extend(1000_u64.to_le_bytes());
    bytes.extend(1_u32.to_le_bytes());
    mw_coord::put3(&mut bytes, [1 << 35, 2, -3]);
    bytes.extend(3_u16.to_le_bytes());
    bytes.extend("铜".as_bytes());
    bytes.extend(1_u32.to_le_bytes());
    bytes.extend(7_u32.to_le_bytes());
    bytes.extend(2_u32.to_le_bytes());
    bytes
}

#[test]
fn compact_input_round_trips_through_version_one() {
    let (compact, saved) = texts();
    // 两个名字共 26 + 24 字节。每条增加缩进、逗号后空格、换行。
    assert_eq!(compact.len(), 22 + 64 * 61);
    assert_eq!(saved.len(), 25 + 64 * 65);
    let program = from_luau(&compact).unwrap().program;
    assert_eq!(to_luau(&program), saved);
    assert!(from_luau(&saved).is_err());
    let bytes = old_save(&saved);
    let back = Controller::load(&bytes, |_| vec![]).unwrap();
    assert_eq!(back.program(), &program);
    assert_eq!(back.held()[0].count, 2);
    assert_eq!(
        back.labels().next(),
        Some((BlockPos::new(1 << 35, 2, -3), "铜"))
    );
    assert_eq!(back.save(), bytes);

    let mut fresh = Controller::default();
    fresh.set_program(program, |_| vec![]).unwrap();
    let written = fresh.save();
    assert_eq!(
        Controller::load(&written, |_| vec![]).unwrap().save(),
        written
    );
}

#[test]
fn only_canonical_saves_get_the_extra_space() {
    let (compact, saved) = texts();
    let padded = compact.clone() + &" ".repeat(mw_program::MAX_TEXT - compact.len());
    assert!(from_luau(&padded).is_ok());
    assert!(from_luau(&format!("{padded} ")).is_err());
    assert!(Controller::load(&old_save(&compact), |_| vec![]).is_ok());

    for bad in [
        format!("{saved} "),
        format!("--\n{saved}"),
        saved.replacen("function()", "function(", 1),
        saved.replacen("end)", "  move(\"a\", \"b\")\nend)", 1),
        saved.replace("every(1,", "every(0,"),
    ] {
        assert!(Controller::load(&old_save(&bad), |_| vec![]).is_err());
    }
    let mut bytes = old_save(&saved);
    for end in [0, 2, saved.len(), bytes.len() - 1] {
        assert!(Controller::load(&bytes[..end], |_| vec![]).is_err());
    }
    bytes[3] = 0xff;
    assert!(Controller::load(&bytes, |_| vec![]).is_err());
}

#[test]
fn failed_install_keeps_program_rules_and_clock() {
    let (_, saved) = texts();
    let filtered = saved.replacen("\")", "\", { filter = \"white;all;food\" })", 1);
    let bytes = old_save(&filtered);
    let mut selected = Vec::new();
    let mut controller = Controller::load(&bytes, |rule| {
        selected.push(rule.encode());
        vec![7]
    })
    .unwrap();
    assert_eq!(selected, ["white;all;food"]);
    assert_eq!(controller.save(), bytes);

    // 原筛选串能解析，但百分号转义后会超过筛选规则自己的限额。
    let source = format!(
        "every(1,function()move(\"a\",\"b\",{{filter=\"white;all;name={}\"}})end)",
        "%".repeat(400)
    );
    let bad = from_luau(&source).unwrap().program;
    assert!(controller.set_program(bad, |_| panic!()).is_err());
    assert_eq!(controller.save(), bytes);
}

#[test]
fn card_program_fits_the_two_byte_length_exactly() {
    let mut program = from_luau("every(1,function()move(\"a\",\"b\")end)")
        .unwrap()
        .program;
    let mw_program::Stmt::Move(first) = &mut program.triggers[0].body[0] else {
        unreachable!()
    };
    // 固定部分 41 字节，每个名字含引号和分隔符共 28 字节，前两个缩短 26 字节。
    first.from = vec!["a".repeat(24); 2340];
    first.from[0] = "a".into();
    first.from[1] = "a".repeat(21);
    assert_eq!(to_luau(&program).len(), usize::from(u16::MAX));
    let mut controller = Controller::default();
    controller.set_program(program.clone(), |_| vec![]).unwrap();
    let bytes = controller.save();
    let back = Controller::load(&bytes, |_| vec![]).unwrap();
    assert_eq!(back.program(), &program);
    assert_eq!(back.save(), bytes);

    let mw_program::Stmt::Move(first) = &mut program.triggers[0].body[0] else {
        unreachable!()
    };
    first.from[0].push('a');
    assert!(mw_program::validate(&program).is_ok());
    assert!(controller.set_program(program, |_| panic!()).is_err());
    assert_eq!(controller.save(), bytes);
}
