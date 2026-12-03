param(
    [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9.-]{3,50}$')][string]$IdentityName,
    [Parameter(Mandatory)][ValidateNotNullOrEmpty()][string]$Publisher,
    [Parameter(Mandatory)][ValidateNotNullOrEmpty()][string]$PublisherDisplayName,
    [ValidatePattern('^\d+\.\d+\.\d+\.0$')][string]$Version = '0.1.0.0',
    [string]$Executable = 'target/x86_64-pc-windows-msvc/release/gitcanvas.exe',
    [string]$Notices = 'target/notices/THIRD_PARTY_NOTICES.txt',
    [string]$Output = 'GitCanvas-x64.msix'
)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path $Executable).Path
$makeAppx = Get-Command MakeAppx.exe -ErrorAction SilentlyContinue
if ($makeAppx) {
    $makeAppxPath = $makeAppx.Source
} else {
    $sdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $makeAppxPath = (Get-ChildItem $sdk -Filter MakeAppx.exe -Recurse |
        Where-Object { $_.Directory.Name -eq 'x64' -and $_.Directory.Parent.Name -match '^\d+(\.\d+){3}$' } |
        Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
        Select-Object -First 1).FullName
}
if (!$makeAppxPath) { throw 'Install the Windows SDK with MakeAppx.exe.' }
$stage = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
try {
    New-Item -ItemType Directory $stage, (Join-Path $stage 'Assets') | Out-Null
    Copy-Item $exe (Join-Path $stage 'GitCanvas.exe')
    Copy-Item (Resolve-Path $Notices).Path (Join-Path $stage 'THIRD_PARTY_NOTICES.txt')
    Copy-Item (Join-Path $PSScriptRoot 'store-assets\*.png') (Join-Path $stage 'Assets')
    [xml]$manifest = Get-Content -Raw (Join-Path $PSScriptRoot 'AppxManifest.xml')
    $manifest.Package.Identity.SetAttribute('Name', $IdentityName)
    $manifest.Package.Identity.SetAttribute('Publisher', $Publisher)
    $manifest.Package.Identity.SetAttribute('Version', $Version)
    $manifest.Package.Properties.PublisherDisplayName = $PublisherDisplayName
    $manifest.Save((Join-Path $stage 'AppxManifest.xml'))
    & $makeAppxPath pack /d $stage /p $Output /o
    if ($LASTEXITCODE -ne 0) { throw "MakeAppx failed with exit code $LASTEXITCODE." }
} finally {
    Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
}
