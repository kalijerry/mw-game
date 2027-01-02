# 高级光影开发与走查

对应 #7766。可选本机后端的开发构建，使用项目自有景观。默认后端和滚动版内容保持原有选择。玩家操作见[光影包制作指南](author.md)。源码中的参数、效果、限制和检查视图见[光影效果表](effects.md)。

## 构建与启动

在仓库根目录的 PowerShell 7.3 以上环境执行。需要[基础构建环境](README.md)。纯着色器包独立运行，只有编译时需要脚本和着色器工具。

```powershell
pwsh -NoProfile -File client/native/build.ps1 -Advanced
pwsh -NoProfile -File client/native/launch.ps1 -Pure -Quality 3 -Telemetry
```

- `-Advanced` 编译轻量包和四张高级图，放在 `client/target/mw-native/lighting/release`。`-Pure` 指定这个目录。`-Base` 在所选构建里使用轻量图。原有无选项构建仍输出到 `base/release`。
- 启用可选重建时，把本地开发包检出到 `client/target/mw-native/sdk`。锁定修订、运行库和许可摘要见 [reconstruction/build.py](reconstruction/build.py)。用下面的命令生成 `advanced/release`。它含前述八张图及八张带外部步骤的变体。启动脚本优先使用此目录。构建后保留 `native` 整个目录及其隐藏子目录，文件清单见 `build.json`。
- `CARGO_TARGET_DIR` 可替换默认的 `client/target`。依赖就绪后可附加 `-SkipDeps`。`-RendererRoot` 支持锁定的独立原始库。已有子模块工作树保留原状。若本地仍在旧版，保存改动并确认子模块干净后，在游戏仓库根目录运行 `git submodule update --init -- client/native/renderer`。
- 窗口模式在「设置 → 光影 → 光影包」管理导入、授权和撤销。启动参数只预选设置，含程序的功能需要玩家点击启用。离屏制作入口使用构建时固定摘要的模块。

```powershell
pwsh -NoProfile -File client/native/build.ps1 -ReconstructionSdk client/target/mw-native/sdk
pwsh -NoProfile -File client/native/launch.ps1 -Quality 4 -SuperResolution -FrameGeneration -Hdr -Developer -Telemetry
```

| 参数 | 条件及结果 |
| --- | --- |
| `-Quality 0..5` | 土豆、低、中、高、超高、影视，默认高。影视最多三次间接散射。各档保留输出尺寸与超分比例。2 起申请 RayQuery。`-NoRayQuery` 跳过设备查询请求和加速结构。硬件不满足时使用光栅图。 |
| `-Scale 50..100` | 离屏制作时使用的内置着色分辨率百分比，保留输出分辨率。默认 100。自定义遮罩按原生分辨率渲染。 |
| `-SuperResolution`、`-SuperPercent 34..100` | 无遮罩时按输出尺寸每轴乘输入百分比后四舍五入，默认 67%，逐眼独立重建。覆盖 `-Scale`，跳过内置 TAA 和二次锐化。 |
| `-FrameGeneration` | 需要单目实体窗口、同一适配器的 D3D12 共享能力和运行库支持，可独立启用。暂停、首帧、切镜头和无场景时只呈现真实帧。 |
| `-Hdr` | 窗口优先请求线性扩展色域，表面不支持时回到 SDR。离屏可用浮点目标，普通 PNG 是显示用的转换结果。 |
| `-Stereo`、`-Mask` | 普通屏幕左右并排，`-Size` 表示总尺寸。带孔遮罩停用外部超分和插帧。双目不依赖头显。 |
| `-NoDenoise`、`-NoTaa` | 分别关光照滤波和内置时域抗锯齿。外部超分需要自己的抖动和历史。 |
| `-Exposure 0.125..8`、`-Look`、`-ViewMode` | 按次设定曝光、效果强度与检查视图。单参数可写 `-Look shafts=1.1`，多个参数用逗号连接。 |

实际路径从 `--status` 或逐帧明细中的 `query`、`sr`、`fg`、`fg_active`、`hdr` 和尺寸判断。模块缺失、校验失败或能力不足时，初始化按可用组合重试，最终可回到纯图。终端保留失败原因。兼容设备仍可单独用超分。驱动或进程在运行中崩溃时须重启，上次异常退出后窗口启动先回到轻量光影。

## 开发窗口与热重载

