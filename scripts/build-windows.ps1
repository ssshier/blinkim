[CmdletBinding()]
param(
    [string[]] $CargoConfig = @()
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$cargoOptions = @()
foreach ($config in $CargoConfig) {
    $cargoOptions += @('--config', $config)
}
$previousRustFlags = $env:RUSTFLAGS
$previousEncodedRustFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location $root
try {
    $iscc = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($iscc) {
        $isccPath = $iscc.Source
    } else {
        $isccPath = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'
        if (-not (Test-Path -LiteralPath $isccPath)) {
            throw 'Inno Setup 6 is required. Install it or put ISCC.exe on PATH.'
        }
    }

    $metadataJson = & cargo @cargoOptions metadata --locked --format-version 1 --no-deps
    if ($LASTEXITCODE -ne 0) { throw 'Could not read Cargo metadata.' }
    $metadata = $metadataJson | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object { $_.name -eq 'blink' }).version
    if (-not $version) { throw 'Could not determine the blink version.' }

    & cargo @cargoOptions run --locked -p xtask -- gen-windows-icons
    if ($LASTEXITCODE -ne 0) { throw 'Could not generate Windows icons.' }

    $target = 'x86_64-pc-windows-msvc'
    # Avoid requiring a separate Visual C++ runtime installation on the target PC.
    if ($previousEncodedRustFlags) {
        $separator = [char]0x1f
        $env:CARGO_ENCODED_RUSTFLAGS = $previousEncodedRustFlags + $separator + '-C' + $separator + 'target-feature=+crt-static'
    } else {
        $env:RUSTFLAGS = "$previousRustFlags -C target-feature=+crt-static".Trim()
    }
    & cargo @cargoOptions build --locked --release -p blink --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Could not build BlinkIM.' }

    $executable = Join-Path $metadata.target_directory "$target\release\blink.exe"
    if (-not (Test-Path -LiteralPath $executable)) { throw "Executable not found: $executable" }
    $output = Join-Path $root 'dist'
    New-Item -ItemType Directory -Force -Path $output | Out-Null
    & $isccPath "/DAppVersion=$version" "/DAppExe=$executable" "/DOutputDir=$output" (Join-Path $PSScriptRoot 'windows-installer.iss')
    if ($LASTEXITCODE -ne 0) { throw 'Could not build the Windows installer.' }

    Write-Host "Built $(Join-Path $output "BlinkIM-$version-windows-x86_64-setup.exe")"
} finally {
    $env:RUSTFLAGS = $previousRustFlags
    $env:CARGO_ENCODED_RUSTFLAGS = $previousEncodedRustFlags
    Pop-Location
}
