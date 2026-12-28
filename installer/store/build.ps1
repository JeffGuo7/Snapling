# Windows PowerShell 7. Requires Windows SDK, Rust and npm --prefix kernel ci.
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$Out,
  [string]$Identity = "$PSScriptRoot/identity.example.json"
)
$ErrorActionPreference='Stop'
$dest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
$identityPath = (Resolve-Path -LiteralPath $Identity).Path
Push-Location (Split-Path (Split-Path $PSScriptRoot))
$oldFlags=$env:CARGO_ENCODED_RUSTFLAGS
try {
    $env:CARGO_ENCODED_RUSTFLAGS='--remap-path-prefix='+$env:USERPROFILE+'=/builder'+[char]31+'--remap-path-prefix='+$pwd.Path+'=/snapling'
    cargo build --release --locked
    if ($LASTEXITCODE) {throw 'Windows build failed'}
    & ./installer/rust-notices.ps1
    npm --prefix kernel run build
    if ($LASTEXITCODE) {throw 'Pi build failed'}
    python -I -X utf8 installer/store/build.py --out $dest --identity $identityPath
    if ($LASTEXITCODE) {throw 'MSIX verification failed'}
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS=$oldFlags
    Pop-Location
}