先用 `-Developer -Telemetry` 启动，在另一个终端执行。一个构建目录同时只开一个接受调试请求的窗口。`-Pure` 对应的工具参数为 `--native client/target/mw-native/lighting/release/native`。

```powershell
python -B client/native/dev.py --status
python -B client/native/dev.py --tune --debug 13 --look shafts=1.35 --look fogDensity=0.82
python -B client/native/dev.py --tune --debug 0 --look fogDensity=default
python -B client/native/dev.py --tune --defaults --quality 3 --denoise 1 --taa 1 --exposure 1
python -B client/native/dev.py --inspect client/target/mw-native/frame-01.json
python -B client/native/dev.py --watch
```

1. `--tune` 只发参数。`--defaults` 清除全部美术覆盖，`name=default` 只撤销一项。画质、曝光、查询、TAA、降噪和检查视图各自独立。改动生效后递增 `revision` 并丢弃旧历史。
2. 开始监听后改 [look.ts](pack/advanced/look.ts) 的 `shafts` 或 [Volume.slang](pack/advanced/Volume.slang) 的前向散射。保存后自动识别当前图，离线编译并核对反射信息，窗口继续画上一版。用 `--auto` 只发布一次。`--pack` 可指向工程副本，`--renderer` 指向锁定的编译工具。
3. 热换保留原有资源布局、预算、外部步骤与绑定。支持改算法、档位表和美术默认值。增删端口、修改 ABI、改换 DLL、改变超分、插帧或 HDR 的设备要求需重建或重启。运行期间覆盖的参数优先于更新后的默认值。
4. `--tune --query 0` 切换到光栅图。以 2 档以上请求过硬件能力且 `capable` 为真时可再发 `--tune --query 1`。切回其他变体后需要对应源码也生效时，对当前变体执行 `--auto`。`--status` 读回实际变体、配置与最后完成帧。
5. 回执中的 `replace_ms` 计候选准备、等待与替换，`before_bytes`、`overlap_bytes`、`after_bytes` 是设备分配器的三个快照。语法错误、超预算、接口差异或摘要失败保留上一版。遇超时先确认窗口在绘制、目标目录正确，再用 `--status --wait 10` 核实。监听器在重新保存后再编译。
6. `--inspect` 保存一帧的图资源、任务与同步记录，目标文件须不存在。原有[配置通道](README.md)可另用 `-ControlPipe` 开启。重载回执只在开发目录交换，玩家运行时不执行作者脚本。

## 固定机位与连续帧

首次生成项目景观。在仓库根目录执行。后续启动只读取景观，临时数据放进单次运行目录。

```powershell
Push-Location client
cargo run --locked --release -p mw-showcase -- --out target/mw-native/vistas --vista all
Pop-Location
pwsh -NoProfile -File client/native/launch.ps1 -Scene canopy -Quality 4 -Telemetry
pwsh -NoProfile -File client/native/launch.ps1 -Scene underwater -Quality 4 -ViewMode 18
pwsh -NoProfile -File client/native/launch.ps1 -Scene rain-woods -Quality 4 -Stereo -Size 2560x720 -ViewMode 22
pwsh -NoProfile -File client/native/launch.ps1 -Scene day-cycle -Hours 6.36 -Until 20.4 -Frames 180 -Fps 30 -Turn 5 -Sequence client/target/mw-native/day-01
pwsh -NoProfile -File client/native/launch.ps1 -Scene underwater -Quality 4 -Travel '0,3.3,0' -Tilt -50 -Frames 120 -Fps 30 -Sequence client/target/mw-native/emerge-01
pwsh -NoProfile -File client/native/launch.ps1 -Scene rain-woods -Stereo -Quality 4 -Size 2560x720 -Travel '1.15,0,-1.3' -Turn -6 -Frames 120 -Fps 30 -Sequence client/target/mw-native/slide-01
python -B client/native/gallery.py --out client/target/mw-native/album-01 --width 1600 --quality 4
```

