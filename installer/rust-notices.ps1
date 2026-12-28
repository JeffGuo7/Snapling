# Run from the repository root, after the Windows release build.
$ErrorActionPreference='Stop'
New-Item -ItemType Directory -Path target/redist -Force | Out-Null
$metadata=cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
if ($LASTEXITCODE) {throw 'Cargo metadata failed'}
$notices=foreach($dep in $metadata.packages){
    if(!$dep.source){continue}
    $folder=Split-Path $dep.manifest_path
    $licenses=@(Get-ChildItem -LiteralPath $folder -File | Where-Object Name -Match '^(LICENSE(-MIT|-MIT0|-BOOST|-UNICODE)?(\.md)?|NOTICE(\.txt)?)$')
    if ($dep.name -eq 'qrcodegen') {
        $header=(Get-Content -LiteralPath (Join-Path $folder 'src/lib.rs') -Raw).Split('*/',2)[0]
        if (!$header.Contains('Project Nayuki') -or !$header.Contains('Permission is hereby granted')) {throw 'Missing QR license'}
        "===== qrcodegen $($dep.version) ====="
        "$header*/"
        continue
    }
    if (!$licenses) {throw "No license for $($dep.name)"}
    "===== $($dep.name) $($dep.version) ====="
    foreach($file in $licenses){ Get-Content -LiteralPath $file.FullName -Raw }
}
$notices | Set-Content target\redist\RustNotices.txt -Encoding utf8
