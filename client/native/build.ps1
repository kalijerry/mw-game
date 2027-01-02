#Requires -Version 7.3
# 在独立进程运行，开发环境只对本次编译生效。
param(
    [string]$RendererRoot,
    [string]$NightlyClient,
    [ValidateSet('debug','release')][string]$Profile = 'release',
    [switch]$WithSample,
    [switch]$Advanced,
    [string]$ReconstructionSdk,
    [switch]$SkipDeps,
    [switch]$Verify,
    [ValidateRange(1,128)][int]$Jobs = 6
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $bin = Join-Path $HOME '.cargo/bin'
    if (Test-Path -LiteralPath (Join-Path $bin 'cargo.exe')) { $env:Path = "$bin;$env:Path" }
}
if (-not $IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') { throw '只支持 Windows x64' }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot '../target' }
if ($NightlyClient) {
    if ($ReconstructionSdk -or $Advanced -or $RendererRoot -or $WithSample -or $Verify -or $Profile -ne 'release' -or $env:MW_WIN_CROSS -eq '1') {
        throw '滚动客户端只支持原生 Windows x64、锁定子模块和 Release 基础包'
    }
    $NightlyClient = (Resolve-Path -LiteralPath $NightlyClient).Path
    if ($env:RUNNER_TEMP -and -not $env:FRAME_WORK) {
        $env:FRAME_WORK = Join-Path $env:RUNNER_TEMP 'mw-native-deps'
    }
}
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
if ($NightlyClient) { $opts += @('--nightly-client', $NightlyClient) }
if ($ReconstructionSdk) {
    $opts += @('--sdk', (Resolve-Path -LiteralPath $ReconstructionSdk).Path)
    $Advanced = $true
}
if ($Advanced) { $opts += '--advanced' }
if ($WithSample) { $opts += '--sample' }
if ($SkipDeps) { $opts += '--skip-deps' }
if ($Verify) { $opts += '--verify' }
python -B "$PSScriptRoot/build.py" @opts
