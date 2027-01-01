//! 跨模块接线集成测试：验证符号目录、崩溃栈还原、热点统计、火焰图与反汇编的协作不变量。

use mw_stack::{Capture, Frame, Module, Profile, Sample};
use mw_symbols::{
    disassemble_crash_frame, excerpt, symbolize, Error, Hotspots, SymbolDir, Symbols,
};
use std::path::Path;

fn empty_dir() -> SymbolDir {
    SymbolDir::new(Path::new("/nonexistent/mw-symbols-wiring-empty"))
}

fn mod_info(name: &str, id: Option<&str>) -> Module {
    Module {
        name: name.into(),
        id: id.map(Into::into),
    }
}

fn frm(module: Option<usize>, offset: u64) -> Frame {
    Frame { module, offset }
}

fn cap_report(header: &str, modules: Vec<Module>, frames: Vec<Frame>) -> String {
    let cap = Capture { modules, frames };
    format!("=== Crash Report ===\n{header}\n{}", cap.section())
}

fn base_profile(modules: Vec<Module>, threads: Vec<&str>, samples: Vec<Sample>) -> Profile {
    Profile {
        build: "b7".into(),
        os: "linux".into(),
        hz: 200,
        duration_ms: 100,
        threads: threads.into_iter().map(Into::into).collect(),
        modules,
        samples,
    }
}

#[test]
fn symbolize_header_parsing_and_missing_sections() {
    let dir = empty_dir();
    assert!(symbolize("", &dir, None).is_none());
    assert!(symbolize("commit: abc\nos: linux\nplain text", &dir, None).is_none());

    let report = cap_report(
        "commit: build-42\nos: linux\nthread: worker\n\
         location: D:\\a\\mw-game\\crates\\demo\\src\\lib.rs:12\n\
         message: boom\n--- Backtrace ---\ncommit: shadow\nthread: shadow",
        vec![mod_info("mw-game", Some("elf:deadbeef"))],
        vec![frm(Some(0), 0x0), frm(None, 0x2048)],
    );
    let stack = symbolize(&report, &dir, None).expect("report has stack section");
    assert_eq!(stack.header.build.as_deref(), Some("build-42"));
    assert_eq!(stack.header.os.as_deref(), Some("linux"));
    assert_eq!(stack.header.thread.as_deref(), Some("worker"));
    assert_eq!(stack.header.message.as_deref(), Some("boom"));
    assert_eq!(stack.frames.len(), 2);
    assert_eq!((stack.frames[0].index, stack.frames[0].offset), (0, 0));
    assert_eq!(stack.frames[0].module, "mw-game");
    assert!(stack.frames[0].location.is_none());
    assert_eq!((stack.frames[1].index, stack.frames[1].offset), (1, 0x2048));
    assert_eq!(stack.frames[1].module, "?");
    assert_eq!(stack.problems.len(), 1);
    assert!(stack.problems[0].contains("mw-game"));

    let rendered = stack.text();
    assert_eq!(rendered, stack.text());
    assert_eq!(stack.all_frames(), rendered);
    assert!(rendered.starts_with("mw-diag/1 build=build-42 os=linux"));
    assert!(rendered.contains("location=crates/demo/src/<addr>"));
    assert!(rendered.contains("warning reason="));
    assert!(rendered.contains("module=? offset=0x2048 no_data=true"));
    assert!(rendered.contains("module=mw-game offset=0x0 no_data=true"));
}

#[test]
fn symbolize_uses_last_stack_section_and_preserves_frame_order() {
    let dir = empty_dir();
    let earlier = Capture {
        modules: vec![],
        frames: vec![frm(None, 0x999)],
    };
    let latest = Capture {
        modules: vec![mod_info("alpha", None)],
        frames: vec![frm(Some(0), 0x100), frm(Some(0), 0x200)],
    };
    let report = format!(
        "=== Crash Report ===\ncommit: r1\n{}{}",
        earlier.section(),
        latest.section()
    );
    let stack = symbolize(&report, &dir, None).unwrap();
    assert_eq!(stack.frames.len(), 2);
    assert_eq!(stack.frames[0].offset, 0x100);
    assert_eq!(stack.frames[1].offset, 0x200);
}

