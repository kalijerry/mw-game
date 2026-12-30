//! 把崩溃报告、采样结果或一串地址还原成函数和行号。
//!
//! ```text
//! mw-symbolize [--symbols 目录] [--source 仓库目录] [--all] 崩溃报告.txt
//! mw-symbolize [--symbols 目录] --frame-asm 帧号 --binary 程序文件 崩溃报告.txt
//! mw-symbolize [--symbols 目录] [--source 仓库目录] [--all] 采样.mwprof
//! mw-symbolize [--symbols 目录] --disasm 函数名或名次 --binary 程序文件或目录 采样.mwprof
//! mw-symbolize [--symbols 目录] --module mw-game.exe 0x1a2b0 0x1a2f4
//! ```
//!
//! 不给 `--symbols` 时用本程序所在目录，符号包解压后直接运行即可。

use mw_symbols::{disassemble_crash_frame, symbolize, Hotspots, Profile, SymbolDir};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str =
    "用法：mw-symbolize [--symbols 目录] [--source 仓库目录] [--all] 崩溃报告.txt\n\
     或：mw-symbolize [--symbols 目录] --frame-asm 帧号 --binary 程序文件 崩溃报告.txt\n\
     或：mw-symbolize [--symbols 目录] [--disasm 函数 --binary 程序] 采样.mwprof\n\
     或：mw-symbolize [--symbols 目录] --module 模块名 0x偏移…";

fn run(args: Vec<String>) -> Result<bool, String> {
    let (mut dir, mut module, mut rest) = (None, None, Vec::new());
    let (mut source, mut all) = (None, false);
    let (mut disasm, mut binary) = (None, None);
    let mut frame_asm = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--symbols" => dir = Some(PathBuf::from(args.next().ok_or(USAGE)?)),
            "--source" => source = Some(PathBuf::from(args.next().ok_or(USAGE)?)),
            "--all" => all = true,
            "--disasm" => disasm = Some(args.next().ok_or(USAGE)?),
            "--frame-asm" => {
                frame_asm = Some(
                    args.next()
                        .ok_or(USAGE)?
                        .parse::<usize>()
                        .map_err(|_| "--frame-asm 需要从 0 起算的帧号")?,
                );
            }
            "--binary" => binary = Some(PathBuf::from(args.next().ok_or(USAGE)?)),
            // 默认输出就是文本，接受这个开关是为了和其他调试工具写法一致。
            "--text" => {}
            "--module" => module = Some(args.next().ok_or(USAGE)?),
            _ => rest.push(arg),
        }
    }
    if frame_asm.is_some() && (module.is_some() || disasm.is_some() || source.is_some() || all) {
        return Err("--frame-asm 只与 --binary、--symbols 或 --text 一起使用".into());
    }
    let dir = dir
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            Some(exe.parent()?.to_owned())
        })
        .ok_or(USAGE)?;
    let dir = SymbolDir::new(&dir);
    if let Some(module) = module {
        let offsets = rest
            .iter()
            .map(|a| u64::from_str_radix(a.trim_start_matches("0x"), 16))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| USAGE)?;
        let symbols = dir.open(&module, None).map_err(|e| e.to_string())?;
        let all = symbols.resolve(&offsets).map_err(|e| e.to_string())?;
        for (offset, places) in offsets.iter().zip(all) {
            println!("address offset={offset:#x}");
            for p in places {
                println!(
                    "at function={:?} file={:?} line={}",
                    p.function.as_deref().unwrap_or("?"),
                    p.file.as_deref().unwrap_or("?"),
                    p.line.unwrap_or(0)
                );
            }
        }
        return Ok(true);
    }
    let [path] = rest.as_slice() else {
        return Err(USAGE.into());
    };
    let report = std::fs::read_to_string(path).map_err(|e| format!("读不了报告：{e}"))?;
    if let Some(frame_index) = frame_asm {
        let binary = binary.ok_or("--frame-asm 要用 --binary 给出生成报告时的程序文件")?;
        let text = disassemble_crash_frame(&report, frame_index, &dir, &binary)?;
        print!("{text}");
        return Ok(true);
    }
    if let Some(profile) = Profile::parse(&report) {
        let hot = Hotspots::new(profile, &dir);
        if let Some(wanted) = disasm {
            let binary = binary.ok_or("反汇编要用 --binary 给出采样时跑的那个程序文件")?;
            let text = hot.disassemble(&wanted, &dir, &binary, source.as_deref(), all)?;
            print!("{text}");
        } else {
            print!("{}", hot.text(all));
        }
        return Ok(hot.problems.is_empty());
    }
    let stack = symbolize(&report, &dir, source.as_deref())
        .ok_or("这份报告没有地址节（旧版本生成的报告无法还原）")?;
    if all {
        print!("{}", stack.all_frames());
        for problem in &stack.problems {
            eprintln!("{problem}");
        }
    } else {
        print!("{}", stack.text());
    }
    Ok(stack.problems.is_empty())
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(true) => ExitCode::SUCCESS,
        // 有模块没还原出来（缺符号或编号不符），输出不完整。
        Ok(false) => ExitCode::from(2),
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
