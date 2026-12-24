$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    Copy-Item 'target/release/crosshair-mira.exe' 'Crosshair Mira.exe' -Force
    Get-FileHash 'Crosshair Mira.exe'
} finally {
    Pop-Location
}
