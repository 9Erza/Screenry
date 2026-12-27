#Requires -Version 5.1
<#
.SYNOPSIS
  Packs the portable release file from a finished `cargo build --release`:
  dist\screenry-<version>-windows-x64.zip and its SHA-256.
#>
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$version = (Get-Content (Join-Path $root "version.txt") -Raw).Trim()
$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force $dist | Out-Null
$zip = Join-Path $dist "screenry-$version-windows-x64.zip"
# The license travels with the program (GPL-3.0).
$files = @("target\release\screenry.exe", "LICENSE", "NOTICE.md", "NOTICE.pl.md", "README.md", "README.pl.md") |
    ForEach-Object { Join-Path $root $_ }
Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
"$hash  $(Split-Path -Leaf $zip)" | Set-Content -Encoding ascii "$zip.sha256"
Write-Host "$zip`n$hash"