- [scenes.json](scenes.json) 设置景观、朝向、时间与天气。`-Hours` 覆盖起始小时，`-Until` 指定结束小时，可超过 24 跨日。`-Weather clear|wet|rain|thunder` 分别为晴、雨后、降雨和雷雨。光照时间改变不推进工业模拟。
- `-Turn` 和 `-Tilt` 分别指定整个序列的水平和俯仰转角，单位为度。`-Travel` 以世界格为单位，按 X、Y、Z 三轴给出总位移，Y 正向朝上。眼位与转角线性变化，逐帧检查浸没状态。镜头不会触发新地形加载，请在已加载范围内移动。
- `-Warmup` 默认 20 帧。预热不推进镜头，`-Frames` 默认 1。`-Fps` 指定相邻帧的环境时间差，默认 60。`-Snapshot` 指定末帧路径，`-Sequence` 导出完整序列到新目录。逐帧读回有额外等待，仅用于画面对照。
- 打开相册的 `index.html`，方向键换景，点“对照”后拖分界线或选中滑杆用方向键微调。每张图附上命令和实际生效配置。`--only canopy underwater stereo` 可选子集，`--pure` 选纯包。`--sr` 把树冠机位的内置缩放改为外部超分对照。传 `--ffmpeg` 加本机可执行文件路径可导出静音视频，`--frames` 默认 96。所有片段来自连续渲染的真实帧，单目合集为 `preview.mp4`。水下和双目机位另有“出水”和“横移”按钮。

## 遥测与调优

`-Telemetry` 会打印本次目录。`host.csv` 记录宿主回执，`detail.jsonl` 按真实帧完成顺序记录高级图。重建设备后续写到同目录下带序号的新文件。在第二个终端选择对应文件。

```powershell
$work = "client/target/mw-native"
$last = Get-ChildItem "$work/runs/*/detail.jsonl" | Sort-Object LastWriteTime -Descending | Select-Object -First 1
python -B client/native/profile_lighting.py $last.FullName --last 240 --follow
python -B client/native/profile_lighting.py $last.FullName --revision 0 --skip 32 --top 12 --json
```

- 先按 `revision`、尺寸、机位、可见块和运动方式分组，确认 `missing` 为零。默认排除标题与装载，`--all` 可保留。`--follow` 每秒读新回执。分位数按 P50、P95、P99 展示。`gpu_ms` 为主图时间，`scene_gpu_ms` 单列加速结构。`cpu_ms`、`wait_ms`、节奏等待和呈现时间有重叠。生成帧按呈现回执单列。
- 查看 `steps_ms` 的 P95。`rayQuery` 贵时先缩短远处反射、漫反射半径和太阳样本。`inscatter` 或天空贵时减少雾组、云步数。`spatial` 贵时缩小滤波核。只在另一次运行加 `-Counters` 核对每眼可见像素、太阳与灯光阴影、漫反射、反射与透射、命中、时域像素及工作组。原子计数本身有成本。
- 查 `reset` 定位断历史，检查视图 4、7 看重投影。`builds`、`updates`、`refits`、`tlas_builds` 与 `upload` 分开看，转头时静态几何应零上传。`device_bytes`、`pool_peak`、`as_bytes`、`scratch`、`extension_imports`、`extension_private` 口径不同，不能简单相加。设备预算和估算见[决策补充](../../docs/decisions/0018-lighting-quality.md)。
- 插帧看 `fg_active`、`generated`、`presented`、`fg_result`。`external_submits`、`external_waits` 和 `graph_submits` 是本图累计值。按相邻帧差值核对每次跨队列提交，换图后重新计数。节奏标记仅覆盖渲染阶段，无法据此得出端到端输入延迟。

专门测试时关闭其他图形负载，在相同电源、驱动、视距和窗口条件下使用新输出目录。不要把校验、原子计数和逐帧截图混进基准。

```powershell
$work = "client/target/mw-native"
$exe = "$work/advanced/release/mw-game.exe"
$dll = "$work/advanced/release/native/mw_native.dll"
python -B client/native/tests/lighting_bench.py --exe $exe --vista "$work/vistas/lantern-pond" --out "$work/bench-01" --cases base raster raw filtered
python -B client/native/tests/advanced.py $dll --sr --wide --out "$work/tiles-01"
python -B client/native/tests/reload.py $dll
python -B client/native/tests/presentation.py $dll "$work/present-01.jsonl" --cuts --resize
python -B client/native/tests/fallback.py $dll
```

`--wide` 需要充足显存。窗口探针会创建真实窗口。纯包可运行不带 `--sr` 的分块检查、热重载与内置路径基准。上述命令用于后续集成走查，发行范围与合并前检查仍按仓库约定执行。
