# Builds Ntfly for Windows: target\windows\Ntfly-<version>-setup.exe and a zip to use without installing.
#
# Needs Rust with the MSVC tools ("Desktop development with C++" in Visual Studio's installer), Qt 6.8 or
# newer for MSVC with Qt Multimedia and Qt Image Formats, whose bin folder is in PATH, and Inno Setup 6.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
function Check { if ($LASTEXITCODE -ne 0) { throw "the last command failed with $LASTEXITCODE" } }

if (-not $env:AWS_LC_SYS_PREBUILT_NASM) { $env:AWS_LC_SYS_PREBUILT_NASM = '1' }
cargo build --locked --release; Check

$version = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
$out = 'target\windows'
$app = "$out\Ntfly"
if (Test-Path $app) { Remove-Item -Recurse -Force $app }
New-Item -ItemType Directory $app | Out-Null
Copy-Item target\release\ntfly.exe, target\release\ntflyd.exe $app
New-Item -ItemType Directory "$app\licences" | Out-Null
Copy-Item LICENSE, data\icons-licence.txt, data\third-party-licences.txt, packaging\libraries\* "$app\licences"
# Copies the parts of Qt that the window uses, and Microsoft's runtime next to them.
windeployqt --release --qmldir crates\ntfly\qml --no-translations --no-opengl-sw --no-compiler-runtime `
    --skip-plugin-types qmltooling,generic,networkinformation "$app\ntfly.exe"; Check
$redist = Get-ChildItem "$env:VCToolsRedistDir\x64\Microsoft.VC*.CRT", `
    "${env:ProgramFiles}\Microsoft Visual Studio\*\*\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT" -Directory -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -notmatch 'debug' } | Sort-Object FullName | Select-Object -Last 1
if (-not $redist) { throw 'the Visual C++ runtime was not found' }
Copy-Item "$($redist.FullName)\*.dll" $app

# Styles of controls that the window does not use, because it draws its own.
$controls = "$app\qml\QtQuick\Controls"
foreach ($style in 'Material', 'Imagine', 'Universal', 'FluentWinUI3', 'designer') {
    Remove-Item -Recurse -Force "$controls\$style" -ErrorAction SilentlyContinue
    Remove-Item -Force "$app\Qt6QuickControls2$style*.dll" -ErrorAction SilentlyContinue
}

# Formats of pictures that no message shows. Less code to read what others send.
foreach ($format in 'tiff', 'tga', 'wbmp', 'mng', 'jp2', 'pdf') {
    Remove-Item -Force "$app\imageformats\q$format.dll" -ErrorAction SilentlyContinue
}

$zip = "$out\Ntfly-$version-portable.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive $app $zip
$inno = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $inno) { throw 'Inno Setup 6 was not found' }
& $inno /Qp "/DVersion=$version" packaging\windows\ntfly.iss; Check
Get-ChildItem $out -File | Format-Table Name, Length
