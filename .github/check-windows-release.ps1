# The GitHub release job runs only on a new hosted Windows VM.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -cne 'JeffGuo7/Snapling' -or !$IsWindows) {
    throw 'Requires a GitHub-hosted Windows runner.'
}
$info = Get-Content -LiteralPath website/release.json -Raw | ConvertFrom-Json
if ($env:GITHUB_REF -cne "refs/tags/v$($info.version)") { throw 'Wrong release tag.' }
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Snapling'
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Snapling'
if ((Test-Path -LiteralPath $dir) -or (Test-Path -LiteralPath $uninstall)) {
    throw 'Expected a clean runner.'
}

function Install-SnaplingRelease([string]$Folder, [string]$Version, [string]$Digest) {
    $file = Get-Item -LiteralPath "$env:RUNNER_TEMP\$Folder\Snapling-Setup-x64.exe"
    if ((Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash -ne $Digest -or
        $file.VersionInfo.ProductVersion -ne $Version) {
        throw "Installer check failed for $Version."
    }
    $setup = Start-Process -FilePath $file.FullName -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
    if ($setup.ExitCode -ne 0) { throw "Setup for $Version returned $($setup.ExitCode)." }
    $entry = Get-ItemProperty -LiteralPath $uninstall
    if ($entry.DisplayVersion -ne $Version -or $entry.InstallLocation -ne $dir -or
        (Get-Item -LiteralPath "$dir\snapling.exe").VersionInfo.ProductVersion -ne $Version) {
        throw "Incorrect installation metadata for $Version."
    }
    Write-Host "Installed and verified $Version."
}

Install-SnaplingRelease previous '0.8.0' '189c11f3aba7508c0509195dbde81b794e5c1cb3ff161bb82cbc7ade57adf47f'
$note = Join-Path $dir 'note.txt'
Set-Content -LiteralPath $note -Value 'Snapling upgrade fixture' -Encoding utf8
$hash = (Get-FileHash -LiteralPath $note).Hash
$app = Start-Process -FilePath "$dir\snapling.exe" -ArgumentList '--background' -WorkingDirectory $dir -WindowStyle Hidden -PassThru
if ($app.WaitForExit(2500)) { throw 'Unexpected exit before upgrade.' }
Install-SnaplingRelease current $info.version $info.sha256
if (!$app.WaitForExit(5000) -or (Get-FileHash -LiteralPath $note).Hash -ne $hash) {
    throw 'The previous process did not close or user data changed.'
}
if ((Get-ItemProperty -LiteralPath $uninstall).URLInfoAbout -ne 'https://snapling.net/') {
    throw 'Incorrect product website.'
}
node kernel/check-bundle.cjs "$dir\kernel"
if ($LASTEXITCODE) { throw 'Installed kernel smoke test failed.' }
Write-Host 'Verified in-place upgrade with a running app and a preserved note.'
