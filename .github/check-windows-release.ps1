# Only use a new, disposable GitHub-hosted VM. Never touch a developer's installation.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -cne 'JeffGuo7/Snapling' -or !$IsWindows) {
    throw 'Requires a GitHub-hosted Windows runner.'
}
$info = Get-Content -LiteralPath website/release.json -Raw | ConvertFrom-Json
$tag = "v$($info.version)"
if ($env:GITHUB_REF -cnotin "refs/tags/$tag", "refs/heads/release/$tag") {
    throw 'Wrong release tag or candidate branch.'
}
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Snapling'
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Snapling'
if ((Test-Path -LiteralPath $dir) -or (Test-Path -LiteralPath $uninstall)) {
    throw 'Expected a clean runner.'
}

function Install-SnaplingRelease([string]$Folder, [string]$Version, [string]$Digest, [switch]$TestTemp) {
    $file = Get-Item -LiteralPath "$Folder\Snapling-Setup-x64.exe"
    if ((Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash -ne $Digest -or
        $file.VersionInfo.ProductVersion -ne $Version) {
        throw "Installer check failed for $Version."
    }
    $options = @{}
    if ($TestTemp) {
        # Override only the test process. Neither the parent nor the machine is changed.
        $blocker = Join-Path $env:RUNNER_TEMP 'Snapling TEMP 文件'
        Set-Content -LiteralPath $blocker -Value 'untouched' -NoNewline
        $options.Environment = @{ TEMP = $blocker; TMP = "$blocker\not-a-folder" }
    }
    if ($TestTemp -and !$upgrade) {
        # A file occupying the kernel directory must block the install before
        # any application file or uninstall entry is written.
        New-Item -Path $dir -ItemType Directory | Out-Null
        $occupied = Join-Path $dir 'kernel'
        Set-Content -LiteralPath $occupied -Value 'preserve' -NoNewline
        $attempt = Start-Process -FilePath $file.FullName -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait @options
        if ($attempt.ExitCode -eq 0 -or (Get-Content -LiteralPath $occupied -Raw) -cne 'preserve' -or
            (Test-Path -LiteralPath $uninstall) -or (Test-Path -LiteralPath "$dir\snapling.exe")) {
            throw 'A blocked destination was not handled safely.'
        }
        Remove-Item -LiteralPath $occupied
        Remove-Item -LiteralPath $dir
        Write-Host "Blocked destination stopped safely with exit code $($attempt.ExitCode)."
    }
    $setup = Start-Process -FilePath $file.FullName -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait @options
    if ($setup.ExitCode -ne 0) { throw "Setup for $Version returned $($setup.ExitCode)." }
    if ($TestTemp -and (Get-Content -LiteralPath $blocker -Raw) -cne 'untouched') { throw 'TEMP canary changed.' }
    $entry = Get-ItemProperty -LiteralPath $uninstall
    if ($entry.DisplayVersion -ne $Version -or $entry.InstallLocation -ne $dir -or
        (Get-Item -LiteralPath "$dir\snapling.exe").VersionInfo.ProductVersion -ne $Version -or
        (Get-Item -LiteralPath "$dir\Uninstall.exe").VersionInfo.ProductVersion -ne $Version) {
        throw "Incorrect installation metadata for $Version."
    }
    Write-Host "Installed and verified $Version."
}

$digests = @{
    '0.8.0' = '189c11f3aba7508c0509195dbde81b794e5c1cb3ff161bb82cbc7ade57adf47f'
    '0.9.0' = '5d0ecc70b0cbb56e1ee8c9681b378813726177ff54e85aa1428dc8073664aac8'
}
$current = $info.sha256
if ($env:GITHUB_REF_TYPE -eq 'branch') {
    # An independent build has its own timestamps. Release tags always pin the public EXE.
    $current = (Get-Content -LiteralPath dist\Snapling-Setup-x64.exe.sha256 -Raw).Split(' ')[0]
}
$upgrade = $env:FROM_VERSION -ne 'clean'
if ($upgrade) {
    if (!$digests.ContainsKey($env:FROM_VERSION)) { throw 'Unknown upgrade baseline.' }
    Install-SnaplingRelease "$env:RUNNER_TEMP\previous" $env:FROM_VERSION $digests[$env:FROM_VERSION]
    $note = Join-Path $dir 'note.txt'
    Set-Content -LiteralPath $note -Value 'Snapling upgrade fixture' -Encoding utf8
    $hash = (Get-FileHash -LiteralPath $note).Hash
    $app = Start-Process -FilePath "$dir\snapling.exe" -ArgumentList '--background' -WorkingDirectory $dir -WindowStyle Hidden -PassThru
    if ($app.WaitForExit(2500)) { throw 'Unexpected exit before upgrade.' }
}

Install-SnaplingRelease 'dist' $info.version $current -TestTemp
if ($upgrade -and (!$app.WaitForExit(5000) -or (Get-FileHash -LiteralPath $note).Hash -ne $hash)) {
    throw 'The previous process did not close or user data changed.'
}
if (Get-ChildItem -LiteralPath $env:LOCALAPPDATA -Directory -Filter 'SnaplingSetup-*') {
    throw 'Setup left a temporary folder behind.'
}
if ((Get-ItemProperty -LiteralPath $uninstall).URLInfoAbout -ne 'https://snapling.net/') {
    throw 'Incorrect product website.'
}
if ($env:GITHUB_REF_TYPE -eq 'branch') {
    $files = Get-Content -LiteralPath target\installer-manifest.json -Raw | ConvertFrom-Json -AsHashtable
    foreach ($name in $files.Keys) {
        if ((Get-FileHash -LiteralPath "$dir\$name").Hash -ne (Get-FileHash -LiteralPath $files[$name]).Hash) {
            throw "Incorrect installed file $name."
        }
    }
    Write-Host "Verified all $($files.Count) program files."
}
node kernel/check-bundle.cjs "$dir\kernel"
if ($LASTEXITCODE) { throw 'Installed kernel smoke test failed.' }
Write-Host "Verified setup from $env:FROM_VERSION with deliberately unusable TEMP and TMP."
