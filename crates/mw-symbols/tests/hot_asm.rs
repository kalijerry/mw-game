//! 用自己这个测试程序造一份采样结果，热点表和反汇编应当指到本文件里的函数。
#![cfg(all(target_os = "linux", target_env = "gnu", target_arch = "x86_64"))]

use mw_stack::{ModuleTable, Profile, Sample};
use mw_symbols::{Hotspots, SymbolDir};
use std::path::Path;

#[inline(never)]
fn spin(seed: u64) -> u64 {
    (0..std::hint::black_box(64)).fold(seed, |x, i| x.wrapping_mul(31).wrapping_add(i))
}

#[test]
fn ranks_and_disassembles() {
    let mut table = ModuleTable::default();
    let spin_at: fn(u64) -> u64 = spin;
    let frame = table.locate(std::hint::black_box(spin_at) as usize);
    let profile = Profile {
        build: "test".into(),
        os: "linux".into(),
        hz: 100,
        duration_ms: 100,
        threads: vec!["main".into()],
        modules: table.into_modules(),
        samples: vec![Sample {
            thread: 0,
            count: 10,
            frames: vec![frame],
        }],
    };
    let exe = std::env::current_exe().unwrap();
    let dir = std::env::temp_dir().join(format!("mw-hot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(&exe, dir.join(exe.file_name().unwrap())).unwrap();
    let symbols = SymbolDir::new(&dir);
    let hot = Hotspots::new(profile, &symbols);
    let text = hot.text(false);
    assert!(text.contains("hot rank=1 self=100.0%"), "{text}");
    assert!(text.contains("hot_asm::spin"), "{text}");
    let root = hot.flame();
    assert_eq!(root.samples, 10);
    assert!(!root.children.is_empty());
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    let asm = hot
        .disassemble("spin", &symbols, &exe, Some(source), false)
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(asm.contains("insn addr="), "{asm}");
    assert!(asm.contains("self=100.0%"), "{asm}");
    assert!(asm.contains("hot_asm.rs"), "{asm}");
    std::hint::black_box(spin(1));
}
