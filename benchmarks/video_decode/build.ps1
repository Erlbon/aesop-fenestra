param(
    [Parameter(Mandatory)][string]$FfmpegPrefix,
    [Parameter(Mandatory)][string]$OutDir
)
$ErrorActionPreference = 'Stop'

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vsRoot = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$vcvars = Join-Path $vsRoot 'VC\Auxiliary\Build\vcvars64.bat'
$source = Join-Path $PSScriptRoot 'video_decode_trial.cpp'
New-Item -ItemType Directory -Force $OutDir | Out-Null

$compile = "cl /nologo /O2 /MD /EHsc /std:c++20 /W3 /I`"$FfmpegPrefix\include`" `"$source`" /Fo`"$OutDir\\`" /Fe`"$OutDir\video_decode_trial.exe`" /link /LIBPATH:`"$FfmpegPrefix\lib`" libavcodec.a libavutil.a libswresample.a d3d11.lib dxgi.lib dxguid.lib mfplat.lib mfuuid.lib ole32.lib user32.lib bcrypt.lib pdh.lib winmm.lib psapi.lib"
$env:PATH = (Split-Path $vswhere) + ';' + $env:PATH
& cmd.exe /d /s /c "`"$vcvars`" >nul 2>nul && $compile"
exit $LASTEXITCODE
