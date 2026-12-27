#Requires -Version 5.1
<#
.SYNOPSIS
  Makes the two release files from a finished `cargo build --release`:
  the portable dist\screenry-<version>-windows-x64-portable.exe and the
  installer dist\screenry-<version>-windows-x64-setup.exe, each with its
  SHA-256. The installer needs Inno Setup 6.
#>
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$version = (Get-Content (Join-Path $root "version.txt") -Raw).Trim()
$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force $dist | Out-Null

# One file and nothing else: the program needs no other.
$portable = Join-Path $dist "screenry-$version-windows-x64-portable.exe"
Copy-Item -LiteralPath (Join-Path $root "target\release\screenry.exe") $portable -Force

$compiler = @("$env:LOCALAPPDATA\Programs", ${env:ProgramFiles(x86)}, $env:ProgramFiles) |
    ForEach-Object { Join-Path $_ "Inno Setup 6\ISCC.exe" } |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $compiler) { throw "Inno Setup 6 (ISCC.exe) was not found." }
& $compiler /Qp "/DVersion=$version" (Join-Path $PSScriptRoot "installer.iss")
if ($LASTEXITCODE -ne 0) { throw "The installer was not built." }
$setup = Join-Path $dist "screenry-$version-windows-x64-setup.exe"

foreach ($file in $portable, $setup) {
    $hash = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
    "$hash  $(Split-Path -Leaf $file)" | Set-Content -Encoding ascii "$file.sha256"
    Write-Host "$file`n$hash"
}