#[test]
fn hotspots_empty_profile_produces_no_data_report_and_empty_flame() {
    let dir = empty_dir();
    let profile = base_profile(vec![], vec!["main"], vec![]);
    let hot = Hotspots::new(profile.clone(), &dir);
    assert_eq!(hot.profile(), &profile);
    assert!(hot.problems.is_empty());
    assert!(hot.ranking().is_empty());
    let flame = hot.flame();
    assert_eq!(flame.samples, 0);
    assert!(flame.name.is_empty() && flame.children.is_empty());

    let short = hot.text(false);
    assert_eq!(short, hot.text(true));
    assert!(short.contains("no_data") && short.contains("没有采到样本"));
}

#[test]
fn hotspots_ranking_flame_and_text_deduplicate_recursive_frames() {
    let dir = empty_dir();
    let (f_a, f_b, f_u) = (frm(Some(0), 0x10), frm(Some(0), 0x20), frm(None, 0x30));
    let samples = vec![
        // 递归出现 f_a：total 只计一次 sample.count (6)
        Sample {
            thread: 0,
            count: 6,
            frames: vec![f_a, f_a, f_b],
        },
        Sample {
            thread: 1,
            count: 4,
            frames: vec![f_u, f_b],
        },
    ];
    let profile = base_profile(
        vec![mod_info("engine", Some("elf:1111"))],
        vec!["sim", "io"],
        samples,
    );
    let hot = Hotspots::new(profile, &dir);
    assert_eq!(hot.problems.len(), 1);
    assert!(hot.problems[0].contains("engine"));

    let rows = hot.ranking();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        (rows[0].0.as_str(), rows[0].1, rows[0].2),
        ("engine+0x10", 6, 6)
    );
    assert_eq!((rows[1].0.as_str(), rows[1].1, rows[1].2), ("?+0x30", 4, 4));
    assert_eq!(
        (rows[2].0.as_str(), rows[2].1, rows[2].2),
        ("engine+0x20", 0, 10)
    );

    let flame = hot.flame();
    assert_eq!(flame.samples, 10);
    assert_eq!(flame.children.len(), 1);
    let root = &flame.children[0];
    assert_eq!((root.name.as_str(), root.samples), ("engine+0x20", 10));
    assert_eq!(
        (root.children[0].name.as_str(), root.children[0].samples),
        ("engine+0x10", 6)
    );
    assert_eq!(
        (root.children[1].name.as_str(), root.children[1].samples),
        ("?+0x30", 4)
    );

    let text = hot.text(false);
    assert_eq!(text, hot.text(false));
    assert_eq!(text, hot.text(true));
    assert!(text.contains("code=hottest_function"));
    assert!(text.contains("function=engine+0x10 self=60.0% samples=10"));
    assert!(text.contains("thread name=sim share=60.0% samples=6"));
    assert!(text.contains("thread name=io share=40.0% samples=4"));
    assert!(text.contains("leaf_first=\"engine+0x10 < engine+0x10 < engine+0x20\""));
}

#[test]
fn hotspots_disassemble_rejects_invalid_queries_and_missing_modules() {
    let dir = empty_dir();
    let binary = Path::new("/nonexistent/mw-symbols-wiring-bin");
    let samples = vec![
        Sample {
            thread: 0,
            count: 5,
            frames: vec![frm(None, 0x40)],
        },
        Sample {
            thread: 0,
            count: 2,
            frames: vec![frm(Some(0), 0x80)],
        },
    ];
    let profile = base_profile(vec![mod_info("mod-a", None)], vec!["main"], samples);
    let hot = Hotspots::new(profile, &dir);

    for bad in ["missing-fn", "0", "99"] {
        let err = hot.disassemble(bad, &dir, binary, None, false).unwrap_err();
        assert!(err.contains("热点里没有"), "{bad}: {err}");
    }
    assert!(hot
        .disassemble("1", &dir, binary, None, false)
        .unwrap_err()
        .contains("认不出模块"));
    assert!(hot
        .disassemble("mod-a+0x80", &dir, binary, None, false)
        .unwrap_err()
        .contains("符号目录里没有"));
}

