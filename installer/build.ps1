# PowerShell 7, Windows x64. Run npm --prefix kernel ci before building.
[CmdletBinding()]
param([string]$MakeNSIS)
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
if (!$MakeNSIS) {
    $MakeNSIS=@((Get-Command makensis.exe -ErrorAction SilentlyContinue).Source,
        "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe",
        (Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'NSIS\makensis.exe')) |
        Where-Object {$_ -and (Test-Path -LiteralPath $_)} | Select-Object -First 1
}
if (!$MakeNSIS) {throw 'Install NSIS 3 or set -MakeNSIS to makensis.exe'}
New-Item -ItemType Directory -Force -Path dist,target\redist,target\setup | Out-Null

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
    $licenses=@(Get-ChildItem -LiteralPath $folder -File | Where-Object Name -Match '^(LICENSE(-MIT|-MIT0|-BOOST|-UNICODE)?(\.md)?|NOTICE(\.txt)?)$')
    if (!$licenses) {throw "No license for $($dep.name)"}
    "===== $($dep.name) $($dep.version) ====="
    foreach($file in $licenses){ Get-Content -LiteralPath $file.FullName -Raw }
}
$notices | Set-Content target\redist\RustNotices.txt -Encoding utf8
npm --prefix kernel run build
if ($LASTEXITCODE) {throw 'Run npm ci in kernel and check the Pi build'}

$manifest=[ordered]@{
    'snapling.exe'='portable\snapling.exe'
    'LICENSE'='LICENSE'
    '使用说明.txt'='portable\使用说明.txt'
    '来源与许可.txt'='portable\来源与许可.txt'
    'snapling-swift.ico'='target\redist\snapling-swift.ico'
    'RustNotices.txt'='target\redist\RustNotices.txt'
}
foreach ($name in 'pi.cjs','lan.cjs','node.exe','PiNotices.txt','models.json') {$manifest["kernel\$name"]="target\pi\$name"}
$bytes=0
$install=foreach ($path in $manifest.Keys) {
    $file=$manifest[$path]
    $size=(Get-Item -LiteralPath $file).Length
    if (!$size) {throw "Missing data in $file"}
    $bytes+=$size
    # The main executable is staged and atomically replaced by setup.nsi.
    if ($path -eq 'snapling.exe') {continue}
    $parent=Split-Path $path
    'SetOutPath "$INSTDIR\'+$parent+'"'
    'File "..\'+$file+'"'
    'IfErrors unwritable'
}
$credentials=foreach ($service in (Get-Content kernel\providers.json -Raw | ConvertFrom-Json)) {
    if ($service.id -notmatch '^[a-z0-9-]+$') { throw 'Invalid provider id' }
    "System::Call 'advapi32::CredDeleteW(w ""Snapling/$($service.id)"", i 1, i 0)'"
}
$credentials | Set-Content target\credential-cleanup.nsh -Encoding utf8BOM
$uninstall=foreach ($path in $manifest.Keys) { 'Delete "$INSTDIR\'+$path+'"' }
$uninstall+='RMDir "$INSTDIR\kernel"'
$uninstall | Set-Content target\uninstaller-files.nsh -Encoding utf8BOM
$install | Set-Content "target\installer-files.nsh" -Encoding utf8BOM
$manifest | ConvertTo-Json | Set-Content "target\installer-manifest.json" -Encoding utf8
$kb=[math]::Ceiling($bytes/1024)
& $MakeNSIS /V3 /INPUTCHARSET UTF8 "/DAPP_KB=$kb" installer\setup.nsi
if ($LASTEXITCODE) {throw 'Installer build failed'}
$appVersion=(Get-Item -LiteralPath 'portable\snapling.exe').VersionInfo.ProductVersion
& "$PSScriptRoot\launcher\build.ps1" -AppBytes $bytes -AppVersion $appVersion
$installer=Get-Item -LiteralPath dist\Snapling-Setup-x64.exe
$sha256=(Get-FileHash -LiteralPath $installer.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$($installer.FullName).sha256", "$sha256  $($installer.Name)`n", [Text.Encoding]::ASCII)
Write-Output "$($installer.Name)  $($installer.Length) bytes  SHA-256 $sha256"
