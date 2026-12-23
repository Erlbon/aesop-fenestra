$ErrorActionPreference = 'Stop'

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path $vswhere)) {
    throw "aesopfenestra-ffmpeg: vswhere.exe not found; install the Visual Studio Build Tools with the C++ workload"
}
$vsRoot = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vsRoot) {
    throw "aesopfenestra-ffmpeg: no Visual Studio installation with the x64 C++ tools"
}
$vcvars = Join-Path $vsRoot 'VC\Auxiliary\Build\vcvars64.bat'

$msysRoot = $env:AESOP_FENESTRA_MSYS2_ROOT
if (-not $msysRoot) {
    $msysRoot = 'C:\msys64'
}
$bash = Join-Path $msysRoot 'usr\bin\bash.exe'
if (-not (Test-Path $bash)) {
    throw "aesopfenestra-ffmpeg: MSYS2 bash not found at $bash; install MSYS2 with make and diffutils, or set AESOP_FENESTRA_MSYS2_ROOT"
}

$env:PATH = (Split-Path $vswhere) + ';' + $env:PATH
$vcEnv = & cmd.exe /d /s /c "`"$vcvars`" >nul 2>nul && set"
if ($LASTEXITCODE -ne 0) {
    throw "aesopfenestra-ffmpeg: vcvars64.bat failed"
}
foreach ($line in $vcEnv) {
    $eq = $line.IndexOf('=')
    if ($eq -gt 0) {
        [Environment]::SetEnvironmentVariable($line.Substring(0, $eq), $line.Substring($eq + 1), 'Process')
    }
}

$env:MSYSTEM = 'MSYS'
$env:MSYS2_PATH_TYPE = 'inherit'
$env:CHERE_INVOKING = '1'
$ErrorActionPreference = 'Continue'
Push-Location $PSScriptRoot
try {
    & $bash -lc "exec bash ./build_ffmpeg_static.sh $args"
    $code = $LASTEXITCODE
}
finally {
    Pop-Location
}
exit $code
