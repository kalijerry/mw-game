#Requires -Version 7.3
# 单次启动，不写全局环境、玩家设置或游戏默认后端。
param(
    [ValidateRange(0,5)][int]$Quality = 3,
    [switch]$NoRayQuery,
    [switch]$SuperResolution,
    [ValidateRange(34,100)][int]$SuperPercent = 67,
    [switch]$FrameGeneration,
    [switch]$Hdr,
    [switch]$Stereo,
    [switch]$Mask,
    [switch]$NoDenoise,
    [switch]$NoTaa,
    [ValidateRange(50,100)][int]$Scale = 100,
    [ValidateRange(0.125,8)][double]$Exposure = 1,
    [ValidateRange(0,22)][int]$ViewMode = 0,
    [string[]]$Look,
    [switch]$Base,
    [switch]$Pure,
    [switch]$Developer,
    [switch]$Telemetry,
    [switch]$Counters,
    [switch]$Validation,
    [switch]$Agent,
    [string]$ControlPipe,
    [string]$Snapshot,
    [string]$Scene,
    [ValidateRange(0,24)][double]$Hours,
    [ValidateRange(0,48)][double]$Until,
    [ValidateSet('clear','wet','rain','thunder')][string]$Weather,
    [ValidateRange(1,10000)][int]$Frames = 1,
    [ValidateRange(5,240)][int]$Fps = 60,
    [ValidateRange(-720,720)][double]$Turn = 0,
    [ValidateRange(-180,180)][double]$Tilt = 0,
    [ValidatePattern('^-?\d+(?:\.\d+)?,-?\d+(?:\.\d+)?,-?\d+(?:\.\d+)?$')][string]$Travel,
    [string]$Sequence,
    [ValidatePattern('^[1-9][0-9]*x[1-9][0-9]*$')][string]$Size = '1600x900',
    [ValidateRange(0,10000)][int]$Warmup = 20,
    [switch]$Wait
)
$ErrorActionPreference = 'Stop'
if ($Sequence -and $Snapshot) { throw '截图和序列各自选择一个输出路径' }
if ($Sequence -and $Frames -lt 2) { throw '导出连续帧需要指定 -Frames 2 或更高值' }
if ($Sequence) {
    $seq = [IO.Path]::GetFullPath($Sequence)
    if (Test-Path -LiteralPath $seq) { throw "序列需要新目录 $seq" }
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($seq))
    $Snapshot = Join-Path $seq ('{0:D5}.png' -f ($Frames - 1))
}
if (-not ($Scene -or $Snapshot) -and ($Frames -gt 1 -or $Weather -or
    $PSBoundParameters.ContainsKey('Hours') -or $PSBoundParameters.ContainsKey('Until') -or $Turn -or $Travel -or $Tilt)) {
    throw '离屏镜头参数需要 -Scene、-Sequence 或 -Snapshot'
}
$client = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$target = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) } else { "$client/target" }
$work = Join-Path $target 'mw-native'
$kind = if ($Pure) { 'lighting' } else { 'advanced' }
if (-not $Pure -and -not (Test-Path -LiteralPath "$work/advanced/release/mw-game.exe")) { $kind = 'lighting' }
$package = "$work/$kind/release"
if (-not (Test-Path -LiteralPath "$package/native/mw_native.dll")) {
    throw "缺少 $package，请先运行 build.ps1 -Advanced 或指定 -ReconstructionSdk 构建"
}
$start = [Diagnostics.ProcessStartInfo]::new("$package/mw-game.exe")
$start.WorkingDirectory = $client
$start.UseShellExecute = $false
$start.ArgumentList.Add('--backend=native')
if ($Agent) { $start.ArgumentList.Add('--agent') }

