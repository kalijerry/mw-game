//! 从现有 panic 报告和同一构建的本地文件还原栈帧附近的指令。

use crate::asm::{intel_formatter, AROUND, MAX_BYTES};
use crate::dir::SymbolDir;
use crate::file::base_of;
use crate::stack::Header;
use iced_x86::{Decoder, DecoderOptions, Formatter, Instruction};
use mw_optrace::text::{Header as TextHeader, Limits, Line, Redactor, Report};
use mw_stack::Capture;
use object::read::{Object, ObjectSection, ReadCache, ReadRef};
use std::collections::VecDeque;
use std::fs::File;
use std::path::Path;

/// x86-64 单条指令的最大字节数。
const MAX_INSN_BYTES: u64 = 15;

/// 从报告中指定的栈帧（最内层为 0）查看相邻指令，输出 `mw-diag/1`。
///
/// 只接受本项目宿主的二进制，报告必须含构建编号，二进制和符号也须同号。
/// 帧记录的是 panic 钩子抓到的返回地址，标记对准结束于该地址的指令。
/// 输出的机器码来自本地构建产物，原始异常地址和寄存器没有记录。
pub fn disassemble_crash_frame(
    report: &str,
    frame_index: usize,
    symbols: &SymbolDir,
    binary: &Path,
) -> Result<String, String> {
    if report.lines().next() != Some("=== Crash Report ===") {
        return Err("文件不是本项目的崩溃报告".into());
    }
    let addresses = Capture::parse(report).ok_or("报告没有调用栈地址节")?;
    let frame = addresses.frames.get(frame_index).ok_or_else(|| {
        format!(
            "没有第 {frame_index} 帧（报告共有 {} 帧，编号从 0 起）",
            addresses.frames.len()
        )
    })?;
    let module = frame
        .module
        .and_then(|index| addresses.modules.get(index))
        .ok_or("报告没有记录该帧所属的模块")?;
    if !matches!(
        module.name.as_str(),
        "mw-game"
            | "mw-game.exe"
            | "mw-headless"
            | "mw-headless.exe"
            | "mw-server"
            | "mw-server.exe"
            | "mw-network"
            | "mw-network.exe"
    ) {
        return Err("此帧不在本项目宿主的程序文件里".into());
    }
    let expected = module.id.as_deref().ok_or("报告没有该模块的构建编号")?;
    let ret = frame.offset;
    let target = ret.checked_sub(1).ok_or("无效的栈帧返回地址")?;

    if !binary.is_file() {
        return Err("请用 --binary 指定同一次构建的本地程序文件".into());
    }
    let data = ReadCache::new(File::open(binary).map_err(|e| format!("读不了程序文件：{e}"))?);
    let file = object::File::parse(&data).map_err(|e| format!("认不出程序文件：{e}"))?;
    let found = mw_stack::object_build_id(&file).ok_or("程序文件没有构建编号")?;
    if found.as_str() != expected {
        return Err("程序文件与报告的构建编号不一致，请选择生成该报告时的程序".into());
    }
    if file.architecture() != object::Architecture::X86_64 {
        return Err("反汇编目前只支持 x86-64 的程序".into());
    }
    let symbols = symbols
        .open(&module.name, Some(expected))
        .map_err(|err| err.to_string())?;
    let (start, end) = symbols
        .function_range(target)
        .map_err(|err| err.to_string())?
        .filter(|(start, end)| (*start..*end).contains(&target))
        .ok_or("符号里查不到该帧所在函数的范围")?;
    if ret - start > MAX_BYTES {
        return Err("返回地址离函数入口过远，超出离线反汇编的读取上限".into());
    }
    let end = end.min(ret.saturating_add(AROUND as u64 * MAX_INSN_BYTES));
    let address = base_of(&file)
        .checked_add(start)
        .ok_or("函数入口超出程序地址范围")?;
    let size = end - start;
    let file_offset = file
        .sections()
        .filter(|section| section.kind() == object::SectionKind::Text)
        .find_map(|section| {
            let relative = address.checked_sub(section.address())?;
            let (offset, file_size) = section.file_range()?;
            if relative.checked_add(size)? > file_size.min(section.size()) {
                return None;
            }
            offset.checked_add(relative)
        })
        .ok_or("本地程序没有该函数的机器码")?;
    let bytes = (&data)
        .read_bytes_at(file_offset, size)
        .map_err(|_| "读不了该函数的机器码")?;
    let instructions = around_return(bytes, start, ret)?;

    let header = Header::parse(report);
    let mut out = Report::new(TextHeader {
        build: header.build.unwrap_or_default(),
        os: header.os.unwrap_or_default(),
        ..TextHeader::default()
    });
    out.summary(
        Line::new("finding")
            .field("code", "panic_stack_frame_disassembly")
            .field("source", "panic_stack_return_address")
            .field("basis", "inferred")
            .field("frame", frame_index)
            .field("module", &module.name)
            .field("return_offset", format!("{ret:#x}")),
    );
    out.summary(Line::no_data(
        "registers",
        "panic 报告没有原始系统异常的寄存器",
    ));
    let mut formatter = intel_formatter();
    for instruction in instructions {
        let mut text = String::new();
        formatter.format(&instruction, &mut text);
        out.push(
            "asm",
            Line::new("insn")
                .field("addr", format!("{:#x}", instruction.ip()))
                .field(
                    "before_return",
                    if instruction.next_ip() == ret {
                        "yes"
                    } else {
                        "no"
                    },
                )
                .field("text", text),
        );
    }
    Ok(out.render(&Limits::default(), &Redactor::local(Vec::new())))
}

fn around_return(bytes: &[u8], start: u64, ret: u64) -> Result<VecDeque<Instruction>, String> {
    // x86 指令是变长的，从符号给出的入口开始解码，不能从返回地址倒着猜。
    let mut decoder = Decoder::with_ip(64, bytes, start, DecoderOptions::NONE);
    let mut out = VecDeque::with_capacity(AROUND * 2 + 1);
    while decoder.can_decode() {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            return Err("函数范围内遇到了无法解码的指令".into());
        }
        let end = instruction.next_ip();
        if end < ret {
            if out.len() == AROUND {
                out.pop_front();
            }
            out.push_back(instruction);
            continue;
        }
        if end != ret {
            break;
        }
        out.push_back(instruction);
        for _ in 0..AROUND {
            if !decoder.can_decode() {
                break;
            }
            let next = decoder.decode();
            if next.is_invalid() {
                return Err("返回地址之后遇到了无法解码的指令".into());
            }
            out.push_back(next);
        }
        return Ok(out);
    }
    Err("报告的返回地址无法与函数内的指令边界对齐".into())
}
