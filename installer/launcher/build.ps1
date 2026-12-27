# Invoked by installer/build.ps1 after creating the private NSIS payload.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][long]$AppBytes,
    [Parameter(Mandatory)][string]$AppVersion
)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath "$PSScriptRoot\..\..").Path
$stage=Join-Path $root 'target\setup'
$payload=Get-Item -LiteralPath "$stage\Snapling-Install.exe"
if ($AppVersion -notmatch '^\d+\.\d+\.\d+$' -or $payload.VersionInfo.ProductVersion -ne $AppVersion -or $AppBytes -le 0) {
    throw 'Installer metadata does not match the application'
}

# RCDATA 102 is the expected SHA-256 followed by the uncompressed byte count.
$hash=[Convert]::FromHexString((Get-FileHash -LiteralPath $payload.FullName -Algorithm SHA256).Hash)
[IO.File]::WriteAllBytes("$stage\package.bin", [byte[]]($hash+[BitConverter]::GetBytes($AppBytes)))
@("#define APP_VERSION ""$AppVersion""", "#define APP_VERSION_NUM $($AppVersion.Replace('.',',')),0") |
    Set-Content -LiteralPath "$stage\version.h" -Encoding ascii
Copy-Item -LiteralPath "$root\assets\snapling.ico","$PSScriptRoot\setup.rc" -Destination $stage

$kits=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10'
$rc=Get-ChildItem -Path "$kits\bin\*\x64\rc.exe" -File |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
if (!$rc) {throw 'Windows SDK x64 Resource Compiler was not found'}
$inc=Join-Path "$kits\Include" $rc.Directory.Parent.Name
Push-Location -LiteralPath $stage
try {
    & $rc.FullName /nologo /I "$inc\um" /I "$inc\shared" /fo setup.res setup.rc
    if ($LASTEXITCODE) {throw 'Compiling the installer resources failed'}
} finally {Pop-Location}

# Cargo cannot track the bytes of an external linker input. Include its hash
# in the target fingerprint so rebuilding cannot ship yesterday's payload.
$res=Join-Path $stage 'setup.res'
$fingerprint=(Get-FileHash -LiteralPath $res -Algorithm SHA256).Hash
Push-Location -LiteralPath $root
try {
    cargo rustc --locked --release --example snapling-setup -- -C "metadata=$fingerprint" -C "link-arg=$res" -C 'link-arg=/MANIFEST:EMBED'
    if ($LASTEXITCODE) {throw 'Compiling the Windows installer entry point failed'}
    $exe=Get-Item -LiteralPath 'target\release\examples\snapling-setup.exe'
    if ($exe.Length -le $payload.Length -or $exe.VersionInfo.ProductVersion -ne $AppVersion) {
        throw 'Windows setup executable has missing or outdated resources'
    }
    Copy-Item -LiteralPath $exe.FullName -Destination 'dist\Snapling-Setup-x64.exe'
} finally {Pop-Location}
