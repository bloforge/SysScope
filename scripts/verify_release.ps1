# Checks a downloaded release zip against SHA256SUMS.txt in the same folder.
#
#   .\scripts\verify_release.ps1 .\sysscope-0.1.0-windows-x64.zip
#
# Prints "ok" when the hash matches, and throws when it doesn't or the file isn't listed.

param(
    [Parameter(Mandatory = $true)]
    [string]$Zip
)

$ErrorActionPreference = "Stop"

$zipPath = (Resolve-Path $Zip).Path
$name = Split-Path $zipPath -Leaf
$sums = Join-Path (Split-Path $zipPath -Parent) "SHA256SUMS.txt"
if (-not (Test-Path $sums)) { throw "SHA256SUMS.txt is not in the same folder as $name" }

$line = Get-Content $sums | Where-Object { $_ -match ("\s" + [regex]::Escape($name) + "$") } | Select-Object -First 1
if (-not $line) { throw "$name is not listed in SHA256SUMS.txt" }

$expected = ($line -split "\s+")[0].ToLower()
$actual = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLower()

if ($actual -eq $expected) {
    Write-Host "ok: $name matches SHA256SUMS.txt"
} else {
    throw "hash mismatch for $name. expected $expected, got $actual. don't run it."
}
