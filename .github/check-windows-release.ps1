# Only use a new, disposable GitHub-hosted VM. Never touch a developer's installation.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -cne 'JeffGuo7/Snapling' -or !$IsWindows) {
    throw 'Requires a GitHub-hosted Windows runner.'
}
$info = Get-Content -LiteralPath website/release.json -Raw | ConvertFrom-Json
if ($env:GITHUB_REF_TYPE -eq 'branch') {
    $info.version = (Get-Content Cargo.toml -Raw | Select-String '(?m)^version = "([0-9.]+)"').Matches[0].Groups[1].Value
}
$tag = "v$($info.version)"
if ($env:GITHUB_REF -cnotin "refs/tags/$tag", "refs/heads/release/$tag", "refs/heads/candidate/$tag") {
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
    python -I scripts/check-setup-integrity.py $file.FullName
    if ($LASTEXITCODE) { throw 'Installation blocked by file integrity preflight.' }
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
        if ($attempt.ExitCode -ne 5 -or (Get-Content -LiteralPath $occupied -Raw) -cne 'preserve' -or
            (Test-Path -LiteralPath $uninstall) -or (Test-Path -LiteralPath "$dir\snapling.exe")) {
            throw 'A blocked destination was not handled safely.'
        }
        Remove-Item -LiteralPath $occupied
        Remove-Item -LiteralPath $dir
        Write-Host "Blocked destination stopped safely with exit code $($attempt.ExitCode)."
    }
    if ($TestTemp -and $env:FROM_VERSION -eq '0.9.2') {
        # Simulate the About panel's verified handoff on a disposable VM only.
        $name = 'SnaplingUpdate-' + [guid]::NewGuid().ToString('N').Substring(0,24)
        $stage = New-Item -ItemType Directory -Path (Join-Path $env:LOCALAPPDATA $name)
        $exe = Join-Path $stage.FullName 'Snapling-Install.exe'
        Copy-Item -LiteralPath $file.FullName -Destination $exe
        # -Wait would also wait for the restarted desktop process.
        $setup = Start-Process -FilePath $exe -WorkingDirectory $stage.FullName -ArgumentList '/UPDATE' -WindowStyle Hidden -PassThru @options
        if (!$setup.WaitForExit(60000)) { throw 'Update handoff timed out.' }
        Start-Sleep -Seconds 6
        $running = @(Get-Process -Name snapling -ErrorAction SilentlyContinue)
        if ($running.Count -ne 1 -or $running[0].Path -ne "$dir\snapling.exe" -or
            $running[0].Id -eq $app.Id -or (Test-Path -LiteralPath $stage.FullName)) {
            throw 'Update did not relaunch exactly once or did not clean up.'
        }
    } else {
        $setup = Start-Process -FilePath $file.FullName -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait @options
    }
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
    '0.18.0' = 'e38f2dbc78570cfa4d2032ca9c52640d67b5b195e298e527229c2a3f0c672d9a'
    '0.17.1' = '43a080a571bbaf557c2085c581c9a9bc82abbe7048e64634c094ce359c6a9433'
    '0.17.0' = '806c2173167b6c0c785c01976c37cc7e823104a905ab49beed5f07d82cf1d2e4'
    '0.16.0' = '5cfc042734483f0a15033d9b51c0ab0183df9bd7731899a2d4641e63f6535dba'
    '0.15.0' = 'a3caba5156ba10984318e08a0ca19428a28c7945fc45c92e79a30ba9e0026fdc'
    '0.14.0' = 'fbb1134d921477b78f6983939dc4bec0a62b054c3ace55795f4ca14743431e2d'
    '0.13.0' = '3a342f96f5aa53f5f5b1f6245ee8a0e484883f3813e3733ec14a5f4e5004870e'
    '0.12.0' = '0709a304e03c54a3a9ef81e80c04a177f3c4af4c99344498b98b956d98d0171f'
    '0.11.0' = '1ac8dc1b338e9d895ecce28ab02b66b74df2c2f9c1323c313e88506c58c9e690'
    '0.10.0' = '8281cf560b8cc1ae9ee9d6309680bb2da92c529b3561167fcab9fbfa8f441730'
    '0.9.2' = '066ac7f1678d0eec8a57ee8269a56707b9b6ae654c8c621a5a66c26f878f0e54'
    '0.8.0' = '189c11f3aba7508c0509195dbde81b794e5c1cb3ff161bb82cbc7ade57adf47f'
    '0.9.1' = 'a5f52937b67cb4ce2c7b5c7d5d9bdb3d401b6a3acc2329a50ce75739997fd3be'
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
    if ($env:FROM_VERSION -eq '0.9.1') {
        # A persistently locked main executable must stop /S before writing
        # any new version metadata. A subsequent normal upgrade must work.
        $oldExe = Join-Path $dir 'snapling.exe'
        $before = (Get-FileHash -LiteralPath $oldExe).Hash
        $guard = [IO.File]::Open($oldExe, 'Open', 'Read', 'Read')
        try {
            $locked = Start-Process -FilePath (Resolve-Path 'dist\Snapling-Setup-x64.exe').Path -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
        } finally {
            $guard.Dispose()
        }
        if ($locked.ExitCode -ne 5 -or (Get-FileHash -LiteralPath $oldExe).Hash -ne $before -or
            (Get-ItemProperty -LiteralPath $uninstall).DisplayVersion -ne $env:FROM_VERSION -or
            (Get-ChildItem -LiteralPath $dir -Filter '*.tmp')) {
            throw 'Setup did not stop safely for the locked executable.'
        }
        Write-Host "Locked executable preserved, upgrade correctly refused."
    }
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
python -I -X utf8 installer/companions.py $dir
if ($LASTEXITCODE) { throw 'Assistant chain or capture dispatch failed.' }
node kernel/check-bundle.cjs "$dir\kernel"
if ($LASTEXITCODE) { throw 'Installed kernel smoke test failed.' }
Write-Host "Verified setup from $env:FROM_VERSION with deliberately unusable TEMP and TMP."

