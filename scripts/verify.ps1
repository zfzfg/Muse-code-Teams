# Full verification gate (AP-15): typecheck, lint, tests, build,
# format check, clippy and the Rust test suite. Exits non-zero on
# the first failing step.
$ErrorActionPreference = "Continue"
Set-Location (Join-Path $PSScriptRoot "..")

function Invoke-Step([string]$Name, [scriptblock]$Cmd) {
  Write-Host "=== $Name ===" -ForegroundColor Cyan
  & $Cmd
  if ($LASTEXITCODE -ne 0) {
    throw "$Name failed with exit code $LASTEXITCODE"
  }
}

Invoke-Step "pnpm typecheck" { pnpm typecheck }
Invoke-Step "pnpm lint" { pnpm lint }
Invoke-Step "pnpm test" { pnpm test }
Invoke-Step "pnpm build" { pnpm build }
Invoke-Step "cargo fmt --check" { cargo fmt --all --check }
Invoke-Step "cargo clippy" { cargo clippy --workspace --all-targets -- -D warnings }
Invoke-Step "cargo test --workspace" { cargo test --workspace }

Write-Host "All checks passed." -ForegroundColor Green
