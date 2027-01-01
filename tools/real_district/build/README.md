# 制作 JP 涩谷独立世界

配套 #7568。制图需要 Python 3.11 或更新版本、当前客户端工作区、来源模块 #7577、街道 #7578、建筑 #7579、设施 #7580 和原生示例 #7583。精修阶段还需 #7576 与 #7581。试玩只需要原生客户端和成品世界。

## 两步制作

在仓库根执行。先按 来源模块（#7577）的说明 核实年度包。示例里的 `citygml.zip` 指已取得的本地归档，下载目录可以不同。示例可执行文件路径适用于未覆盖构建目录的环境，Windows 下可加 .exe。

```sh
cargo build --locked --manifest-path client/Cargo.toml -p mw-local-host --example district
python -B -m tools.real_district.build versions draft --archive citygml.zip --bridge client/target/debug/examples/district --design
```

- `draft/base` 是自动底图。不要拿它试玩，重建前会核对文件摘要。
- `draft/work/worlds/jp-shibuya` 是独立的制作副本。将环境变量 `MW_SAVE_DIR` 设成 work 的绝对路径，关闭客户端并确认存档写完后再导出。
- `base.png` 供俯视检查。设施和入口表、原始数据版本与署名、各柱摘要和体素缓存独立存放。
- `--design` 另外生成 `proposal.json` 和 `route.json`。人工配方放在 样板模块（#7581），不会写进自动底图。可省略这一开关只生成带工作副本的底图。

审阅要发布的补丁后执行第二步。未解决的冲突、版本错配、来源校验失败或已有输出都会中止。每次换一个新目录名，避免覆盖工作成果。

```sh
python -B -m tools.real_district.build versions play --archive citygml.zip --bridge client/target/debug/examples/district --previous versions/draft --patch versions/draft/proposal.json
```

成品在 `versions/play/worlds/jp-shibuya`。分发时连同其中的 SOURCE.txt 一起复制，玩家在独立副本中游玩。原生创建入口第一次打开时生成角色状态，不复制制作者角色、背包和进度。发布版本名保存在 `versions/district-current.json`。要切回已留存的成品，运行 `python -B -m tools.real_district.build versions play --select`。此操作更新制作端的指针，玩家旧档不动。

## 从游戏提取手工修改

对底图和制作副本使用同一个闭区间。每次只导出所需街角，坐标依次为两角的 X、Y、Z。下面命令用 UTF-8 重定向保存中间结果。示例中的 bridge 指上面构建的程序路径。

```sh
python -B -m tools.real_district.build.native bridge versions/draft/base -12 62 -36 8 75 -25 > old.json
python -B -m tools.real_district.build.native bridge versions/draft/work/worlds/jp-shibuya -12 62 -36 8 75 -25 > new.json
python -B -m tools.real_district.edits compare old.json new.json --bounds -12 62 -36 8 75 -25 > manual.json
```

手工对比默认按格定位。需要跨年匹配时先给快照附上已核实的对象范围及持久标识，参见 补丁模块（#7576）的说明。无法确定同一栋楼时保留人工复核。导出只支持制作调色板内的方块，遇到其他材质明确报错。审阅 manual.json 后可用它作为第二步的补丁。

## 稳定性和范围

- 冻结版本、原点、地面标高、种子、材质、生成器与输入摘要。范围为 X、Z 各 -250 至 249，Y 为 0 至 383。区块边界余下的 6 格接回平坦预设。选区之外没有继续生成真实街景。
- 工具内并未启用大范围多进程调度。当前窗口共 1,024 个水平区块柱。首次按整个窗口运行，之后若只换精修，直接校验缓存并重写变更柱。上游或生成逻辑改变时重新计算全区几何，再逐柱比较，仅更新变化的原生列。缓存损坏时省略 --previous 重新全量制作。
- 限制只作用于独立制作工具。游戏不安装地图插件、不读取外部几何、不联网取图。目录异常、临时中断或发布验证失败时旧指针仍可用。

## 复验

```sh
python -B -m unittest discover -s tools/real_district/build/tests
cargo test --locked --manifest-path client/Cargo.toml -p mw-local-host --example district
```

核对负坐标、越界柱、缺块、缓存损坏、原生快照、切回旧版和已有目录保护。正式抽查需再用客户端从出生点过街并步行进入三个室内，提交一次方块修改，退出重进后导出并核对该格。

## 离屏验收

在仓库根运行下面的命令，使用支持厂区截图的客户端。输入是已关闭的独立存档目录，最后一个路径必须是新的出图目录。脚本从副本读取，调用客户端内置的 `--snapshot` 和 `MW_CAMPUS`，不打开游戏窗口、不启用控制探针，不接收桌面键鼠输入。

```sh
python -B -m tools.real_district.build.offscreen path/to/mw-game versions/play/worlds/jp-shibuya shots
```

默认依次生成站前、二层窗口、俯视三个机位的正午与午夜 1920 × 1080 图片。可加 `--views crossing --hours 0 --tier medium` 只拍一张。离屏模式仍需要图形设备和可用的显存。它能验证构图、光照和区块加载，不能单独证明玩家能走通或窗口呈现正常。
