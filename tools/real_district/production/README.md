# 批量制作独立街区

每个世界覆盖 500 × 500 米，向东为 +X，向南为 +Z。玩家只需要本地客户端和成品存档。维护者保留制作缓存、独立精修补丁和复核记录。第一批沿用两字母代码和原有来源锁，第二批使用地区代码与地名组合。参见 #7606。

## 从批次到可玩副本

在仓库根目录用 PowerShell 和 Python 3.12 运行。先准备与客户端兼容的原生存档工具，按本机位置修改路径。若设置过构建输出目录，请同步调整 `$bridge`。第一批可直接用 `first.json`。第二批需要先合入各区同名的场景模块和快照清单。

```powershell
py -3.12 -m pip install -r tools/real_district/regions/requirements.txt
cargo build --locked --manifest-path client/Cargo.toml -p mw-local-host --example district
$root = 'F:/districts'
$bridge = 'client/target/debug/examples/district.exe'
$game = 'E:/Game-s/mw-nightly-windows-x64/mw-game.exe'
$batch = 'tools/real_district/production/second.json'
$common = @('--batch', $batch, '--work', "$root/work", '--bridge', $bridge, '--game', $game)
$prod = @('-3.12', '-B', '-m', 'tools.real_district.production')
py -3.12 -B -m tools.real_district.workshop @common --cache "$root/tiles" --sync --jobs 4 --renders 2 --page "$root/review-01.html"
```

只有显式 `--sync` 才会为这一步下载缺失图块。此后去掉它即可离线重复制作。使用新的复核页文件名。制作进程最多 8 个，离屏进程最多 2 个，显存紧张时用 1 个。默认每区拍摄超时 360 秒，通过 `--timeout` 调整。失败的街区会单列错误并让命令返回非零，成功部分保留。

打开复核页，对照自动层、精修层和三个机位的原图。检查镜头穿墙、地标遮挡、缺面、夜间亮度与有限边界。对通过的图片分别勾选，导出清单至 `$root/decisions.json`。每处必须三图均通过。只批准部分时，将后续命令的 `--batch` 参数及其值换为 `--sites` 及已通过的标识列表。

```powershell
py @prod approve @common --decisions "$root/decisions.json" --note '核对日间街面、俯视、夜间灯光和地标外观'
if ($LASTEXITCODE) { throw '复核不完整' }
py @prod pack @common --output "$root/play-01"
```

新目录内的 `index.html` 提供原图、地标取景点、入口抽查位置和来源说明。Windows 下双击 `Play-Districts.cmd`，从单人游戏选择世界。启动器只在子进程中使用独立的 `player` 存档根。其他平台将 `MW_SAVE_DIR` 指向这个绝对路径并启动客户端。请保留原版，试玩会改写玩家副本。重新交付时指定新目录。

## 增量重试与独立精修

- `production sync` 与 `check` 接受 `--batch` 或 `--sites` 和 `--cache`。前者补齐本地缺图，后者离线验证锁与场景的中心和名称。来源可能失效，务必保留原始缓存。不要为让检查通过而直接改摘要。
- `work/<标识>/<制作摘要>/data` 内的 `base` 是自动底图。制作时记录精修修改的方格，逆向恢复并比对底图，再重放 `patch.json` 生成 `world`。留存 `result.json`、`audit.json` 和两份平面预览。任何阶段失败均不发布半成品。
- 已审核的独立补丁可以按 `<标识>.json` 存放在同一个目录。三个命令都追加相同的 `--patches 目录`，此次所选每区均须提供补丁。跨底图版本会拒绝套用。机位和精修设计计数来自场景模块，使用手工改过的补丁时需逐项复查。
- 制作摘要包含来源、制作代码、依赖版本、原生工具与可选补丁。画面还关联存档文件、客户端程序和画质档。修改其中任一项应重新运行流程，并用新页面复核变化的街区。客户端程序之外的资源有变化时请另设工作目录。
- 成功阶段复用前逐文件校验。损坏时先隔离该阶段目录再重跑，旧版不会自动清除。复核清单绑定本版画面，供本地可信团队使用。缺图、校验错误和未批准的街区均会阻止整包交付。
- 除批量入口外可分阶段重试。以下命令只处理一个街区，输出包含阶段路径的逐行记录。

```powershell
py @prod check --sites cn_nantou --cache "$root/tiles"
py @prod build --sites cn_nantou --cache "$root/tiles" --bridge $bridge --work "$root/work"
py @prod shots --sites cn_nantou --bridge $bridge --work "$root/work" --game $game
```

## 增加街区

1. 先用 `freeze` 取图，将检查用的道路、建筑轮廓和水面保存在仓库外。标识使用小写两字母地区代码、下划线和地名。中心按纬度、经度输入，地势比例大于零且不超过 1。下例用已有位置演示，不改原锁。

```powershell
py @prod freeze cn_nantou --name '深圳南头古城' --center 22.54626 113.91601 --gain 0.5 --cache "$root/tiles" --inspect "$root/inspect.json" --output "$root/candidate.json"
```

2. 核对覆盖、比例和缺测。需手工搭建地标时可另取新输出名，以 `--reserve` 指定检查文件中的轮廓编号。生成时复核编号和质心，缺失或偏移会停止。若用 `--elevated`，底图会跳过桥路与轨道，须在精修层补建对应结构。
3. 将核定的锁文件放入 `tools/real_district/districts/<标识>.json`，增加同名 Python 模块和测试。模块声明 `NAME`、`CENTER`，按需提供出生平面坐标 `START`。实现 `polish(world, doors, data)`，通过 `world.paint` 精修。返回 `street`、`above`、`night` 三个五元组与含有效正数计数的 `report`。机位按 X、Y、Z、偏航角、俯仰角排列，正北为零，向上为正。
4. 把标识加入批次 JSON 数组，无需修改公共入口。检查底图原有门洞、净空和从出生点到至少一处门内的离散路线。原生工具会再读回出生点、门口和门内的地板和净空。离屏截图使用独立副本，默认高画质 1920 × 1080，不能替代键鼠实走。
5. 原始图层、补丁、存档和图片保存在制作机。署名和外发注意事项见 [数据说明](../regions/SOURCES.md)。楼高、商铺和地标均有推定成分，不能用于测绘。
