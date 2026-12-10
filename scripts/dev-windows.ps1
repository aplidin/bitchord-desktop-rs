<#
.SYNOPSIS
  Helper script to install dependencies, run dev mode, or build Windows installers (.exe / .msi)
  for BitChord Desktop (Rust + Tauri 2).

.EXAMPLE
  .\scripts\dev-windows.ps1 -Mode dev
  .\scripts\dev-windows.ps1 -Mode build
#>
param(
    [ValidateSet("dev", "build", "test")]
    [string]$Mode = "dev"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $RepoRoot

try {
    if (-not (Test-Path "ui\node_modules")) {
        Write-Host "[BitChord] Installing frontend dependencies..." -ForegroundColor Cyan
        Push-Location "ui"
        npm install
        Pop-Location
    }

    switch ($Mode) {
        "test" {
            Write-Host "[BitChord] Running Rust unit tests..." -ForegroundColor Cyan
            cargo test -p bitchord-core -p bitchord-windows
            Write-Host "[BitChord] Building frontend TypeScript bundle..." -ForegroundColor Cyan
            Push-Location "ui"
            npm run build
            Pop-Location
        }
        "dev" {
            Write-Host "[BitChord] Launching BitChord Desktop (Tauri 2 dev mode)..." -ForegroundColor Cyan
            cargo tauri dev
        }
        "build" {
            Write-Host "[BitChord] Building native Windows installers (.exe NSIS + .msi)..." -ForegroundColor Cyan
            cargo tauri build
            Write-Host "[BitChord] Installers generated in target\release\bundle\" -ForegroundColor Green
        }
    }
} finally {
    Pop-Location
}