#[test]
fn disassemble_crash_frame_enforces_guard_chain() {
    let dir = empty_dir();
    let binary = Path::new("/nonexistent/mw-symbols-wiring-bin");
    let check = |report: &str, idx: usize| disassemble_crash_frame(report, idx, &dir, binary);

    assert_eq!(
        check("not a report", 0).unwrap_err(),
        "文件不是本项目的崩溃报告"
    );
    assert_eq!(
        check("=== Crash Report ===\ncommit: a\n", 0).unwrap_err(),
        "报告没有调用栈地址节"
    );
    assert!(check(&cap_report("", vec![], vec![]), 0)
        .unwrap_err()
        .contains("共有 0 帧"));
    assert_eq!(
        check(&cap_report("", vec![], vec![frm(None, 0x10)]), 0).unwrap_err(),
        "报告没有记录该帧所属的模块"
    );
    assert_eq!(
        check(
            &cap_report(
                "",
                vec![mod_info("libc.so.6", Some("elf:1234"))],
                vec![frm(Some(0), 0x10)]
            ),
            0
        )
        .unwrap_err(),
        "此帧不在本项目宿主的程序文件里"
    );

    for host in [
        "mw-game",
        "mw-game.exe",
        "mw-headless",
        "mw-headless.exe",
        "mw-server",
        "mw-server.exe",
        "mw-network",
        "mw-network.exe",
    ] {
        let rep = cap_report("", vec![mod_info(host, None)], vec![frm(Some(0), 0x10)]);
        assert_eq!(check(&rep, 0).unwrap_err(), "报告没有该模块的构建编号");
    }

    let zero_ret = cap_report(
        "",
        vec![mod_info("mw-server", Some("elf:abcd"))],
        vec![frm(Some(0), 0)],
    );
    assert_eq!(check(&zero_ret, 0).unwrap_err(), "无效的栈帧返回地址");

    let valid_hdr = cap_report(
        "",
        vec![mod_info("mw-network", Some("elf:abcd"))],
        vec![frm(Some(0), 0x20)],
    );
    assert!(check(&valid_hdr, 0).unwrap_err().contains("--binary"));
}

#[test]
fn symbol_dir_errors_and_excerpt_boundaries() {
    let dir = empty_dir();
    let err = dir.open("mw-game", Some("elf:1234")).err().unwrap();
    assert!(matches!(err, Error::Missing(ref name) if name == "mw-game"));
    assert_eq!(err.to_string(), "符号目录里没有 mw-game 的符号");

    let missing_path = Path::new("/nonexistent/mw-symbols-wiring.sym");
    let open_err = Symbols::open(missing_path, None).err().unwrap();
    assert!(matches!(open_err, Error::Unreadable(_, _)));
    assert!(open_err.to_string().contains("mw-symbols-wiring.sym"));

    let mismatch_err = Symbols::open(missing_path, Some("elf:9999")).err().unwrap();
    assert!(matches!(
        mismatch_err,
        Error::Mismatch { ref expected, ref found } if expected == "elf:9999" && found == "无"
    ));
    assert!(mismatch_err.to_string().contains("elf:9999"));

    let fake_root = Path::new("/nonexistent/mw-symbols-wiring-src");
    assert_eq!(excerpt(fake_root, "src/lib.rs", 0), None);
    assert_eq!(excerpt(fake_root, "lib.rs", 1), None);
    assert_eq!(excerpt(fake_root, "/a/b/c.rs", 5), None);
}
