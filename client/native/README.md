# 可选本机渲染

对应 #7719、#7738 与 #7766，基于 #7661 的场景交付。默认保持原后端。当前目标是 Windows x64 桌面和同设备离屏回放。正常使用为单目，显式开启双目测试时可在普通显示器上并排检查。头显跟踪、畸变校正、运行时合成和玩家导入另行交付。

基础图实测见[本机渲染走查记录](validation.md)。可选高级构建另见[开发与走查](advanced.md)及[效果、画质与检查视图](effects.md)。高级构建支持离屏对照、开发模式下的参数调整和着色器热重载。

## 本机运行

需要可用的 Vulkan 1.4 设备及驱动，双目还需至少两视图的多视图绘制。构建使用 PowerShell 7.3 以上、仓库指定的 Rust 工具链、MSVC x64、CMake、Ninja、Python 3.11 以上、Node、npm 和带 `slangc` 的 Vulkan SDK。常规客户端无需初始化子模块。可选构建默认使用 `client/native/renderer`，只在首次缺失时按游戏仓库中的固定提交初始化。也可提前在游戏根目录运行 `git submodule update --init -- client/native/renderer`。以下在 `client` 执行，示例假设使用默认目标目录。

```powershell
pwsh -NoProfile -File .\native\build.ps1 -Verify
$renderer = (Resolve-Path .\native\renderer).Path
$exe = (Resolve-Path .\target\mw-native\base\release\mw-game.exe).Path
& $exe --backend=native
```

- [renderer.lock](renderer.lock) 记录同一版本的两个提交号。游戏和子模块均使用 SHA-256。原始库保留 SHA-1 历史和原签名。镜像转换后提交号变化，保留历史关系、作者、时间、提交说明和各版文件。更新时逐提交核对文件路径、权限和内容，连同子模块指针一起更新锁。构建记录实际提交 `renderer` 和对应关系 `renderer_revisions`。
- 在本地单独检出原库或镜像时，可传 `-RendererRoot <路径>` 指向锁定的干净工作树。未保存的修改或错误版本会中止构建。先保留自己的改动，再按游戏提交更新子模块。不要用 `--remote` 跟随最新分支。
- 如已设置 `CARGO_TARGET_DIR`，用该目录替换 `target`。子模块依赖缓存默认在 `target/mw-native/work`，设置 `FRAME_WORK` 可复用独立工作区。首次运行按外部库的锁文件准备依赖。子模块、库依赖、TypeScript 和 Cargo 缓存就绪后可传 `-SkipDeps`，跳过初始化和取库，并禁止编译器安装与 Cargo 联网。设置 `VULKAN_SDK` 指向本机 SDK，验证时要能加载校验层。可选 `-Profile debug`、`-Jobs 8`。
- 构建会离线编译并验证 TypeScript 图、Slang 程序，编译本机宿主和客户端，输出 `build.json` 记录工具版本、两端修订、依赖锁和实际用到的文件摘要。保留运行目录结构，包括 `native/.studio/renderer`。运行游戏无需编译器。以上命令生成本机运行目录。原生 Windows x64 滚动版另用[配套组件打包入口](nightly.md)，其他平台和独立服务端不附带该组件。项目单独授权和发布署名要求见[决策 0020](../../docs/decisions/0020-render-host.md)。
- 控制台和设置显示实际设备。窗口模式缺库、缺默认图或初始化失败会自动使用原后端。用 `--backend=auto` 忽略偏好，用 `--compat` 启动兼容模式。要永久切换，在画面设置选择后重启。显式离屏验收遇错会失败，避免把回退误计为通过。
- 默认包采用原分辨率的前向光栅，复用场景网格、深度和直接光阴影，支持昼夜、雾、天气着色、半透明、手持物、实体和界面。近处最多 32 盏局部灯。按块近似透明排序。保留画质偏好，不执行旧后端的时域效果、超分、帧生成或专用的弯曲与水体遮挡效果。无需硬件光追。
- `-WithSample` 在独立的 `sample` 目录构建可信调色样例。只在启动该版本且 `MW_NATIVE_SAMPLE=1` 时尝试。样例缺失或验证失败会保留默认图。重启取消变量即可关闭。宿主只加载应用旁固定目录内的组件，默认图和样例清单的摘要在构建时固定，原生模块须信任其来源。玩家材质目录不能指定可执行模块或控制端口。

## 按可见分块绘制

```powershell
$env:MW_NATIVE_STEREO = '1'
$env:MW_NATIVE_IPD_MM = '64'
$env:MW_NATIVE_MASK = 'lens'
& $exe --backend=native --snapshot .\pair.png
& $exe --backend=native
```

每眼宽度取窗口宽度除以视图数向下取整。眼间距范围 0 到 90 毫米，默认 64。两眼共享一份世界和时钟，各有独立姿态、四边视锥和深度层。上例使用错开的椭圆模拟镜片。取消 `MW_NATIVE_MASK` 可对照全可见，取消 `MW_NATIVE_STEREO` 恢复单目。菜单和指针按每眼的安全区域往返映射。

