//! 测试子进程：就是本程序带 `--gpu-bench`。关掉页面或退出游戏时一起结束。

use crate::gpu_bench::progress;
use mw_ui::settings::ShaderTier;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

/// 失败时给玩家看子进程最后几行输出。
const TAIL: usize = 6;

#[derive(Clone, Copy)]
pub(super) enum Depth {
    Quick,
    Full,
    /// 玩家当前的画面设置，关、开遮挡剔除各测一遍。
    Occlusion(Current),
}

/// 遮挡剔除对比用的画面设置。
#[derive(Clone, Copy)]
pub(super) struct Current {
    pub size: [u32; 2],
    pub shaders: ShaderTier,
    pub glow: bool,
    pub radius: u32,
}

/// 对比只测一种配置，参数拼成和命令行一样的样子。
fn occlusion_args(now: Current) -> Vec<String> {
    let mut args = vec![
        "--occlusion-compare".to_owned(),
        "--size".to_owned(),
        format!("{}x{}", now.size[0].max(1), now.size[1].max(1)),
        "--radius".to_owned(),
        now.radius.clamp(2, 32).to_string(),
        "--rounds".to_owned(),
        "3".to_owned(),
    ];
    let tier = match now.shaders {
        ShaderTier::Basic => None,
        ShaderTier::Low => Some("--low"),
        ShaderTier::Medium => Some("--medium"),
        ShaderTier::High => Some("--high"),
        ShaderTier::Top => Some("--top"),
        ShaderTier::Cinema => Some("--cinema"),
    };
    args.extend(tier.map(str::to_owned));
    if now.glow && tier.is_some() {
        args.push("--glow".to_owned());
    }
    args
}

pub(super) enum State {
    Running { done: f32, status: String },
    Done,
    Failed(String),
}

pub(super) struct Run {
    dir: PathBuf,
    child: Child,
    lines: Receiver<String>,
    started: Instant,
    /// 第一条进度到达的时刻；之前是在生成测试世界。
    measuring: Option<Instant>,
    progress: (usize, usize),
    tail: VecDeque<String>,
    /// 子进程已经结束时的结果。
    ended: Option<Result<(), String>>,
}

fn minutes(seconds: u64) -> String {
    mw_ui::i18n::tr_args(
        "desk.perf.minutes",
        &[
            ("m", &(seconds / 60).to_string()),
            ("s", &format!("{:02}", seconds % 60)),
        ],
    )
}

impl Run {
    pub(super) fn start(depth: Depth, compat: bool, active: &str) -> Result<Self, String> {
        // 手机上程序是系统进程载入的库，没有能再开一份的可执行文件。
        if cfg!(target_os = "android") {
            return Err(mw_ui::i18n::tr("desk.perf.no_phone"));
        }
        let dir = crate::storage::directory()?
            .join("bench")
            .join(crate::storage::unix_now().to_string());
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut command = Command::new(exe);
        // 游戏内只测通用超分，独立命令行仍可用原矩阵作算法对照。
        command.arg("--gpu-bench").arg(&dir);
        match depth {
            Depth::Occlusion(now) => command.args(occlusion_args(now)),
            Depth::Quick | Depth::Full => command.args(["--matrix", "--general-only"]),
        };
        // 用窗口实际使用的接口，不读取玩家尚未重启的选择，也不继承相冲突的环境偏好。
        let backend = match active {
            "dx12" | "vulkan" if cfg!(windows) => active,
            _ => "wgpu",
        };
        command.arg(format!("--backend={backend}"));
        if matches!(depth, Depth::Quick) {
            command.arg("--quick");
        }
        if compat {
            command.arg("--compat");
        }
        // 实验版的开关不带进测试，被中途结束也不会让它以为上次崩了。
        #[cfg(feature = "lab")]
        command.arg("--lab-off");
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let (send, lines) = std::sync::mpsc::channel();
        if let Some(err) = child.stderr.take() {
            std::thread::spawn(move || {
                for line in BufReader::new(err).split(b'\n').map_while(Result::ok) {
                    let line = String::from_utf8_lossy(&line).trim_end().to_owned();
                    if send.send(line).is_err() {
                        break;
                    }
                }
            });
        }
        Ok(Self {
            dir,
            child,
            lines,
            started: Instant::now(),
            measuring: None,
            progress: (0, 0),
            tail: VecDeque::new(),
            ended: None,
        })
    }

    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    /// 收下子进程的输出；返回管道是否已经读完。
    fn drain(&mut self) -> bool {
        loop {
            match self.lines.try_recv() {
                Ok(line) => match progress::parse(&line) {
                    Some(p) => {
                        self.measuring.get_or_insert_with(Instant::now);
                        self.progress = p;
                    }
                    None => {
                        if self.tail.len() == TAIL {
                            self.tail.pop_front();
                        }
                        self.tail.push_back(line);
                    }
                },
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => return true,
            }
        }
    }

    pub(super) fn poll(&mut self) -> State {
        let read_all = self.drain();
        if self.ended.is_none() {
            self.ended = match self.child.try_wait() {
                Ok(Some(status)) if status.success() => Some(Ok(())),
                Ok(Some(status)) => Some(Err(status.to_string())),
                Ok(None) => None,
                Err(e) => Some(Err(e.to_string())),
            };
        }
        match &self.ended {
            Some(Ok(())) => State::Done,
            // 等报错读完再显示。
            Some(Err(status)) if read_all => {
                let mut why = status.clone();
                for line in &self.tail {
                    why.push('\n');
                    why.push_str(line);
                }
                State::Failed(why)
            }
            _ => self.running(),
        }
    }

    fn running(&self) -> State {
        let elapsed = minutes(self.started.elapsed().as_secs());
        let (done, total) = self.progress;
        let status = match self.measuring {
            Some(at) if done > 0 && total > done => {
                let left = at.elapsed().as_secs_f64() * (total - done) as f64 / done as f64;
                mw_ui::i18n::tr_args(
                    "desk.perf.status_left",
                    &[("elapsed", &elapsed), ("left", &minutes(left as u64))],
                )
            }
            _ => mw_ui::i18n::tr_args("desk.perf.status_preparing", &[("elapsed", &elapsed)]),
        };
        let done = if total == 0 {
            0.
        } else {
            done as f32 / total as f32
        };
        State::Running { done, status }
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        // 已经结束的进程再结束一次只会报错，不用管。
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
