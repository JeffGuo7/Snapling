$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    npm ci --ignore-scripts --no-audit --no-fund
    if ($LASTEXITCODE) { throw 'Could not install icon build dependencies' }
    npm run render
    if ($LASTEXITCODE) { throw 'Icon rendering failed' }
} finally {
    Pop-Location
}
