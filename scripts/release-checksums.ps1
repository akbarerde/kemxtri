<#
.SYNOPSIS
  Publishes the SHA-256 digest of a built installer next to it.
.DESCRIPTION
  The installer is unsigned and promoted manually, so the digest file is
  the identity binding between the built artifact and what operators
  download. Upload the .exe and its .sha256 together to the GitHub
  release, and verify downloads against the .sha256 before installing:

    Get-FileHash .\KEMXTRI.Studio_0.1.0_x64-setup.exe -Algorithm SHA256
.EXAMPLE
  .\scripts\release-checksums.ps1 -InstallerPath 'target\release\bundle\nsis\KEMXTRI Studio_0.1.0_x64-setup.exe'
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$InstallerPath
)

$ErrorActionPreference = 'Stop'
$resolved = (Resolve-Path -LiteralPath $InstallerPath).Path
$hash = (Get-FileHash -LiteralPath $resolved -Algorithm SHA256).Hash.ToLowerInvariant()
$line = "$hash  $(Split-Path -Leaf $resolved)"
$digestPath = "$resolved.sha256"
Set-Content -LiteralPath $digestPath -Value $line -Encoding ascii
Write-Output $line
Write-Output "Wrote $digestPath"
