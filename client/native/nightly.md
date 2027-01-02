# Windows x64 滚动版的渲染组件

对应 #7751、#7630 与[决策 0020](../../docs/decisions/0020-render-host.md)。原生 Windows x64 滚动客户端可以随包携带基础管线。仍由玩家在「设置 → 画面」选择「本机」并重启。普通启动、组件缺失或驱动不满足时保留原后端与兼容入口。单独服务端、其他平台、交叉编译以及正式版不调用下面的步骤。滚动包里没有二进制 Pass 样例。

以下是供维护者接入滚动任务的调用约定。从游戏仓库根目录执行。任一步失败就停止当次打包，不能带着缺件上传。构建机与打包机都要检出同一次游戏提交，用同一个 `MW_BUILD`（UTC 日期、连字符、提交号前八位）和 `MW_RUN_ID`（本次工作流的数字运行编号）。重试同一次任务时运行编号不变。

## 编译机

使用支持 SHA-256 的 Git、PowerShell 7.3 以上、仓库指定的 Rust、MSVC x64 和 Windows SDK、CMake 3.28 以上、Ninja、Python 3.11 以上、Node 20 以上及 npm。把 `VULKAN_SDK` 指向已核对署名的 1.4.350.0 目录，包含 `Bin/slangc.exe`、头文件、导入库、SPIRV-Tools 静态库（C 运行时用静态链接）与其头文件，以及 `Source/SPIRV-Reflect` 源码。需能运行 `dumpbin`。首次按锁取依赖。可用 `FRAME_WORK` 指向工作树之外的缓存目录，默认使用运行器的临时目录。构建不要求显卡。

在 `tools/nightly/build/action.yml` 的原生 `windows-x64-client` 任务中，沿用已有客户端编译、时间线录制功能、符号拆分和冒烟检查。将本次客户端复制到 `bin` 后、上传编译产物前调用。

```powershell
git submodule update --init -- client/native/renderer
pwsh -NoProfile -File ./client/native/build.ps1 -NightlyClient ./bin/mw-game.exe -Jobs 4
```

- 不要跟随远端分支。首次检出会核对 `renderer.lock` 与子模块指针。源码和缓存齐全后可另加 `-SkipDeps`。滚动构建不接受独立源码覆盖、调试配置、样例或 GPU 走查选项。
- 脚本读取原有的 `client/target/release/mw-game.exe`，如设置了 `CARGO_TARGET_DIR` 则按该目录定位。它检查输入客户端内容和内嵌的构建标记，不重新编译客户端。渲染 DLL 静态链接编译器运行库，检查宿主入口和动态依赖。玩家无需安装 SDK。
- 输出 `bin/mw-native.zip`，和 `bin/mw-game.exe` 一起上传。保留完整 ZIP，防止传输丢失隐藏目录。中间包里没有第二份客户端、符号、工具链、源码或依赖缓存。目标 ZIP 已存在时拒绝覆盖。

滚动任务用 `tools/nightly/vulkan_sdk.sh` 备齐这个目录：各组件按 1.4.350.0 标签从开源仓库取源码或官方发布包，不运行带授权页的 SDK 安装器，结果缓存复用。换版本时同时核对脚本里的提交号与下面的署名。

## 打包机

只需 Git 和 Python 3.11 以上。无需检出渲染器。保留下载的 `bin-windows-x64-client` 目录结构。给 Windows 滚动打包步骤显式传入本次组件路径，仅对原生 Windows 滚动客户端启用以下两处调用。

```bash
# 在 tools/release/package.sh 的 Windows 分支复制程序、BUILD.txt 和许可清单后，7z 压缩前
python -B client/native/nightly.py install "$(dirname "$EXE")/mw-native.zip" "$d"

# 用现有 7z 参数创建归档后、上传前
python -B client/native/nightly.py verify "$d.zip"
```

脚本核对同一份提交、运行编号、构建标记、锁文件、宿主接口和客户端摘要，并核对宿主 DLL 内嵌的四个计划摘要及各自的视图层数和诊断模式。只取四份基础图、图引用的着色器、渲染库、回执和许可附件。目录必须干净，不能复用旧的 `native` 或 `licenses/renderer`。最终归档仍保留已有程序、资源和 `第三方许可证.txt`，增加这些文件。

```text
native/
    mw_native.dll
    build.json
    default.ir.json  single.ir.json  stereo.ir.json  inspect.ir.json
    .studio/renderer/<内容摘要>.spv
licenses/renderer/
    renderer-license.md
    third-party.txt
```

[项目书面授权](renderer-license.md)与组件开源声明分开保存。第三方组件版本及版权归属来源于 #7630 回复 8293838430、锁定头文件和 SDK。更新版本时先核对源文件与署名，更新游戏致谢名单，再用 `python -B tools/gen_licenses.py THIRD_PARTY_LICENSES.txt` 生成开源清单。游戏的致谢页直接读取这两份资料。

## 本地复核

先在根目录运行 `python -B -m unittest discover -s tools -p test_native_nightly.py`。以下命令仅用于独立复现编译机输入。滚动任务使用自己已经编好的客户端。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$env:MW_BUILD = "$(Get-Date -AsUTC -Format yyyyMMdd)-$((git rev-parse HEAD).Substring(0,8))"
$env:MW_RUN_ID = '7751001'
$env:CARGO_PROFILE_RELEASE_DEBUG = 'line-tables-only'
$env:CARGO_PROFILE_RELEASE_STRIP = 'none'
Push-Location client
try { cargo build --release --locked -p mw-desktop --features trace } finally { Pop-Location }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { './client/target' }
New-Item -ItemType Directory bin
Copy-Item "$target/release/mw-game.exe" bin
```

在同一环境继续执行上面的构建与打包命令。打包时 `BUILD.txt` 的首行应为 `build <MW_BUILD> commit <完整游戏提交号>`。后续组件的版本记录会保留。用不同任务的程序替换、截断着色器、删掉许可或夹带样例，验包应拒绝。实机试玩和缺库回退的操作见[本机构建与验证](README.md)。