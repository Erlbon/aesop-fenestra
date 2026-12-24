param([Parameter(Mandatory)][string]$OutDir)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
Set-Location $repo

function Assert-Exit([string]$What) {
    if ($LASTEXITCODE -ne 0) { throw "$What failed with exit code $LASTEXITCODE" }
}

if (git status --porcelain) { throw 'The working tree has changes; a release is built from a commit.' }
$commit = git rev-parse HEAD
Assert-Exit 'git rev-parse'

$env:CARGO_ENCODED_RUSTFLAGS = @(
    '-Ctarget-feature=+crt-static'
    "--remap-path-prefix=$repo=aesopfenestra"
    "--remap-path-prefix=$env:USERPROFILE\.cargo=cargo"
) -join [char]0x1f
cargo build --release --locked --bin aesopfenestra --bin aesopfenestraw
Assert-Exit 'cargo build'
foreach ($exe in 'aesopfenestra.exe', 'aesopfenestraw.exe') {
    $text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes("$repo\target\release\$exe"))
    $private = [regex]::Match($text, '(?i)[a-z]:[\\/](users|temp)[\\/][ -~]{0,80}')
    if ($private.Success) { throw "$exe contains a path of this PC: $($private.Value)" }
    if ($text -match 'MSVCP140|VCRUNTIME140') { throw "$exe still needs the Visual C++ runtime ($($Matches[0]).dll)" }
    if ($text -match 'mmco: unref short failure|Could not find ref with POC') { throw "$exe holds an H.264 or HEVC decoder ($($Matches[0])); releases leave them out" }
}

$version = (& "$repo\target\release\aesopfenestra.exe" version --json | ConvertFrom-Json).version
Assert-Exit 'aesopfenestra version'
$name = "aesopfenestra-$version-win64"
$stage = Join-Path $OutDir $name
New-Item -ItemType Directory -Path $stage | Out-Null

python -I scripts\third_party_notices.py "$stage\THIRD_PARTY_NOTICES.txt"
Assert-Exit 'third_party_notices.py'
Copy-Item target\release\aesopfenestra.exe, target\release\aesopfenestraw.exe, LICENSE $stage
[IO.File]::WriteAllText("$stage\SOURCE.txt", @"
Aesop Fenestra $version for Windows x86_64, licensed under GPL-3.0-only (see LICENSE).
A changed version of WineDroid by Soham Bharambe, https://github.com/sohzm/winedroid

Complete source, including the FFmpeg build recipe:
https://github.com/Erlbon/aesop-fenestra/tree/v$version
Commit $commit
"@)

$zip = Join-Path $OutDir "$name.zip"
Compress-Archive -Path "$stage\*" -DestinationPath $zip
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
[IO.File]::WriteAllText((Join-Path $OutDir 'SHA256SUMS'), "$hash  $name.zip`n")
Get-Item $zip, (Join-Path $OutDir 'SHA256SUMS')
