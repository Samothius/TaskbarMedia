# Build the Microsoft Store package (MSIX) for Taskbar Media.
#
#   .\build-msix.ps1                                   # placeholder identity, unsigned (local validation only)
#   .\build-msix.ps1 -IdentityName "12345Samothius.TaskbarMedia" -Publisher "CN=ABCD..."   # real submission build
#   .\build-msix.ps1 -Sign                             # + self-signed dev cert so it installs on this PC
#
# -IdentityName / -Publisher are the two values Partner Center shows under
#   Product management > Product identity (after the app name is reserved).
# Submission packages must be built with those real values (and do NOT need -Sign:
# the Store re-signs the package during certification).
param(
    [string]$Version = "3.7.0.0",
    [string]$IdentityName = "Samothius.TaskbarMedia",
    [string]$Publisher = "CN=Samothius",
    [switch]$Sign,
    [string]$SignCert = "",
    [string]$SignPass = "TaskbarMediaDev"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = Split-Path -Parent $root
$exe = Join-Path $repo "dist\TaskbarMedia.exe"
if (-not (Test-Path $exe)) { throw "dist\TaskbarMedia.exe not found - run cargo build --release and copy it to dist\ first" }

$kits = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Directory |
    Where-Object { Test-Path (Join-Path $_.FullName "x64\makeappx.exe") } |
    Sort-Object Name -Descending | Select-Object -First 1
if (-not $kits) { throw "Windows SDK (makeappx.exe) not found" }
$makeappx = Join-Path $kits.FullName "x64\makeappx.exe"
$signtool = Join-Path $kits.FullName "x64\signtool.exe"

$stage = Join-Path $root "stage"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage | Out-Null
New-Item -ItemType Directory -Path (Join-Path $stage "Assets") | Out-Null
New-Item -ItemType Directory -Path (Join-Path $root "out") -Force | Out-Null

# manifest with the requested identity + version
$manifest = Get-Content (Join-Path $root "AppxManifest.xml") -Raw
$manifest = $manifest -replace 'Name="Samothius\.TaskbarMedia"', "Name=`"$IdentityName`""
$manifest = $manifest -replace 'Publisher="CN=Samothius"', "Publisher=`"$Publisher`""
# Only the Identity Version — MinVersion/MaxVersionTested must stay untouched
# (a bare Version="..." pattern also matches inside MinVersion="..." and breaks the upload).
$manifest = $manifest -replace '(?<![A-Za-z])Version="[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+"', "Version=`"$Version`""
Set-Content (Join-Path $stage "AppxManifest.xml") $manifest -Encoding UTF8

Copy-Item $exe (Join-Path $stage "TaskbarMedia.exe")
Copy-Item (Join-Path $root "Assets\*") (Join-Path $stage "Assets") -Recurse

$msix = Join-Path $root "out\TaskbarMedia_${Version}_x64.msix"
& $makeappx pack /d $stage /p $msix /o
if ($LASTEXITCODE -ne 0) { throw "makeappx failed" }
Write-Host "Packed $msix"

if ($Sign) {
    if (-not $SignCert) {
        # Throwaway dev certificate: subject must equal the manifest Publisher.
        $subj = if ($Publisher -like "CN=*") { $Publisher } else { "CN=$Publisher" }
        $cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq $subj } |
            Sort-Object NotAfter -Descending | Select-Object -First 1
        if (-not $cert) {
            $cert = New-SelfSignedCertificate -Type Custom -Subject $subj `
                -KeyUsage DigitalSignature -FriendlyName "Taskbar Media dev signing" `
                -CertStoreLocation "Cert:\CurrentUser\My" `
                -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
        }
        $SignCert = Join-Path $root "dev-cert.pfx"
        $pwd = ConvertTo-SecureString -String $SignPass -Force -AsPlainText
        Export-PfxCertificate -Cert $cert -FilePath $SignCert -Password $pwd | Out-Null
        # trust the public cert so the package can be installed on this machine
        Export-Certificate -Cert $cert -FilePath (Join-Path $root "dev-cert.cer") | Out-Null
        Import-Certificate -FilePath (Join-Path $root "dev-cert.cer") -CertStoreLocation "Cert:\CurrentUser\TrustedPeople" | Out-Null
    }
    & $signtool sign /fd SHA256 /f $SignCert /p $SignPass $msix
    if ($LASTEXITCODE -ne 0) { throw "signtool failed" }
    Write-Host "Signed $msix (dev cert)"
}

Write-Host ""
Write-Host "Identity used:"
Write-Host "  Name      = $IdentityName"
Write-Host "  Publisher = $Publisher"
Write-Host "  Version   = $Version"
