# Builds the program, a zip of it (OpenAgus.exe), one under its old name for older versions' updates, and (with NSIS' makensis on the PATH) the installer
# openMapper-<version>-windows-<arch>-setup.exe in target\package (Windows; -Target aarch64-pc-windows-msvc
# for ARM64, the program's icon is built into the .exe by build.rs): the program, the README
# and the tutorial (in docs, where the README links it). The C runtime is linked in
# (.cargo\config.toml): nothing to install.
param([string]$Target = "")
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $Target) { $Target = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" } }
$arch = if ($Target -like "aarch64*") { "arm64" } else { "x64" }
cargo build --release --locked --target $Target
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$out = "target\package"
$program = "target\$Target\release\openmapper.exe"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
function Pack($name, $file) {
    $dir = Join-Path $out $name
    New-Item -ItemType Directory -Force (Join-Path $dir "docs") | Out-Null
    Copy-Item $program (Join-Path $dir $file)
    Copy-Item README.md, LICENSE $dir
    Copy-Item docs\TUTORIAL.md (Join-Path $dir "docs")
    $zip = Join-Path $out "$name.zip"
    Compress-Archive -Path $dir -DestinationPath $zip
    Write-Output $zip
}
Pack "OpenAgus-$version-windows-$arch" "OpenAgus.exe"
# (the versions up to 0.8.1 look for this one to update themselves; started under that name the
# program takes its own, see src\own_name.rs)
$name = "openMapper-$version-windows-$arch"
$dir = Join-Path $out $name
Pack $name "openmapper.exe"
if (Get-Command makensis -ErrorAction SilentlyContinue) {
    $setup = Join-Path $out "$name-setup.exe"
    $env:OPENMAPPER_VERSION = $version
    sh tools/make-installer.sh $dir $setup
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Write-Output $setup
} else {
    Write-Warning "makensis not found: no installer made (install NSIS: choco install nsis)"
}
