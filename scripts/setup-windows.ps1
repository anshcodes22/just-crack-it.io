param(
  [switch]$Run,
  [switch]$Build
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $RepoRoot

Write-Host "==> OpenCluely V2 Windows Setup" -ForegroundColor Cyan

function Require-Command($Name, $Hint) {
  if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
    Write-Error "Missing '$Name'. $Hint"
  }
}

Require-Command "node" "Install Node.js 22+ from https://nodejs.org/"
Require-Command "npm" "Install Node.js 22+ (includes npm) from https://nodejs.org/"
Require-Command "cargo" "Install Rust (stable-x86_64-pc-windows-msvc) from https://rustup.rs/"

if (-not $env:LIBCLANG_PATH) {
  $defaultLlvm = "C:\Program Files\LLVM\bin"
  if (Test-Path (Join-Path $defaultLlvm "libclang.dll")) {
    $env:LIBCLANG_PATH = $defaultLlvm
    Write-Host "Using LIBCLANG_PATH=$defaultLlvm"
  } else {
    Write-Warning "LIBCLANG_PATH is not set and '$defaultLlvm\libclang.dll' was not found. Install LLVM if whisper-rs fails bindgen."
  }
}

Write-Host "==> Installing npm dependencies..."
npm install

Write-Host "==> Running frontend checks & tests..."
npm run check
npm test

Write-Host "==> Running Rust unit tests..."
cargo test --manifest-path src-tauri/Cargo.toml --lib

if ($Build) {
  Write-Host "==> Building Windows NSIS installer..."
  npm run tauri:build:win
} elseif ($Run) {
  Write-Host "==> Launching OpenCluely V2 (Windows dev mode)..."
  npm run tauri:dev:win
} else {
  Write-Host ""
  Write-Host "Windows setup complete! Run:" -ForegroundColor Green
  Write-Host "  npm run tauri:dev:win     # Launch desktop app in dev mode"
  Write-Host "  npm run tauri:build:win   # Build Windows NSIS setup .exe"
}