function Set-LightingOption([string]$Name, [bool]$Enabled) {
    $start.Environment["MW_NATIVE_$Name"] = if ($Enabled) { '1' } else { '0' }
}
Set-LightingOption 'SR' $SuperResolution
Set-LightingOption 'FG' $FrameGeneration
Set-LightingOption 'RAYQUERY' (-not $NoRayQuery)
Set-LightingOption 'HDR' $Hdr
Set-LightingOption 'STEREO' $Stereo
Set-LightingOption 'DENOISE' (-not $NoDenoise)
Set-LightingOption 'TAA' (-not $NoTaa)
Set-LightingOption 'DEV' $Developer
Set-LightingOption 'COUNTERS' $Counters
Set-LightingOption 'VALIDATE' $Validation
$start.Environment['MW_NATIVE_PACK'] = if ($Base) { 'base' } else { 'advanced' }
$start.Environment['MW_NATIVE_QUALITY'] = "$Quality"
$start.Environment['MW_NATIVE_MASK'] = if ($Mask) { 'lens' } else { '' }
$start.Environment['MW_NATIVE_SR_PERCENT'] = "$SuperPercent"
$start.Environment['MW_NATIVE_SCALE'] = "$Scale"
$start.Environment['MW_NATIVE_DEBUG'] = "$ViewMode"
$start.Environment['MW_NATIVE_EXPOSURE'] = $Exposure.ToString([Globalization.CultureInfo]::InvariantCulture)
$start.Environment['MW_NATIVE_PIPE'] = $ControlPipe
if ($Look) {
    $values = @{}
    foreach ($key in ($Look -split ',')) {
        if ($key -notmatch '^([A-Za-z]+)=([0-9]+(?:\.[0-9]+)?)$') { throw "参数格式需要 name=数值，收到 $key" }
        $val = [double]::Parse($Matches[2], [Globalization.CultureInfo]::InvariantCulture)
        if ($val -gt 2) { throw "美术参数需要在 0 和 2 之间" }
        $values[$Matches[1]] = $val
    }
    $start.Environment['MW_NATIVE_LOOK'] = ($values | ConvertTo-Json -Compress)
}
if (-not ($Scene -or $Snapshot)) {
    # 只预选偏好，实际启用程序仍要求在光影页确认。
    $preview = @{ exposure = [math]::Round($Exposure * 8) / 8 }
    if (-not $Base) {
        if ($Look) { foreach ($item in $values.GetEnumerator()) { $preview[$item.Key] = [math]::Round($item.Value, 2) } }
        $preview += @{ quality = $Quality; ray = -not $NoRayQuery; hdr = [bool]$Hdr; debug = $ViewMode
            sr = [bool]$SuperResolution; percent = $SuperPercent; fg = [bool]$FrameGeneration
            denoise = -not $NoDenoise; taa = -not $NoTaa }
    }
    $start.Environment['MW_NATIVE_PREVIEW'] = ($preview | ConvertTo-Json -Compress)
}
if (($SuperResolution -or $FrameGeneration) -and ($kind -eq 'lighting' -or $Base -or $Mask)) {
    Write-Warning '本次构建或遮罩配置将关闭外部超分与插帧'
}
if ($FrameGeneration -and ($Stereo -or $Scene -or $Snapshot)) {
    Write-Warning '插帧只在单目实体窗口中生效'
}
$stamp = (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + '-' + [guid]::NewGuid().ToString('N').Substring(0,6)
$folder = Join-Path $work "runs/$stamp"
if ($Telemetry -or $Counters -or $Scene -or $Snapshot) {
    [void][IO.Directory]::CreateDirectory($folder)
    Write-Host "本次输出 $folder"
}
if ($Telemetry -or $Counters) {
    $start.Environment['MW_NATIVE_DETAIL'] = "$folder/detail.jsonl"
    $start.Environment['MW_NATIVE_METRICS'] = "$folder/host.csv"
}
if ($Scene) {
    $scenes = Get-Content -Raw -LiteralPath "$PSScriptRoot/scenes.json" | ConvertFrom-Json -AsHashtable
    if (-not $scenes.Contains($Scene)) { throw "可用机位 $($scenes.Keys -join ', ')" }
    $preset = $scenes[$Scene]
    $dir = "$work/vistas/$($preset.vista)"
    if (-not (Test-Path -LiteralPath "$dir/world.txt")) { throw "缺少景观 $dir，生成方法见 advanced.md" }
    $start.Environment['MW_VISTA'] = $dir
    foreach ($setting in $preset.env.GetEnumerator()) { $start.Environment[$setting.Key] = $setting.Value }
    if (-not $Snapshot) { $Snapshot = "$folder/$Scene.png" }
}
if ($Snapshot) {
    $file = [IO.Path]::GetFullPath($Snapshot)
    if (Test-Path -LiteralPath $file) { throw "截图路径已存在 $file" }
    if ($Sequence) { $start.Environment['MW_NATIVE_SEQUENCE'] = $seq }
    else { [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file)) }
    $culture = [Globalization.CultureInfo]::InvariantCulture
    if ($Weather) { $start.Environment['MW_WEATHER'] = $Weather.ToLowerInvariant() }
    if ($PSBoundParameters.ContainsKey('Hours')) { $start.Environment['MW_HOURS'] = $Hours.ToString($culture) }
    if ($PSBoundParameters.ContainsKey('Until')) { $start.Environment['MW_NATIVE_END_HOURS'] = $Until.ToString($culture) }
    $start.Environment['MW_NATIVE_TURN'] = $Turn.ToString($culture)
    $start.Environment['MW_NATIVE_TILT'] = $Tilt.ToString($culture)
    if ($Travel) { $start.Environment['MW_NATIVE_TRAVEL'] = $Travel }
    $start.Environment['MW_NATIVE_STEPS'] = "$Frames"
    $start.Environment['MW_NATIVE_FPS'] = "$Fps"
    $start.Environment['MW_SAVE_DIR'] = "$folder/temporary"
    $start.Environment['MW_NATIVE_SIZE'] = $Size
    $start.Environment['MW_NATIVE_WARMUP'] = "$Warmup"
    $start.ArgumentList.Add('--snapshot')
    $start.ArgumentList.Add($file)
}
$process = [Diagnostics.Process]::Start($start)
Write-Host "本机进程 $($process.Id) · $package"
if ($Wait -or $Snapshot) {
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw "本机客户端退出码 $($process.ExitCode)" }
    if ($Snapshot) { Get-Item -LiteralPath $file }
}
