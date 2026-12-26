# PowerShell 7, Windows x64. Run from a source checkout with model data restored.
param([string]$MakeNSIS, [string]$CRT, [switch]$Offline)
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
if (!$MakeNSIS) {
    $MakeNSIS=@((Get-Command makensis.exe -ErrorAction SilentlyContinue).Source,
        "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe",
        (Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'NSIS\makensis.exe')) |
        Where-Object {$_ -and (Test-Path -LiteralPath $_)} | Select-Object -First 1
}
if (!$MakeNSIS) {throw 'Install NSIS 3 or set -MakeNSIS to makensis.exe'}
if ($Offline -and !$CRT) {
    $vs=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
    $homeVS=& $vs -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $CRT=(Get-Item "$homeVS\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT" | Sort-Object FullName | Select-Object -Last 1).FullName
}
New-Item -ItemType Directory -Force -Path dist,target\redist | Out-Null
$runtime='msvcp140.dll','msvcp140_1.dll','vcruntime140.dll','vcruntime140_1.dll'
$payload=@('onnxruntime.dll','onnxruntime_providers_shared.dll','Apache-2.0.txt','CC-BY-4.0.txt',
    'ONNXRuntime-LICENSE.txt','ThirdPartyNotices.txt','ECDICT-LICENSE.txt','models\words.bin')
foreach ($pair in 'en-zh','zh-en'){
    foreach($file in 'config.json','README.md','source.spm','vocab.json'){
        $payload+="models\$pair\$file"
    }
}
$manifest=[ordered]@{}
foreach ($path in $payload){$manifest[$path]="portable\$path"}
foreach ($pair in 'en-zh','zh-en'){
    foreach($file in 'shared.bin','encoder_model_quantized.onnx','decoder_model_merged_quantized.onnx'){
        $manifest["models\$pair\$file"]="target\compact-models\$pair\$file"
    }
}
foreach ($path in $runtime){$manifest[$path]="target\redist\$path"}
$data=$manifest
$main=[ordered]@{
    'snapling.exe'='portable\snapling.exe'
    'LICENSE'='LICENSE'
    '使用说明.txt'='portable\使用说明.txt'
    '来源与许可.txt'='portable\来源与许可.txt'
    'snapling-swift.ico'='target\redist\snapling-swift.ico'
    'RustNotices.txt'='target\redist\RustNotices.txt'
}
foreach ($name in 'pi.cjs','node.exe','PiNotices.txt','models.json') {$main["kernel\$name"]="target\pi\$name"}
if ($Offline) {
    python installer\compact_models.py
    if ($LASTEXITCODE) {throw 'Model compaction failed. Install Python onnx and check portable/models.'}
    foreach($name in $runtime){ Copy-Item (Join-Path $CRT $name) target\redist }
    $manifest=$data
    $part='offline'
    $script='installer\offline.nsi'
    $out='dist\Snapling-Offline-x64.exe'
} else {
    $env:CARGO_ENCODED_RUSTFLAGS='--remap-path-prefix='+$env:USERPROFILE+'=/builder'+[char]31+'--remap-path-prefix='+$pwd.Path+'=/snapling'
    cargo build --locked --release
    if ($LASTEXITCODE) {throw 'Rust build failed'}
    Copy-Item target\release\snapling.exe portable\snapling.exe
    Copy-Item assets\snapling.ico target\redist\snapling-swift.ico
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
    npm --prefix kernel run build
    if ($LASTEXITCODE) {throw 'Run npm ci in kernel and check the Pi build'}
    $manifest=$main
    $part='installer'
    $script='installer\setup.nsi'
    $out='dist\Snapling-Setup-x64.exe'
}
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
$cleanup=foreach ($path in $data.Keys) { 'Delete "$INSTDIR\'+$path+'"' }
$cleanup+=@('RMDir "$INSTDIR\models\en-zh"','RMDir "$INSTDIR\models\zh-en"','RMDir "$INSTDIR\models"')
if (!$Offline) {
    $cleanup | Set-Content target\offline-cleanup.nsh -Encoding utf8BOM
    $credentials=foreach ($service in (Get-Content kernel\providers.json -Raw | ConvertFrom-Json)) {
        if ($service.id -eq 'offline') {continue}
        if ($service.id -notmatch '^[a-z0-9-]+$') { throw 'Invalid provider id' }
        "System::Call 'advapi32::CredDeleteW(w ""Snapling/$($service.id)"", i 1, i 0)'"
    }
    $credentials | Set-Content target\credential-cleanup.nsh -Encoding utf8BOM
    $uninstall=foreach ($path in $main.Keys) { 'Delete "$INSTDIR\'+$path+'"' }
    $uninstall+='RMDir "$INSTDIR\kernel"'
    ($uninstall+$cleanup) | Set-Content target\uninstaller-files.nsh -Encoding utf8BOM
}
$install | Set-Content "target\$part-files.nsh" -Encoding utf8BOM
$manifest | ConvertTo-Json | Set-Content "target\$part-manifest.json" -Encoding utf8
$kb=[math]::Ceiling($bytes/1024)
& $MakeNSIS /V3 /INPUTCHARSET UTF8 "/DAPP_KB=$kb" $script
if ($LASTEXITCODE) {throw 'Installer build failed'}
Get-FileHash $out | Format-List