# Cover the interactive path as well as /S. The outer EXE must receive the
# Finish request, clean up and launch exactly the installed desktop app.
if (!$upgrade) {
    if (Get-Process -Name snapling -ErrorAction SilentlyContinue) { throw 'Silent setup started the app.' }
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class SnaplingWizard {
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr child);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetDlgItemText(IntPtr parent, int id, StringBuilder text, int capacity);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr parent, uint message, IntPtr wparam, IntPtr lparam);
}
'@
    $setup = Start-Process -FilePath 'dist\Snapling-Setup-x64.exe' -WindowStyle Hidden -PassThru
    foreach ($label in 'Install', 'Finish') {
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $caption = [Text.StringBuilder]::new(128)
        while ($true) {
            if ($setup.HasExited -or $timer.Elapsed.TotalSeconds -gt 45) {
                throw "Expected $label in the setup wizard. Last button text was '$caption'."
            }
            Start-Sleep -Milliseconds 200
            $child = Get-Process -Name Snapling-Install -ErrorAction SilentlyContinue
            if (!$child -or !$child.MainWindowHandle) { continue }
            $hwnd = $child.MainWindowHandle
            $button = [SnaplingWizard]::GetDlgItem($hwnd, 1)
            if (!$button -or ![SnaplingWizard]::IsWindowEnabled($button)) { continue }
            $null = [SnaplingWizard]::GetDlgItemText($hwnd, 1, $caption, $caption.Capacity)
            if ($caption.ToString().Replace('&', '').Trim() -ne $label) { continue }
            $owner = Get-CimInstance Win32_Process -Filter "ProcessId = $($child.Id)"
            if ($owner.ParentProcessId -ne $setup.Id -or
                $child.Path -notlike "$env:LOCALAPPDATA\SnaplingSetup-*\Snapling-Install.exe") {
                throw 'Unexpected wizard process.'
            }
            # WM_COMMAND for the enabled default button in our child dialog.
            if (![SnaplingWizard]::PostMessage($hwnd, 0x111, [IntPtr]1, $button)) { throw "Failed to click $label." }
            Write-Host "Clicked $label in the Windows wizard."
            break
        }
    }
    if (!$setup.WaitForExit(15000) -or $setup.ExitCode -ne 0) { throw 'Wizard failed to finish.' }
    Start-Sleep -Seconds 2
    $launched = @(Get-Process -Name snapling -ErrorAction SilentlyContinue)
    if ($launched.Count -ne 1 -or $launched[0].Path -ne "$dir\snapling.exe" -or
        (Get-ChildItem -LiteralPath $env:LOCALAPPDATA -Directory -Filter 'SnaplingSetup-*')) {
        throw 'Finish did not start Snapling or staging was not cleaned.'
    }
    Write-Host 'Verified interactive setup, cleanup and desktop launch.'
}
