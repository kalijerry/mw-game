#Requires -Version 7.3
# 在独立进程运行，开发环境只对本次编译生效。
param(
    [Parameter(Mandatory)][string]$RendererRoot,
    [ValidateSet('debug','release')][string]$Profile = 'release',
    [switch]$WithSample,
    [switch]$SkipDeps,
    [switch]$Verify,
    [ValidateRange(1,128)][int]$Jobs = 6
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (-not $IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') { throw '只支持 Windows x64' }
$engine = (Resolve-Path -LiteralPath $RendererRoot).Path
$pin = (Get-Content -LiteralPath "$PSScriptRoot/renderer.lock" -Raw).Trim()
if ((git -C $engine rev-parse HEAD) -ne $pin -or (git -C $engine status --porcelain)) {
    throw "请使用渲染库的独立干净工作树，版本 $pin"
}
. "$engine/tools/env.ps1"
$env:FRAME_WORK = $workspace
$opts = @($engine, '--profile', $Profile, '--jobs', $Jobs)
if ($WithSample) { $opts += '--sample' }
if ($SkipDeps) { $opts += '--skip-deps' }
if ($Verify) { $opts += '--verify' }
python -B "$PSScriptRoot/build.py" @opts
