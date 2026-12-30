//! 用纯存储负载对照文件和数据库后端的玩家检查点。
//!
//! 从仓库根目录运行：
//! cargo run --release --locked -p mw-player-db --example player_checkpoint -- --rounds 50
//!
//! 默认在系统临时目录中新建独占子目录，可用 --temp-parent 选择待测磁盘上的现有目录。
//! 各组预存 4096 名玩家，只更新相同的 1、32 或 128 名活跃玩家；首存和一次预热不入样本。
//! 标准输出为逐代 CSV；环境、P50/P95/P99、最大值与核对状态输出到标准错误。
//! 计时从开始世界批次到 flush 返回，包含预写、数据库连接开关及世界清单发布。
//! 这是同步检查点确认延迟；真实交接回执、模拟线程停顿和队列峰值需要独立的宿主负载。
//! logical_shard_bytes 来自文件分片长度，代表两个后端共用的输入编码；index_bytes 单列。
//! backend_file_len_delta_bytes 只统计分片文件或数据库、WAL 与共享内存文件的长度净变化。
//! 两列 process_* 来自 Linux /proc/self/io，表示进程的写入请求量与内核归因的写量；
//! 计数不可用时留空。设备实际写入和文件系统元数据写入需要另行测量。
//! 每组先测文件再测数据库。记录结果时，请注明临时目录所在设备及文件系统。

mod metrics;
mod workload;

use metrics::{file_shards, DbFootprint, ProcessIo, Sample};
use mw_player_store::INDEX_DOMAIN;
use mw_save::{DirStore, StateStore, WorldMeta};
use mw_world::Registry;
use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use workload::{checkpoint, verify, Backend, Fixture, REGISTERED};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const USAGE: &str = "player_checkpoint [--rounds 1..=250] [--temp-parent EXISTING_DIR]";

struct Options {
    rounds: u64,
    parent: PathBuf,
}

fn options() -> Result<Option<Options>> {
    let mut rounds = 50;
    let mut parent = env::temp_dir();
    let mut args = env::args_os().skip(1);
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return Ok(None);
            }
            Some("--rounds") => {
                rounds = args
                    .next()
                    .and_then(|n| n.into_string().ok())
                    .and_then(|n| n.parse().ok())
                    .filter(|n| (1..=250).contains(n))
                    .ok_or_else(|| io::Error::other(USAGE))?;
            }
            Some("--temp-parent") => {
                parent = PathBuf::from(args.next().ok_or_else(|| io::Error::other(USAGE))?);
            }
            _ => return Err(io::Error::other(USAGE).into()),
        }
    }
    Ok(Some(Options { rounds, parent }))
}

struct Scratch(PathBuf);

impl Scratch {
    fn create(parent: &Path) -> Result<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let dir = parent
            .canonicalize()?
            .join(format!("mw-player-checkpoint-{}-{stamp}", process::id()));
        // create_dir 独占取得目录。已有同名目录时退出，不打开或删除它。
        fs::create_dir(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("清理临时目录失败 {}: {error}", self.0.display());
        }
    }
}

fn run(
    dir: &Path,
    fixture: &Fixture,
    backend: Backend,
    active: u64,
    rounds: u64,
) -> Result<Vec<Sample>> {
    let blocks = Registry::new();
    let mut world = DirStore::create(dir, &blocks, WorldMeta::default())?;
    let registered = fixture.states(REGISTERED, 1);
    checkpoint(&mut world, backend, &fixture.items, &registered)?;
    let warmup = fixture.states(active, 2);
    checkpoint(&mut world, backend, &fixture.items, &warmup)?;
    let mut previous_db = DbFootprint::read(dir, backend)?;
    let mut samples = Vec::new();
    for revision in 3..=rounds + 2 {
        let dirty = fixture.states(active, revision);
        let io_before = ProcessIo::read();
        let start = Instant::now();
        checkpoint(&mut world, backend, &fixture.items, &dirty)?;
        let ack_us = start.elapsed().as_micros();
        let io_delta = ProcessIo::read().delta(io_before);
        let db = DbFootprint::read(dir, backend)?;
        let index_bytes = world
            .read_state(INDEX_DOMAIN)?
            .ok_or_else(|| io::Error::other("缺少玩家索引"))?
            .len();
        let generation = world
            .generation()
            .ok_or_else(|| io::Error::other("缺少世界代"))?;
        samples.push(Sample {
            generation,
            ack_us,
            index_bytes,
            backend_delta_bytes: db.delta(previous_db),
            io_delta,
        });
        previous_db = db;
    }
    let generation = world.generation();
    drop(world);
    let mut reopened = DirStore::open_readonly(dir, &blocks)?;
    if reopened.generation() != generation {
        return Err(io::Error::other("重开后没有读到最后一代").into());
    }
    verify(&mut reopened, backend, fixture, active, rounds + 2)?;
    if backend == Backend::Files {
        let by_generation = file_shards(&dir.join("players"))?;
        for sample in &mut samples {
            let &(count, bytes) = by_generation
                .get(&sample.generation)
                .ok_or_else(|| io::Error::other("缺少采样代的玩家分片"))?;
            if count != active {
                return Err(io::Error::other("采样代的玩家分片数不符").into());
            }
            sample.backend_delta_bytes = i128::from(bytes);
        }
    }
    Ok(samples)
}

fn main() -> Result<()> {
    let Some(options) = options()? else {
        return Ok(());
    };
    let scratch = Scratch::create(&options.parent)?;
    let fixture = Fixture::new()?;
    eprintln!(
        "scope=storage_only os={} arch={} debug_assertions={} rounds={} directory={}",
        env::consts::OS,
        env::consts::ARCH,
        cfg!(debug_assertions),
        options.rounds,
        scratch.0.display()
    );
    metrics::header();
    for active in [1, 32, 128] {
        let files = scratch.0.join(format!("files-{active}"));
        let database = scratch.0.join(format!("database-{active}"));
        let file_samples = run(&files, &fixture, Backend::Files, active, options.rounds)?;
        let db_samples = run(
            &database,
            &fixture,
            Backend::Database,
            active,
            options.rounds,
        )?;
        metrics::report(active, Backend::Files, &file_samples, &file_samples);
        metrics::report(active, Backend::Database, &db_samples, &file_samples);
        fs::remove_dir_all(files)?;
        fs::remove_dir_all(database)?;
    }
    Ok(())
}
