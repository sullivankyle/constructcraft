<#
.SYNOPSIS
  Builds the Microsoft Store package of ConstructCraft (.msix, or .msixupload for Partner Center).

.DESCRIPTION
  Stages constructcraft.exe, ccad.exe, the documents, the sample project and the logos
  (packaging/windows/msix/Assets), fills packaging/windows/msix/AppxManifest.xml.in, indexes
  the logos into resources.pri (makepri) and packs it all (makeappx, which validates the
  manifest). The package is not signed: the Store signs what is uploaded. A `.msixupload`
  output is the .msix in a ZIP archive, what Partner Center takes.

  makeappx and makepri come from the Windows SDK: -SdkBin, or the newest
  "Windows Kits\10\bin\<version>\x64" under Program Files (x86).

  Run from anywhere (paths are taken from this script's repository):

    pwsh packaging/windows/build-msix.ps1 -Version 1.2.3 -BinDir target/release `
      -IdentityName 12345Example.ConstructCraft -Publisher "CN=ConstructCraft Test" `
      -PublisherDisplayName "ConstructCraft" -OutFile dist/constructcraft.msixupload

  See packaging/windows/msix/README.md.
#>
[CmdletBinding()]
param(
    # The release version: 1.2.3 or v1.2.3; a -pre or +build suffix is left out.
    [Parameter(Mandatory)] [string]$Version,
    # The folder with constructcraft.exe and ccad.exe.
    [Parameter(Mandatory)] [string]$BinDir,
    # Partner Center > the app > Product identity: Package/Identity/Name.
    [Parameter(Mandatory)] [string]$IdentityName,
    # Package/Identity/Publisher: the whole "CN=..." string.
    [Parameter(Mandatory)] [string]$Publisher,
    # Package/Properties/PublisherDisplayName.
    [Parameter(Mandatory)] [string]$PublisherDisplayName,
    # The package to write: .msix or .msixupload.
    [Parameter(Mandatory)] [string]$OutFile,
    # The folder of makeappx.exe and makepri.exe (found in the Windows SDK when not given).
    [string]$SdkBin
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$msixDir = Join-Path $PSScriptRoot 'msix'

# The interface's languages (assets/i18n/*.ftl), as BCP-47 tags; the first is the default.
$languages = 'en-US', 'pt-BR', 'es', 'fr', 'de', 'it', 'lo', 'pl', 'uk-UA', 'ru', 'zh-TW', 'zh-CN', 'ja'

# The Store wants Major.Minor.Build.0 (the fourth part is reserved for it).
function ConvertTo-PackageVersion([string]$text) {
    $core = ($text.Trim() -replace '^[vV]', '') -replace '[-+].*$', ''
    if ($core -notmatch '^(\d+)\.(\d+)\.(\d+)$') { throw "version '$text' is not Major.Minor.Patch" }
    foreach ($part in $Matches[1..3]) {
        if ([int64]$part -gt 65535) { throw "version '$text': each part must be at most 65535" }
    }
    "$([int64]$Matches[1]).$([int64]$Matches[2]).$([int64]$Matches[3]).0"
}

function Find-SdkBin {
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $found = Get-ChildItem $kits -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^\d+(\.\d+){3}$' -and (Test-Path (Join-Path $_.FullName 'x64\makeappx.exe')) } |
        Sort-Object { [version]$_.Name } -Descending |
        Select-Object -First 1
    if (-not $found) { throw "makeappx.exe not found under $kits (install the Windows SDK or pass -SdkBin)" }
    Join-Path $found.FullName 'x64'
}

# Run an SDK tool; its (long) output is shown only when it fails.
function Invoke-Tool([string]$exe, [string[]]$arguments) {
    $output = & $exe @arguments 2>&1
    if ($LASTEXITCODE -ne 0) {
        $output | Where-Object { "$_".Trim() } | ForEach-Object { Write-Host $_ }
        throw "$(Split-Path $exe -Leaf) failed (exit code $LASTEXITCODE)"
    }
}

$packageVersion = ConvertTo-PackageVersion $Version
if (-not $SdkBin) { $SdkBin = Find-SdkBin }
$makeappx = Join-Path $SdkBin 'makeappx.exe'
$makepri = Join-Path $SdkBin 'makepri.exe'
foreach ($tool in $makeappx, $makepri) {
    if (-not (Test-Path -LiteralPath $tool)) { throw "$tool not found" }
}
$OutFile = [IO.Path]::GetFullPath($OutFile, (Get-Location).Path)
$upload = $OutFile.EndsWith('.msixupload', [StringComparison]::OrdinalIgnoreCase)
if (-not $upload -and -not $OutFile.EndsWith('.msix', [StringComparison]::OrdinalIgnoreCase)) {
    throw "the output must be a .msix or a .msixupload: $OutFile"
}

$work = Join-Path ([IO.Path]::GetTempPath()) "constructcraft-msix-$PID"
$layout = Join-Path $work 'layout'
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Force (Join-Path $layout 'examples'), (Join-Path $layout 'Assets') | Out-Null
try {
    # The files the MSI installs, in the same places.
    foreach ($exe in 'constructcraft.exe', 'ccad.exe') {
        $path = Join-Path $BinDir $exe
        if (-not (Test-Path -LiteralPath $path)) { throw "$path not found" }
        Copy-Item -LiteralPath $path $layout
    }
    foreach ($doc in 'README.md', 'README.pt-BR.md', 'CHANGELOG.md') { Copy-Item (Join-Path $repo $doc) $layout }
    Copy-Item (Join-Path $repo 'LICENSE') (Join-Path $layout 'LICENSE.txt')
    Copy-Item (Join-Path $repo 'examples\casa_simples.ccad') (Join-Path $layout 'examples')
    Copy-Item (Join-Path $msixDir 'Assets\*.png') (Join-Path $layout 'Assets')

    $escape = { param($s) [System.Security.SecurityElement]::Escape($s) }
    $values = @{
        '@IDENTITY_NAME@'          = & $escape $IdentityName
        '@PUBLISHER@'              = & $escape $Publisher
        '@PUBLISHER_DISPLAY_NAME@' = & $escape $PublisherDisplayName
        '@VERSION@'                = $packageVersion
        '@LANGUAGES@'              = ($languages | ForEach-Object { "    <Resource Language=`"$_`" />" }) -join "`r`n"
    }
    $manifest = Get-Content -Raw (Join-Path $msixDir 'AppxManifest.xml.in')
    foreach ($key in $values.Keys) { $manifest = $manifest.Replace($key, $values[$key]) }
    if ($manifest -match '@[A-Z_]+@') { throw "the manifest template has an unfilled value: $($Matches[0])" }
    [xml]$manifest | Out-Null
    $manifestPath = Join-Path $layout 'AppxManifest.xml'
    [IO.File]::WriteAllText($manifestPath, $manifest, (New-Object System.Text.UTF8Encoding $false))

    # resources.pri: lets Windows pick the logo for each size (scale-*, targetsize-*).
    $priconfig = Join-Path $work 'priconfig.xml'
    Invoke-Tool $makepri @('createconfig', '/cf', $priconfig, '/dq', 'en-US', '/pv', '10.0.0', '/o')
    # One resources.pri: no split by scale or language (that is for bundles).
    [xml]$config = Get-Content -Raw $priconfig
    foreach ($node in @($config.SelectNodes('//packaging'))) { [void]$node.ParentNode.RemoveChild($node) }
    $config.Save($priconfig)
    Invoke-Tool $makepri @('new', '/pr', $layout, '/cf', $priconfig, '/mn', $manifestPath,
        '/of', (Join-Path $layout 'resources.pri'), '/o')

    $msix = if ($upload) { Join-Path $work ([IO.Path]::ChangeExtension((Split-Path $OutFile -Leaf), '.msix')) } else { $OutFile }
    New-Item -ItemType Directory -Force (Split-Path $OutFile) | Out-Null
    Invoke-Tool $makeappx @('pack', '/d', $layout, '/p', $msix, '/o')
    if ($upload) {
        $zip = Join-Path $work 'upload.zip'
        Compress-Archive -LiteralPath $msix -DestinationPath $zip -Force
        Move-Item -LiteralPath $zip $OutFile -Force
    }
    "Built $OutFile (ConstructCraft $packageVersion, $IdentityName)"
} finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
