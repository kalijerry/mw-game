//! 潮汐港八发演练。--play 逐步决策，--yard 对照不同装配和平台。

use mw_weapon_training::{
    assembly::Layout,
    drill::{replay, trial, Disconnect, Obstacle, Route, Step, QUAY, SHIP, TANK},
    Outcome, Policy, Reject,
};
use std::io::{self, Write};
use std::process::ExitCode;

const SCENES: [&str; 6] = [
    "晴天手瞄",
    "左侧低墙",
    "靶船绕岛",
    "货列过境",
    "断电手接",
    "来电重连",
];

fn describe(value: Outcome) -> String {
    match value {
        Outcome::Skipped => "未选",
        Outcome::Fired => "已发",
        Outcome::Blocked(cell) => return format!("墙格 {cell:?}"),
        Outcome::Forbidden => "禁射",
        Outcome::Empty => "空仓",
        Outcome::Unloaded => "待装填",
        Outcome::Waiting => "等待齐发",
        Outcome::LostSight => "失去观测",
        Outcome::Cooling => "冷却",
    }
    .to_owned()
}

fn show(step: &Step) {
    match step.confirmation {
        Some(Ok([left, right])) => println!("左口 {}　右口 {}", describe(left), describe(right)),
        Some(Err(error)) => println!("请求被拒 {error:?}"),
        None => println!("未提交新确认"),
    }
    if step.probe == Some(Err(Reject::Unauthorized)) {
        println!("无权席位的请求被拒绝");
    }
    for hit in &step.impacts {
        println!(
            "第 {} 拍　{}",
            hit.at,
            if hit.flipped { "翻牌" } else { "落水" }
        );
    }
    let l = step.ledger;
    println!(
        "左 {}　右 {}　箱 {}　已发 {}　其中翻牌 {}",
        l.left, l.right, l.chest, l.fired, l.flipped
    );
}

fn choice(prompt: &str) -> io::Result<bool> {
    loop {
        print!("{prompt}　[回车选 1，2 切换，q 退出] ");
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        match line.trim() {
            "1" | "" => return Ok(false),
            "2" => return Ok(true),
            "q" => return Err(io::ErrorKind::Interrupted.into()),
            _ => println!("请输入 1、2 或 q。"),
        }
    }
}

fn yard() -> io::Result<()> {
    println!("潮汐港　/　同一堵墙，同一艘靶船。每行独立开局，只确认一次。");
    for (station, pose) in [("岸座", QUAY), ("车头抬高", TANK), ("船体左移并横摇", SHIP)]
    {
        println!("\n{station}");
        for (name, layout) in [
            ("高处手持", Layout::Handheld),
            ("墙孔机关", Layout::Wall),
            ("四节长炮", Layout::Long),
            ("双联短炮", Layout::Twin),
        ] {
            let step = trial(layout, pose, Obstacle::Wall)
                .map_err(|e| io::Error::other(format!("装配失败 {e:?}")))?;
            let [left, right] = step
                .confirmation
                .ok_or_else(|| io::Error::other("缺少确认"))?
                .map_err(|e| io::Error::other(format!("请求被拒 {e:?}")))?;
            let result = if layout == Layout::Twin {
                format!("左口 {}　右口 {}", describe(left), describe(right))
            } else {
                describe(left)
            };
            println!("{name}　{result}　翻牌 {}", step.ledger.flipped);
        }
    }
    Ok(())
}

fn run() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let play = match (args.next().as_deref(), args.next()) {
        (Some("--play"), None) => true,
        (Some("--yard"), None) => return yard(),
        (None, None) => false,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "可选参数为 --play 或 --yard",
            ))
        }
    };
    let mut route = Route::default();
    println!("潮汐港　/　双联架八发演练　　左 3　右 3　箱 2");
    for (i, name) in SCENES.into_iter().enumerate() {
        println!("\n{}　{name}", i + 1);
        if play {
            match i {
                1 if choice("左口被挡。1 就绪先打　2 等齐")? => {
                    route.wall = Policy::Together
                }
                3 if choice("试验断线时刻。1 提交后　2 提交前")? => {
                    route.disconnect = Disconnect::Before
                }
                4 if choice("右口空膛时照常手填。1 手摇打左口　2 停火")? => {
                    route.manual = false
                }
                _ => {}
            }
        }
        // 从初始状态重建，选择只改变当前和后续场景，不在上次重放结果上重复扣弹。
        let frames = replay(route).map_err(|e| io::Error::other(format!("演练中断 {e:?}")))?;
        show(&frames[i]);
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::Interrupted | io::ErrorKind::UnexpectedEof
            ) =>
        {
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
