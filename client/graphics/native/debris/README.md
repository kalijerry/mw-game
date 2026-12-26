# 装饰碎块的独立 GPU 适配

对应 #4612、#4613。只在开发机显式构建。游戏与独立服的常规构建均不查找这套 SDK。库拥有单独的计算设备和场景，接收局部几何，结果只供画面使用。调试输出会列出计算设备名，多显卡机器上应记录它和实际绘制设备。

## 预览构建

使用 Windows x64 的 C++17 开发环境、动态运行库、CMake 3.22 以上及支持 Vulkan 1.2 计算的驱动。使用受信来源的 5.9.1 开发包，核对根目录 `manifest.json` 的 `candidate` 为 `89cc79bd14f1e1fe8383c3ef4e688fe4ce28cb34`。该包的 SDK 压缩文件 SHA-256 为 `78893598f7ed0a50236b7fe9417c439604c0d9d23ea2ab662efa39e4144e828b`。解压到仓库外，保留 `include`、`lib/cmake`、`bin` 和随附许可。原生构建使用开发包导出的目标与编译宏。

以下从仓库根目录使用 x64 开发终端，按本机路径调整第一行。选用多配置生成器，仅使用 Release 配置。

```powershell
$env:CMAKE_PREFIX_PATH = 'D:\sdk\debris'
cmake -S client/graphics/native/debris -B target/debris -G "Visual Studio 17 2022" -A x64
cmake --build target/debris --config Release
Copy-Item "$env:CMAKE_PREFIX_PATH\bin\*.dll" target/debris/Release/
& .\target\debris\Release\debris_smoke.exe
$LASTEXITCODE
```

仅在本地测试目录放置配套运行库，勿提交或随游戏打包。客户端加载目标为同目录 `mw_debris.dll`。试跑从创建独立场景开始，让两个方块落地，交替调换输入顺序，撤掉地面，清空后复用编号，再传重复编号确认拒绝。释放后再跑一轮。退出码 0 表示两轮通过，1 表示无法创建场景，2 表示演算结果或错误处理不符。该试跑不能代替 #4615 的整帧测量与双端验收。

## 接口约定

- `debris.h` 声明 C ABI。进程中同一时间只持有一个场景，创建时容量 1 至 10,000。所有调用由同一线程串行执行。销毁后才能卸载动态库。
- 每批传入相对同一本地原点的活动碎块和最多 32,768 个轴对齐地形盒。单位为格、秒和弧度。碎块以非零编号标识，半边长保持不变，四元数按 xyzw 排列。新编号读取初始姿态和速度，旧编号保留场景内的接触和睡眠状态。上一批存在、这一批消失的编号会被移除。重设原点前须先清空或销毁旧场景。
- 步长大于零且不超过 0.05 秒，分成最多 6 个小步。每步同步等待结果。仅在返回 1 时按原顺序使用整批输出。返回 0 时放弃整批输出并释放场景，从输入副本回退到普通碎块。所有数组由宿主持有，数量非零时须指向足量、对齐且互不重叠的内存。

## 无显卡时核对接口

在 Linux 开发机将 `MW_DEBRIS_SDK` 指向上述解压目录的绝对路径，运行 `python3 -B tools/ci/local.py --base origin/main`。改到 `client/graphics/tests/debris_sdk.rs` 时会用本机 C++17 编译器和该目录的头文件检查两份源文件的语法。未指定目录时跳过这项可选检查。通过语法检查仍需在目标开发机链接并试跑。
