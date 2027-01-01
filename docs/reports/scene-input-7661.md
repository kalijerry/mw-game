# 桌面场景交付验证记录

关联 #7661、#7630。以 `293d43a17` 的独立检出为基线。改后版本由同一提交加本次变更编译，内置版本号相同。见[接口和回放说明](../guides/scene-input.md)。

## 画面与可操作性

Windows x86_64，桌面默认图形路径，独立显卡，Vulkan，基础画质，调试构建。两个版本均使用临时目录和自建世界。未接入候选渲染库。

- 种子 2026、正午、水平和垂直视距 3 和 2，`--snapshot` 输出 1600×1000。两版 PNG 逐字节相同，SHA-256 均为 `e26d3b59b49331b6b89cc865e72a55d9a99ddecc9905a4b6932954d485f0eefc`。
- `--frame-bench` 固定机位与输入轨迹，960×600，视距 2，每轮 24 帧，1 轮。在静止、转头、行走、背包、调试面板和区块重传共 7 组场景中取第 0、12、23 帧。21 对 PNG 逐字节相同。该工具走离屏绘制，桌面提交另行检查。
- `--bench --mode desktop` 使用真实窗口。按改前、改后、改后、改前的顺序各启动一次，每次新建和热重开各 2 局。请求 960×600，实际绘制 1440×900。全部 16 局通过，目标区块 65，上传峰值 47，穿地事件 0。两版重开后各 4 次均读回预期改动。

下表把每版本每场景 4 次原始时间排序，取居中两项平均，单位毫秒。样本少，运行时有其他编译和测试任务。用于记录本机行为，不能据此推断发布版性能升降。

| 场景 | 改前可操作 | 改后可操作 | 改前视距就绪 | 改后视距就绪 |
| --- | ---: | ---: | ---: | ---: |
| 新建 | 7241.36 | 6751.58 | 7269.71 | 6781.38 |
| 热重开 | 6634.20 | 5625.35 | 6660.40 | 5655.92 |

桌面基准同时验证操作探针产生的更新。探针在两次绘制间推进游戏时也要提交资源，随后以新的绘制回执判断就绪。仅靠收到网格或统计区块总数不足以证明画面已就绪。

## 采集与回放

录制单独进行，不计入上表。用独立脚本按每个顶点的前三个位置分量和三角形索引检查几何变化，检查索引范围、加载代次、灯表和最终清单，再显式传入清单运行独立读取器。两次录制都通过。流式任务的完成顺序影响帧数和批次数，重新采集时应核对该份录制的清单。

| 录制 | 画面 | 资源批次 | 网格交付 | 几何变化 | 仅属性等变化 | 原始网格字节 | 结束驻留 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 无窗口自建世界 | 97 | 109 | 85 | 59 | 26 | 3948496 | 47 |
| 桌面默认后端新建世界 | 81 | 93 | 82 | 53 | 29 | 3785464 | 47 |

两份输入都有 7320 个颜色槽和 6299 张非空材质图。原生后端上传等大颜色数组时会临时缩放尺寸不同的整幅图，保留原图和槽号。录制默认关闭，正常提交将网格移入清单，无需逐帧复制全量场景。为恢复保留的常驻 CPU 网格与贴图会占用内存。

无头走查通过游戏的 `FrameInput` 提交移动、鼠标转向、拆除和放置，在 `[0,76,-132]` 拆除、在 `[0,77,-129]` 放置。主动拒收一次后应用完整快照，再次读取录制。桌面录制的 81 帧都对本帧目标集合给出上传完成和已绘制或剔除的回执，最后驻留 47 个区块。只在运行首局前给出新的录制文件名，重开时同名文件不会被覆盖。

## 复现与检查

在仓库根目录执行结构、命名和本地筛选。Windows 的整工作区格式命令超过进程参数长度上限，按每组 6 个包分别执行相同的格式检查，覆盖客户端 30 个包。集成测试沿用本地脚本选择的包、目标及编译选项。

```sh
python3 -B tools/check_structure.py
python3 -B tools/check_names.py
python3 -B tools/ci/local.py --base 293d43a17
cd client
cargo build --locked -p mw-desktop --bin mw-game
cargo clippy --locked --all-targets --no-deps -p mw-scene -p mw-graphics -p mw-metal -p mw-play -p mw-desktop -- -D warnings
cargo test --locked -p mw-scene
cargo test --locked -p mw-metal --lib
cargo test --locked -p mw-desktop --lib render_host
cargo run --locked -p mw-scene --example scene_replay -- ../fixtures/scene-input-v1/chunk.jsonl ../fixtures/scene-input-v1/chunk.expected.json
```

在 `client` 下按[无头采集命令](../guides/scene-input.md#自行采集)另跑一次显式走查。对照时两版使用相同设置，运行前指定独立的 `MW_SAVE_DIR`，每次写入新输出路径。下列命令中的 `mw-game` 指各自的测试程序。

```sh
MW_PACK_SIZE=16 MW_SEED=2026 MW_VIEW=3,2 MW_HOURS=12 mw-game --snapshot scene.png
MW_PACK_SIZE=16 MW_BENCH_RADIUS=2 MW_BENCH_SIZE=960,600 MW_BENCH_FRAMES=24 MW_BENCH_ROUNDS=1 mw-game --frame-bench samples
MW_PACK_SIZE=16 mw-game --bench --mode desktop --runs 2 --threads 4 --seed 2026 --radius 2 --radius-v 2 --resolution 960x600 --cache warm --timeout-secs 100 --out run.json --md run.md
```

- 场景包 313 项、原生包的本机单元测试 24 项、桌面宿主常规测试 3 项及显式走查 1 项通过。覆盖同键重载、跨世界、迟到和跳批、无几何变化的光照更新、附着空间移动、128 个合成实例、历史失效及录制拒绝错误输入。
- 结构和命名检查、相关包的严格静态检查通过。另以 `aarch64-apple-darwin` 目标交叉检查原生包与桌面宿主，通过 `cargo check` 和 `cargo clippy --locked -p mw-metal -p mw-desktop --no-deps --all-targets --target aarch64-apple-darwin -- -D warnings`。
- 本地筛选的联机大船测试 `live_large_ship` 在默认调试配置下请求超时。在改前独立检出中复现于同一艘船归集步骤。另对船队、载具、空间存储和联机包开启编译优化后，归集通过，随后在 `network/tests/live_large_ship.rs:265` 比较驾驶端方块与初始集合时失败。`cargo tree -p mw-network` 不含本次变更的客户端包。没有修改联机代码、测试预期或超时阈值。
- 额外的 `python3 -B -m unittest discover -s tools` 在本机有失败。另在基线抽查 31 项工具测试，复现了原有素材数量断言、保留文件名顺序、临时提交和脚本环境问题。

## 未覆盖与限制

- 两版原始 Windows 调试程序执行离屏截图时均遇到主线程栈溢出。图像与桌面对照使用只将栈保留大小调到 16 MiB 的程序副本，仓库构建设置未改。
- 未在原生设备上实际呈现 Metal 画面。原生路径当前仅采样颜色，能力回执明确声明限制。
- 走查在游戏输入层注入键鼠动作。尚无物理键鼠、发布版长时间高速穿区、大量真实实体和实际设备丢失后的性能结论。世界代次、传送及实例批量交付有自动测试，真实设备恢复只模拟了拒收后重发。未清空操作系统文件缓存。
