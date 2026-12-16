# Run from any directory inside a Windows session with Rustup, MSVC and WiX 3.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$manifest = (Resolve-Path "$PSScriptRoot/../Cargo.toml").Path
$toolchain = '+1.100.1-x86_64-pc-windows-msvc'
$target = 'x86_64-pc-windows-msvc'
$previous = $env:CARGO_TARGET_DIR
$env:CARGO_TARGET_DIR = Join-Path (Split-Path $manifest -Parent) 'target'
try {
    & cargo $toolchain fmt --manifest-path $manifest --check
    if ($LASTEXITCODE -ne 0) { throw 'Formatting check failed.' }
    & cargo $toolchain clippy --manifest-path $manifest --all-targets --locked -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Clippy check failed.' }
    & cargo $toolchain test --manifest-path $manifest --locked
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
    & cargo $toolchain build --manifest-path $manifest --release --locked --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
    $exe = Join-Path $env:CARGO_TARGET_DIR "$target/release/siputar-desktop.exe"
    & "$PSScriptRoot/verify.ps1" -Executable $exe
    & "$PSScriptRoot/package.ps1" -Executable $exe
    Write-Host "Verified local candidate staged in $env:CARGO_TARGET_DIR/candidate"
} finally {
    $env:CARGO_TARGET_DIR = $previous
}

