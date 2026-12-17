# Build locally or run the isolated GitHub-hosted install rehearsal.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Executable, [switch]$TestInstaller)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Executable).Path
$app = Split-Path $PSScriptRoot -Parent
$repo = (Resolve-Path "$app/../..").Path
$stage = Join-Path $app 'target/candidate'
$work = Join-Path $app 'target/msi'
# Keep the portable download and installed app alongside the same upstream notices.
$kitNotices = [ordered]@{
    'LICENSE-GPUI-KIT.txt' = Join-Path $app 'LICENSE-GPUI-KIT'
    'LICENSE-LUCIDE.txt' = Join-Path $app 'LICENSE-LUCIDE'
    'LICENSE-TABLER.txt' = Join-Path $app 'LICENSE-TABLER'
}
foreach ($name in $kitNotices.Keys) {
    if (!(Test-Path -LiteralPath $kitNotices[$name] -PathType Leaf)) { throw "Required notice not found: $name" }
}
New-Item -ItemType Directory -Force -Path $stage,$work | Out-Null
if (Get-ChildItem -LiteralPath $stage -Force) {
    throw "Use an empty staging directory to prevent stale artifacts: $stage"
}
$bin = if ($env:WIX) { Join-Path $env:WIX 'bin' } else { Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'WiX Toolset v3.14\bin' }
$candle = Join-Path $bin 'candle.exe'
$light = Join-Path $bin 'light.exe'
if (!(Test-Path -LiteralPath $candle) -or !(Test-Path -LiteralPath $light)) { throw 'WiX Toolset 3.14 is required.' }

function Build-Msi([string]$Version,[string]$Target) {
    $obj = Join-Path $work "$Version.wixobj"
    & $candle -nologo -arch x64 "-dVersion=$Version" "-dExecutable=$exe" "-dIconPath=$repo\src-tauri\icons\icon.ico" "-dLicensePath=$repo\LICENSE" "-dGpuiLicensePath=$app\LICENSE-GPUI" "-dReadMePath=$app\README.md" `
        "-dGpuiKitLicensePath=$($kitNotices['LICENSE-GPUI-KIT.txt'])" "-dLucideLicensePath=$($kitNotices['LICENSE-LUCIDE.txt'])" "-dTablerLicensePath=$($kitNotices['LICENSE-TABLER.txt'])" `
        -out $obj "$PSScriptRoot\siputar.wxs"
    if ($LASTEXITCODE -ne 0) { throw "WiX compile failed ($LASTEXITCODE)" }
    & $light -nologo -spdb -out $Target $obj
    if ($LASTEXITCODE -ne 0) { throw "WiX link failed ($LASTEXITCODE)" }
}
function Invoke-Msi([string]$Operation,[string]$Path,[string]$Name) {
    $log = Join-Path $work "$Name.log"
    $proc = Start-Process 'msiexec.exe' -ArgumentList @($Operation,('"{0}"' -f $Path),'/qn','/norestart','/l*v',('"{0}"' -f $log)) -Wait -PassThru
    if ($proc.ExitCode -ne 0) {
        Get-Content -LiteralPath $log -Tail 45 | Write-Host
        throw "Installer failed: $Name ($($proc.ExitCode))"
    }
}

# Pre-release MSI versions must remain lower than 0.9.0.
$msi = Join-Path $stage 'SIPUTAR-Native-0.9.0-rc.1-x64.msi'
Build-Msi '0.8.9001' $msi
if ($TestInstaller) {
    if ($env:GITHUB_ACTIONS -ne 'true' -or $env:SIPUTAR_RUNNER -ne 'github-hosted') {
        throw 'The installation rehearsal is for a disposable GitHub-hosted Windows runner only.'
    }
    $folder = Join-Path $env:LOCALAPPDATA 'SIPUTAR Native'
    $installed = Join-Path $folder 'SIPUTAR.exe'
    $profile = Join-Path $env:APPDATA 'com.disperpusip.siputar.gpui'
    $legacy = Join-Path $env:APPDATA 'com.disperpusip.siputar'
    $older = Join-Path $work 'previous-candidate.msi'
    if ((Test-Path $folder) -or (Test-Path $profile) -or (Test-Path $legacy)) { throw 'Refusing to test against an existing user profile.' }
    Build-Msi '0.8.9000' $older
    Invoke-Msi '/i' $older 'install'
    if (!(Test-Path $installed)) { throw 'Installed binary not found.' }
    foreach ($path in $profile,$legacy) {
        New-Item -ItemType Directory -Path $path | Out-Null
        '{"config":{"settings":{},"schedules":[],"paused":true}}' | Set-Content -LiteralPath "$path\app-config.json" -NoNewline
    }
    $before = (Get-FileHash "$profile\app-config.json").Hash
    Invoke-Msi '/i' $msi 'upgrade'
    if ((Get-FileHash $installed).Hash -ne (Get-FileHash $exe).Hash) { throw 'Installed binary differs from the release build.' }
    if ((Get-ItemPropertyValue -Path 'HKCU:\Software\SIPUTAR\Native' -Name 'Version') -ne '0.8.9001') { throw 'Upgrade not applied.' }
    foreach ($name in $kitNotices.Keys) {
        $installedNotice = Join-Path $folder $name
        if ((Get-FileHash -LiteralPath $installedNotice).Hash -ne (Get-FileHash -LiteralPath $kitNotices[$name]).Hash) {
            throw "Installed notice does not match its source: $name"
        }
    }
    & $installed --smoke-test
    if ($LASTEXITCODE -ne 0) { throw 'Installed smoke check failed.' }
    Invoke-Msi '/x' $msi 'uninstall'
    if (Test-Path $installed) { throw 'Uninstall left the app binary behind.' }
    foreach ($name in $kitNotices.Keys) {
        if (Test-Path -LiteralPath (Join-Path $folder $name)) { throw "Uninstall left a packaged notice behind: $name" }
    }
    foreach ($path in $profile,$legacy) {
        if ((Get-FileHash "$path\app-config.json").Hash -ne $before) { throw "Profile changed: $path" }
    }
    'Passed per-user installation, synthetic upgrade and removal; both native and old profile fixtures survived.' | Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY
}
Copy-Item -LiteralPath $exe -Destination "$stage\SIPUTAR.exe"
Copy-Item -LiteralPath "$app\README.md","$repo\LICENSE","$app\LICENSE-GPUI" -Destination $stage
foreach ($name in $kitNotices.Keys) {
    Copy-Item -LiteralPath $kitNotices[$name] -Destination (Join-Path $stage $name)
}
if ($env:GITHUB_SHA) { $env:GITHUB_SHA | Set-Content -LiteralPath "$stage\commit.txt" }
Get-ChildItem -LiteralPath $stage -File | Sort-Object Name | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $_.Name
} | Set-Content -LiteralPath "$work\SHA256SUMS.txt" -Encoding ascii
Copy-Item -LiteralPath "$work\SHA256SUMS.txt" -Destination $stage
