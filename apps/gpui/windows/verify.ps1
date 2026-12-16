# Run directly in a Windows desktop session. No credentials or device required.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Executable).Path
$vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
$dumpbin = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Select-Object -First 1
if (!$dumpbin) { throw 'Visual Studio x64 tools are required.' }
$imports = & $dumpbin /dependents $exe
if ($LASTEXITCODE -ne 0) { throw 'dumpbin failed' }
if (($imports -join [Environment]::NewLine) -match '(?im)^\s*(icuuc|d3dcompiler_47|WebView2Loader)\.dll\s*$') {
    throw 'The native application still loads a disallowed external runtime.'
}
$stage = Join-Path ([IO.Path]::GetTempPath()) ("SIPUTAR-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $stage | Out-Null
$copy = Join-Path $stage 'SIPUTAR.exe'
Copy-Item -LiteralPath $exe -Destination $copy
$priorDx = $env:SIPUTAR_TEST_DXGI2
$priorDw = $env:SIPUTAR_TEST_DIRECTWRITE4
try {
    foreach ($legacy in @($false, $true)) {
        $env:SIPUTAR_TEST_DXGI2 = if ($legacy) { '1' } else { '0' }
        $env:SIPUTAR_TEST_DIRECTWRITE4 = $env:SIPUTAR_TEST_DXGI2
        $output = & $copy --smoke-test 2>&1 | ForEach-Object { $_.ToString() }
        $exitCode = $LASTEXITCODE
        $output | Write-Host
        if ($exitCode -ne 0) { throw "Smoke test failed: $exitCode" }
        $expected = @(
            'Measured a system UI glyph',
            'Created and reloaded a weekly schedule',
            'Scheduled playback opened mini-player with main closed',
            'Schedule smoke passed'
        )
        if ($legacy) {
            $expected += @('Using DXGI Factory 2', 'Using DirectWrite 4 system fonts')
        } else {
            $expected += 'Using DXGI Factory 6'
        }
        foreach ($message in $expected) {
            if ($output -notcontains $message) { throw "Missing verification: $message" }
        }
        if (!($output -match '^Verified decoded signal: \d+ samples$')) { throw 'No decoded audio signal.' }
    }
    if ($env:GITHUB_STEP_SUMMARY) {
        'Verified both graphics paths, weekly schedule persistence, and a decoded signal through the in-memory mixer. Speaker output and real Windows 10 hardware remain manual checks.' |
            Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY
    }
} finally {
    $env:SIPUTAR_TEST_DXGI2 = $priorDx
    $env:SIPUTAR_TEST_DIRECTWRITE4 = $priorDw
    Remove-Item -LiteralPath $copy -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $stage -ErrorAction SilentlyContinue
}

