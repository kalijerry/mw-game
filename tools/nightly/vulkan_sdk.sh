#!/usr/bin/env bash
# 仅供原生 Windows x64 滚动版。参数为目标目录，末级须是 SDK 版本号。
# 按同一版本标签从各组件的开源仓库取源码，备齐编译可选渲染库所需的那一部分（client/native/nightly.md）。
# 不运行带交互授权页的安装器，各组件按自带的开源许可使用。本脚本内容变化即重建缓存。
set -euo pipefail
dest="${1:?缺少目标目录}"
[[ "${dest##*/}" == 1.4.350.0 ]] || { echo "目标目录须以 1.4.350.0 结尾" >&2; exit 1; }
mkdir -p "$dest"
dest="$(cygpath -am "$dest")"
work="$(mktemp -d "$(cygpath -u "$RUNNER_TEMP")/vulkan.XXXXXXXX")"
cd "$work"
root="$(cygpath -am .)"

fetch() { # 目录 仓库 标签 提交
    gh repo clone "$2" "$1" -- -q --depth 1 --branch "$3" -c core.autocrlf=false -c advice.detachedHead=false
    [[ "$(git -C "$1" rev-parse HEAD)" == "$4" ]] || { echo "$2 的标签 $3 指向了别的提交" >&2; exit 1; }
}
sdk=vulkan-sdk-1.4.350.0
fetch headers KhronosGroup/Vulkan-Headers "$sdk" 8864cdc896bbc2a9b6eb36b3218fc9ef57908d77
fetch loader KhronosGroup/Vulkan-Loader "$sdk" a9e72c66d5cb79911eb9a9063bf4016dd0a3a123
fetch reflect KhronosGroup/SPIRV-Reflect "$sdk" c90b7b781cdcff63cf1b409ffc7ca0a714e0425e
fetch tools KhronosGroup/SPIRV-Tools "$sdk" 0539c81f69a3daeb706fd3477dca61435b475156
fetch spirv KhronosGroup/SPIRV-Headers "$sdk" ad9184e76a66b1001c29db9b0a3e87f646c64de0
fetch utility KhronosGroup/Vulkan-Utility-Libraries "$sdk" a96bd4933c6adfc21329d15e9999791a0153bbf3
fetch vma GPUOpen-LibrariesAndSDKs/VulkanMemoryAllocator v3.3.0 1d8f600fd424278486eade7ed3e877c99f0846b1

# 头文件与导入库。玩家机器上的加载器由显卡驱动提供，这里编出的动态库不进包。
cmake -S headers -B headers-build -DCMAKE_INSTALL_PREFIX="$dest" -DCMAKE_INSTALL_INCLUDEDIR=Include
cmake --install headers-build
cmake -S loader -B loader-build -A x64 -DCMAKE_PREFIX_PATH="$dest" -DBUILD_TESTS=OFF
cmake --build loader-build --config Release --parallel 4
mkdir -p "$dest/Lib" "$dest/Bin" "$dest/Include/vma" "$dest/Source/SPIRV-Reflect"
cp "$(find loader-build -name vulkan-1.lib -print -quit)" "$dest/Lib/"
cp -r utility/include/vulkan/. "$dest/Include/vulkan/"
cp vma/include/vk_mem_alloc.h "$dest/Include/vma/"
cp -r reflect/spirv_reflect.c reflect/spirv_reflect.h reflect/include reflect/LICENSE "$dest/Source/SPIRV-Reflect/"

# 渲染库静态链接校验库和 C 运行时，这里须用同一种运行时编。
cmake -S tools -B tools-build -A x64 -DSPIRV-Headers_SOURCE_DIR="$root/spirv" -DSPIRV_SKIP_TESTS=ON \
    -DCMAKE_POLICY_DEFAULT_CMP0091=NEW -DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded
cmake --build tools-build --config Release --target spirv-val --parallel 4
cp "$(find tools-build -name spirv-val.exe -print -quit)" "$dest/Bin/"
cp "$(find tools-build -name SPIRV-Tools.lib -print -quit)" "$dest/Lib/"
cp -r tools/include/spirv-tools "$dest/Include/"

# 着色器编译器用官方发布的压缩包，核对摘要。
name=slang-2026.8.1-windows-x86_64.zip
gh release download -R shader-slang/slang v2026.8.1 -p "$name"
unset GH_TOKEN
printf '%s  %s\n' 4cd6a06278b05433b09dfac3d733426e1e704967ca8529fc9e44f06deb5fcdd7 "$name" | sha256sum --check -
7z x -y -oslang "$name" > /dev/null
cp -r slang/bin/. "$dest/Bin/"
"$dest/Bin/slangc.exe" -version
