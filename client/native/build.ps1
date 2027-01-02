#Requires -Version 7.3
# 在独立进程运行，开发环境只对本次编译生效。
param(
    [string]$RendererRoot,
    [ValidateSet('debug','release')][string]$Profile = 'release',
    [switch]$WithSample,
    [switch]$SkipDeps,
    [switch]$Verify,
    [ValidateRange(1,128)][int]$Jobs = 6
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (-not $IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') { throw '只支持 Windows x64' }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot '../target' }
if (-not $RendererRoot) {
    $RendererRoot = Join-Path $PSScriptRoot 'renderer'
    if (-not $env:FRAME_WORK) {
        $env:FRAME_WORK = [IO.Path]::GetFullPath((Join-Path $target 'mw-native/work'))
    }
}
$check = @($RendererRoot)
if ($SkipDeps) { $check += '--offline' }
# 加载渲染库自己的开发环境前先检查来源及修订。
python -B "$PSScriptRoot/renderer_source.py" @check
$engine = (Resolve-Path -LiteralPath $RendererRoot).Path
. "$engine/tools/env.ps1"
$env:FRAME_WORK = $workspace
$opts = @($engine, '--profile', $Profile, '--jobs', $Jobs)
if ($WithSample) { $opts += '--sample' }
if ($SkipDeps) { $opts += '--skip-deps' }
if ($Verify) { $opts += '--verify' }
python -B "$PSScriptRoot/build.py" @opts
