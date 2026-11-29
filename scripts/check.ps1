# Runs the CI checks on Windows, with the window and without it. CI runs the no-window set on Linux.
# Stops at the first failure.
# The shell script (scripts/check.sh) runs the no-window checks on any system.

$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

function Invoke-Step($name, [scriptblock]$command) {
    Write-Host ""
    Write-Host "== $name"
    & $command
    if ($LASTEXITCODE -ne 0) { throw "$name failed" }
}

Invoke-Step "rust: formatting" { cargo fmt --check }
Invoke-Step "rust: clippy" { cargo clippy --all-targets -- -D warnings }
Invoke-Step "rust: tests" { cargo test --all-targets }
Invoke-Step "rust: clippy without the window" { cargo clippy --no-default-features --all-targets -- -D warnings }
Invoke-Step "rust: tests without the window" { cargo test --no-default-features --all-targets }

Write-Host ""
Write-Host "all checks passed"
