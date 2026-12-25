# PowerShell 7, Windows x64. Run from a source checkout with model data restored.
param([string]$MakeNSIS, [string]$CRT)
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
if (!$MakeNSIS) {
    $MakeNSIS=@((Get-Command makensis.exe -ErrorAction SilentlyContinue).Source,
        "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe",
        (Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'NSIS\makensis.exe')) |
        Where-Object {$_ -and (Test-Path -LiteralPath $_)} | Select-Object -First 1
}
if (!$MakeNSIS) {throw 'Install NSIS 3 or set -MakeNSIS to makensis.exe'}
if (!$CRT) {
    $vs=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
    $homeVS=& $vs -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $CRT=(Get-Item "$homeVS\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT" | Sort-Object FullName | Select-Object -Last 1).FullName
}
$env:CARGO_ENCODED_RUSTFLAGS='--remap-path-prefix='+$env:USERPROFILE+'=/builder'+[char]31+'--remap-path-prefix='+$pwd.Path+'=/snapling'
cargo build --locked --release
if ($LASTEXITCODE) {throw 'Rust build failed'}
New-Item -ItemType Directory -Force -Path dist,target\redist | Out-Null
Copy-Item target\release\snapling.exe portable\snapling.exe
Copy-Item assets\snapling.ico target\redist\snapling-03.ico
$runtime='msvcp140.dll','msvcp140_1.dll','vcruntime140.dll','vcruntime140_1.dll'
foreach($name in $runtime){ Copy-Item (Join-Path $CRT $name) target\redist }
$metadata=cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
if ($LASTEXITCODE) {throw 'Cargo metadata failed'}
$notices=foreach($dep in $metadata.packages){
    if(!$dep.source){continue}
    $folder=Split-Path $dep.manifest_path
    $licenses=@(Get-ChildItem -LiteralPath $folder -File | Where-Object Name -Match '^(LICENSE(-MIT|-UNICODE)?(\.md)?|NOTICE(\.txt)?)$')
    if (!$licenses) {throw "No license for $($dep.name)"}
    "===== $($dep.name) $($dep.version) ====="
    foreach($file in $licenses){ Get-Content -LiteralPath $file.FullName -Raw }
}
$notices | Set-Content target\redist\RustNotices.txt -Encoding utf8
$payload=@('snapling.exe','onnxruntime.dll','onnxruntime_providers_shared.dll','Apache-2.0.txt','CC-BY-4.0.txt',
    'ONNXRuntime-LICENSE.txt','ThirdPartyNotices.txt','ECDICT-LICENSE.txt','使用说明.txt','来源与许可.txt','models\words.bin')
foreach ($pair in 'en-zh','zh-en'){
    foreach($file in 'config.json','README.md','source.spm','vocab.json','encoder_model_quantized.onnx','decoder_model_merged_quantized.onnx'){
        $payload+="models\$pair\$file"
    }
}
$manifest=[ordered]@{}
foreach ($path in $payload){$manifest[$path]="portable\$path"}
foreach ($path in ($runtime+@('RustNotices.txt','snapling-03.ico'))){$manifest[$path]="target\redist\$path"}
$bytes=0
$install=foreach ($path in $manifest.Keys) {
    $file=$manifest[$path]
    $size=(Get-Item -LiteralPath $file).Length
    if (!$size) {throw "Missing data in $file"}
    $bytes+=$size
    $parent=Split-Path $path
    'SetOutPath "$INSTDIR\'+$parent+'"'
    'File "..\'+$file+'"'
}
$uninstall=foreach ($path in $manifest.Keys) { 'Delete "$INSTDIR\'+$path+'"' }
$uninstall+=@('RMDir "$INSTDIR\models\en-zh"','RMDir "$INSTDIR\models\zh-en"','RMDir "$INSTDIR\models"')
$install | Set-Content target\installer-files.nsh -Encoding utf8BOM
$uninstall | Set-Content target\uninstaller-files.nsh -Encoding utf8BOM
$manifest | ConvertTo-Json | Set-Content target\install-manifest.json -Encoding utf8
$kb=[math]::Ceiling($bytes/1024)
& $MakeNSIS /V3 /INPUTCHARSET UTF8 "/DAPP_KB=$kb" installer\setup.nsi
if ($LASTEXITCODE) {throw 'Installer build failed'}
Get-FileHash dist\Snapling-Setup-x64.exe | Format-List
