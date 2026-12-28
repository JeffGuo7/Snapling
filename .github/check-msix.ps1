# Windows PowerShell 5.1 on a fresh hosted runner. No Store credentials or artifacts.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -cne 'JeffGuo7/Snapling' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Requires an isolated GitHub-hosted Windows machine'
}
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
        $exe = Join-Path $app.InstallLocation 'snapling.exe'
        if ((Get-FileHash $exe).Hash -ne $report.payloadSHA256.'snapling.exe') { throw 'Invalid installed binary' }
        if ($sentinel -and (Get-Content -LiteralPath $sentinel) -ne 'persist') { throw 'Upgrade lost local state' }
        $local = Join-Path $env:LOCALAPPDATA "Packages\$($app.PackageFamilyName)\LocalState"
        $proc = Start-Process -FilePath $exe -ArgumentList '--background' -PassThru -WindowStyle Hidden
        try {
            Start-Sleep -Seconds 3
            if ($proc.HasExited -or !(Test-Path -LiteralPath $local)) { throw 'App did not start with a local folder' }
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
        $run = Start-Process -FilePath $wack -ArgumentList "test -packagefullname $($app.PackageFullName) -reportoutputpath ""$xml""" -WindowStyle Hidden -PassThru
        if (!$run.WaitForExit(300000)) { $run.Kill(); Write-Warning 'WACK timed out' }
        Write-Host "WACK exit code $($run.ExitCode)"
        if (Test-Path $xml) {
            [xml]$reportXml = Get-Content -Raw -LiteralPath $xml
            $root = $reportXml.DocumentElement
            $root.ChildNodes | ForEach-Object { Write-Host $_.Name $_.GetAttribute('RESULT') }
            $failed = $reportXml.SelectNodes("//*[@RESULT='FAIL' or @RESULT='FAILED']")
            foreach ($item in $failed) {Write-Host 'Review' $item.Name $item.GetAttribute('NAME')}
            if ($failed.Count) {throw 'WACK reported failures'}
        } else {
            Write-Warning 'No WACK report on runner. A separate client check is required.'
        }
        if (!$client) { Write-Host '::notice::Server results are diagnostic only. Verify on a Windows client.' }
    } else {
        Write-Host '::notice::Run the Windows App Certification Kit separately on a Windows client.'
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
