# Windows PowerShell 5.1 on a fresh hosted runner. No Store credentials or artifacts.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -cne 'JeffGuo7/Snapling' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Requires an isolated GitHub-hosted Windows machine'
}
# Verify the DPI mode Windows actually applies to every Snapling window.
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class SnaplingDpi {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")]
    static extern IntPtr GetWindowDpiAwarenessContext(IntPtr h);
    [DllImport("user32.dll")]
    static extern bool AreDpiAwarenessContextsEqual(IntPtr a, IntPtr b);
    public static int Check(uint process) {
        int count = 0;
        IntPtr window = IntPtr.Zero;
        while ((window = FindWindowEx(IntPtr.Zero, window, "Snapling.Light.1", null)) != IntPtr.Zero) {
            uint pid;
            GetWindowThreadProcessId(window, out pid);
            if (pid != process) continue;
            if (!AreDpiAwarenessContextsEqual(GetWindowDpiAwarenessContext(window), new IntPtr(-4)))
                throw new InvalidOperationException("Window is not per-monitor v2 aware");
            count++;
        }
        return count;
    }
}
"@
$name = 'Snapling.Local.Preflight'
if (Get-AppxPackage -Name $name) { throw 'Existing package' }
$id = Get-Content installer/store/identity.example.json -Raw | ConvertFrom-Json
if ($id.Name -cne $name -or $id.Publisher -cne 'CN=00000000-0000-0000-0000-000000000000') { throw 'Unexpected identity' }
$sdk = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10'
$sign = (Get-ChildItem "$sdk\bin\10.*\x64\signtool.exe" | Sort-Object FullName -Descending | Select-Object -First 1).FullName
$wack = Join-Path $sdk 'App Certification Kit\appcert.exe'
Write-Host "Certification Kit installed: $(Test-Path -LiteralPath $wack)"
$opts = @{
    Type='Custom'; Subject=$id.Publisher; KeyUsage='DigitalSignature'
    KeyExportPolicy='NonExportable'; CertStoreLocation='Cert:\CurrentUser\My'; NotAfter=(Get-Date).AddHours(2)
    TextExtension=@('2.5.29.37={text}1.3.6.1.5.5.7.3.3','2.5.29.19={text}')
}
$cert = New-SelfSignedCertificate @opts
$trusted = "Cert:\LocalMachine\TrustedPeople\$($cert.Thumbprint)"
try {
    $cer = Join-Path $env:RUNNER_TEMP "test-$($cert.Thumbprint).cer"
    Export-Certificate -Cert $cert -FilePath $cer | Out-Null
    Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
    $sentinel = $null
    $dpiChecks = 0
    foreach ($base in 'first','next') {
        $file = (Resolve-Path "target/$base.msix").Path
        $report = Get-Content "target/$base.report.json" -Raw -Encoding UTF8 | ConvertFrom-Json
        if (!$report.testIdentity -or (Get-FileHash $file).Hash -ne $report.sha256) { throw 'Wrong package' }
        & $sign sign /fd SHA256 /sha1 $cert.Thumbprint $file
        if ($LASTEXITCODE) { throw 'Temporary test signature failed' }
        & $sign verify /pa $file
        if ($LASTEXITCODE) { throw 'Signature verification failed' }
        Add-AppxPackage -Path $file
        $app = Get-AppxPackage -Name $name
        if (!$app -or $app.Version -ne $report.version -or $app.Status -ne 'Ok') { throw 'Registration failed' }
        Write-Host "Installed $($app.PackageFullName)"
        $manifest = Get-AppxPackageManifest -Package $app.PackageFullName
        $startup = $manifest.SelectSingleNode("//*[local-name()='StartupTask' and @TaskId='SnaplingStartup']")
        $ext = $manifest.SelectSingleNode("//*[local-name()='FileType' and text()='.snapling']")
        if (!$startup -or $startup.GetAttribute('Enabled') -ne 'false' -or !$ext) {
            throw 'Installed manifest is missing startup defaults or the .snapling extension'
        }
        Write-Host 'Installed startup defaults and document association verified'
        $exe = Join-Path $app.InstallLocation 'snapling.exe'
        if ((Get-FileHash $exe).Hash -ne $report.payloadSHA256.'snapling.exe') { throw 'Invalid installed binary' }
        if ($sentinel -and (Get-Content -LiteralPath $sentinel) -ne 'persist') { throw 'Upgrade lost local state' }
        $local = Join-Path $env:LOCALAPPDATA "Packages\$($app.PackageFamilyName)\LocalState"
        $mt = Join-Path (Split-Path $sign) 'mt.exe'
        $embedded = Join-Path $env:RUNNER_TEMP "$base.xml"
        & $mt -nologo "-inputresource:$exe;#1" "-out:$embedded"
        if ($LASTEXITCODE) {throw 'Missing embedded manifest'}
        [xml]$settings = Get-Content $embedded -Raw
        $dpi = $settings.SelectSingleNode("//*[local-name()='dpiAwareness']")
        if (!$dpi -or $dpi.InnerText -notmatch '^PerMonitorV2(,|$)') {throw 'Missing DPI declaration'}
        $proc = Start-Process -FilePath $exe -ArgumentList '--background' -PassThru -WindowStyle Hidden
        try {
            Start-Sleep -Seconds 3
            if ($proc.HasExited -or !(Test-Path -LiteralPath $local)) { throw 'App did not start with a local folder' }
            $windows = [SnaplingDpi]::Check($proc.Id)
            if ($windows -lt 4) {throw "Expected four live app windows, saw $windows"}
            $dpiChecks++
            Write-Host "Verified PerMonitorV2 for $windows live windows and the installed manifest"
            $sentinel = Join-Path $local 'update-test.txt'
            Set-Content -LiteralPath $sentinel -Value 'persist'
            $exit = Start-Process -FilePath $exe -ArgumentList '--exit' -PassThru -WindowStyle Hidden
            if (!$exit.WaitForExit(12000) -or !$proc.WaitForExit(12000) -or $proc.ExitCode) { throw 'Tray process did not exit' }
        } finally {
            if (!$proc.HasExited) { $proc.Kill() }
        }
        # WindowsApps executables must run through their application identity.
        $probe = Start-Process -FilePath $exe -ArgumentList '--check-msix' -PassThru -WindowStyle Hidden
        if (!$probe.WaitForExit(42000)) { $probe.Kill(); throw 'Packaged Pi timeout' }
        if ($probe.ExitCode -ne 0) { throw "In-package test failed, code $($probe.ExitCode) (10 data, 11 identity, 12 Pi)" }
        Write-Host "Launch, exit, local data, packed runtime OK for $($app.Version)"
    }
    if (Test-Path -LiteralPath $wack) {
        $client = (Get-CimInstance Win32_OperatingSystem).ProductType -eq 1
        Write-Host "Running WACK. Windows client OS: $client"
        $xml = Join-Path $env:RUNNER_TEMP 'wack.xml'
        # Test the signed file from a clean state, including deployment by the kit.
        Remove-AppxPackage -Package $app.PackageFullName
        $run = Start-Process -FilePath $wack -ArgumentList "test -appxpackagepath ""$file"" -reportoutputpath ""$xml""" -WindowStyle Hidden -PassThru
        if (!$run.WaitForExit(300000)) { $run.Kill(); throw 'WACK timed out' }
        Write-Host "WACK exit code $($run.ExitCode)"
        if (!(Test-Path $xml)) { throw 'No WACK XML report' }
        [xml]$reportXml = Get-Content -Raw -LiteralPath $xml
        $root = $reportXml.DocumentElement
        Write-Host "WACK report SHA256 $((Get-FileHash $xml).Hash)"
        $overall = $root.GetAttribute('OVERALL_RESULT')
        Write-Host "WACK overall $overall, partial $($root.GetAttribute('PARTIAL_RUN')), version $($root.GetAttribute('VERSION'))"
        $tests = @($reportXml.SelectNodes("//*[local-name()='RESULT']"))
        # WACK marks the process-launch heuristic OPTIONAL for Desktop Bridge.
        # Preserve its finding in the report. Only the reviewed advisory can be
        # non-blocking, and only with a successful overall required-test result.
        $blocking = 0
        foreach ($test in $tests) {
            $parent = $test.ParentNode
            $result = $test.InnerText.Trim()
            $title = $parent.SelectSingleNode('./NAME|./TITLE|./TEST_NAME')
            Write-Host "WACK $result $($parent.LocalName) $($parent.GetAttribute('NAME')) $($title.InnerText)"
            if ($result -notmatch '^PASS(ED)?$') {
                $known = $parent.GetAttribute('OPTIONAL') -eq 'TRUE' -and $parent.GetAttribute('NAME') -eq 'Blocked executables'
                # A Server kit may be unable to read WindowsApps binaries. Keep
                # this diagnostic visible and require both manifest and live HWND
                # evidence on both versions. Never waive a required FAIL.
                $serverReadWarning = !$client -and $dpiChecks -eq 2 -and $overall -eq 'WARNING' -and
                    $result -eq 'WARNING' -and $parent.GetAttribute('NAME') -eq 'DPIAwarenessValidation' -and
                    $parent.OuterXml.Contains('Failed to process the binary')
                if ($serverReadWarning) {
                    Write-Host '::warning::Server WACK could not process the DPI binary. Both runtime checks passed. Retest on a Windows client.'
                } elseif ($known) {
                    Write-Host '::warning::WACK optional Blocked executables finding. Review launch targets for Windows S mode.'
                } else {
                    $blocking++
                }
                $snippet = $parent.OuterXml
                $snippet = $snippet.Replace($env:USERPROFILE, '[runner]').Replace($env:GITHUB_WORKSPACE, '[repo]')
                Write-Host ('Diagnostic: ' + $snippet.Substring(0,[Math]::Min(3500,$snippet.Length)))
            }
        }
        $tests | Group-Object InnerText | ForEach-Object {Write-Host 'WACK summary' $_.Name $_.Count}
        if ($run.ExitCode -ne 0 -or !$tests.Count -or $root.GetAttribute('PARTIAL_RUN') -ne 'FALSE' -or
            $overall -notin 'PASS','WARNING' -or $blocking -or !($tests | Where-Object { $_.InnerText -eq 'PASS' })) {
            throw 'Check WACK findings'
        }
        if ($overall -eq 'WARNING') { Write-Warning 'WACK has advisories, review the diagnostics before submission' }
        if (!$client) { Write-Host '::notice::Server results are diagnostic only. Verify on a Windows client.' }
    } else {
        throw 'Windows App Certification Kit missing from the CI image'
    }
} finally {
    try {
        Get-AppxPackage -Name $name | Remove-AppxPackage
    } finally {
        if (Test-Path $trusted) { Remove-Item -LiteralPath $trusted }
        Remove-Item -LiteralPath "Cert:\CurrentUser\My\$($cert.Thumbprint)" -DeleteKey
        if ($cer -and (Test-Path -LiteralPath $cer)) {Remove-Item -LiteralPath $cer}
    }
}
if (Get-AppxPackage -Name $name) { throw 'Package remained installed' }
Write-Host 'Test package and temporary signing material removed'