1. 通过 [MwConfig](src/host.h) 在打开或调整尺寸时传入每眼一字节每像素的行优先遮罩，先左后右，非零可见，空数组表示全可见。宿主按 16×16 分块，生成左右眼连续的可见索引和边缘位图，常驻 GPU。
2. [可见性阶段](pack/World.slang)按两眼视锥并集剔除，生成绘制参数和间接派发参数。[分块光照](pack/Sky.slang)每个有效项派发一个 32 线程工作组，构造灯光位集和天空角点。超过一行时跨行派发，末尾不足一行的组在读取索引前退出。两眼全空时光照派发量为零。
3. 天空只画有效块，部分可见的块逐像素判定。隐藏区域保留近端深度，遮挡后续几何。手持物和 UI 单独检查遮罩。几何绘制仍按实例走多视图，阴影只画一次。遮罩节省的是屏幕空间工作，不能按分块减少比例推算整帧加速。

## 提交与测量

- 游戏线程只在 `mw_render_v1` 调用期间借出数组，所有跨度为字节数。宿主单线程使用 `MW_OPEN / MW_UPLOAD / MW_SUBMIT / MW_POLL / MW_RESIZE / MW_PIXELS / MW_CLOSE`，核对接口版本、结构大小、设备句柄、场景代次和连续批次。未画面时可仅上送增量。调用返回前完成对借用内存的复制，调用方即可复用。
- 场景清单负责完整快照、修订和卸载。区块及重复零件使用常驻池，姿态、灯、手和界面按需更新。每帧视图块 384 字节含时间、天气、雾、投影和相对变换。双目不复制区块网格。三份在途槽按完成信号回收，槽满仅等对应槽。设备重建后从快照恢复。普通绘制不读回像素，截图由调用方按 `capture` 领取。
- `-Verify` 运行 [接口](tests/verify.py)、[双目与遮罩](tests/masks.py)、[材质](tests/surface.py)、[样例](tests/sample.py) 和无窗口键鼠走查。另用实机从标题设置启用，选同一存档进世界，检查拆建、背包、缩放、最小化恢复，重启切回。显式开启 `MW_NATIVE_VALIDATE=1` 可检查 API 用法，`MW_NATIVE_COUNTERS=1` 可核对异步完成的每眼工作组数。计时前关闭二者。
- 不透明区块默认从近到远提交，`MW_NATIVE_SORT=0` 改回坐标序做对照。透明层的间接绘制条数单独按透明区块数取档（起步 1024）。
- 用 `MW_NATIVE_METRICS` 指向一个新 CSV 路径。当前提交看 `world,frame,serial`，已完成的计时和组数看 `gpu_world,gpu_frame,gpu_serial`。同一回执可能出现在多行。`left_tiles,right_tiles` 为本帧有效块，`left_groups,right_groups` 仅在开启计数后有效。缩放时要按对应帧比较。设备字节数取分配器采样值，不含系统与驱动全部开销。
- 在真实游戏中把 `MW_SCENE_CAPTURE` 设为新的本机 JSONL 路径，走动、转头、拆建后正常退出，清除该变量。录制含场景内容，仅使用自建可分享的世界，注意文件大小。下例用同一录制逐帧核对代次、帧和尺寸。基准在独立临时存档中运行。结果目录必须不存在。

```powershell
& $exe --backend=native --scene-replay .\walk.jsonl --snapshot .\end.png
python -B native/tests/measure.py --exe $exe --tape .\walk.jsonl --out .\target\measure01 --turns 1440 --desktop 3 --inspect
```

默认 6 遍去掉首遍。`--inspect` 另外运行带计数器的三个场景，按完成序号核对每眼分块和各阶段时间，不计入基准。异步回放统计 CPU 提交，同步回放逐帧等回执以对齐 GPU 时间。桥接项合计打包、实例、界面和上传，`submit_ms` 已含上传、取图、图执行和排队等待，不能相加。静止转头的静态几何字节数逐帧断言为零。可传 `--reference` 指向同录制的第二阶段独立验收目录，核对摘要和帧序列。独立包的着色工作及计时区间有差别。桌面基准的输入时间从一帧开始计到呈现调用返回，不含显示器等待。

## 本机遥测和配置

两条通道独立关闭或开启。用 `--agent` 开启游戏探针。另设 `MW_NATIVE_PIPE` 为仅本次使用的本机通道名才开启渲染器控制。示例在第一个终端启动，进入世界后在另一个终端、相同目录下设置相同的 `$renderer` 路径并执行检查。

```powershell
$env:MW_PROBE_DIR = "$PWD\target\native-probe"
$env:MW_NATIVE_PIPE = 'mw-local-test'
$env:MW_NATIVE_COUNTERS = '1'
& $exe --backend=native --agent
```

```powershell
python -B "$renderer/tools/control.py" mw-local-test status
python -B "$renderer/tools/control.py" mw-local-test subscribe --interval-ms 100 --count 5
python -B native/tests/control_check.py $renderer mw-local-test .\target\native-probe --counters --sample 0
```

`status.bus.world` 对应游戏探针的 `native.world`，`sample.frame` 对应 `native.frame`，`sample.presentation` 对应 `native.serial`。用返回的 `epoch` 发 `style`，跨代次请求会被拒绝。检查脚本会短暂改变色调，再恢复原值，并检查重复、无效、过期代次、禁用操作、慢读和重连。游戏仍负责模拟时钟与视图，控制通道不写存档。
