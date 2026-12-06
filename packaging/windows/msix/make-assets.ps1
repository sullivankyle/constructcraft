<#
.SYNOPSIS
  Regenerates the logo images of the Microsoft Store package (packaging/windows/msix/Assets)
  from the app icon (assets/icons/app-icon.png, 512x512).

.DESCRIPTION
  A one-off: run it again only when the app icon changes, and commit the PNGs. Windows only
  (System.Drawing). From the repository root:

    pwsh packaging/windows/msix/make-assets.ps1

  The names carry resource qualifiers (scale-100/200, targetsize-N, altform-unplated);
  build-msix.ps1 indexes them into the package's resources.pri with makepri, so Windows picks
  the size that fits each place (Start, taskbar, Store, file icons).
#>
[CmdletBinding()]
param(
    [string]$Source = (Join-Path $PSScriptRoot '..\..\..\assets\icons\app-icon.png'),
    [string]$OutDir = (Join-Path $PSScriptRoot 'Assets')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

# Draw the icon centered on a transparent canvas of $width x $height, scaled to $fraction of
# the canvas's shorter side.
function Write-Logo([System.Drawing.Image]$icon, [int]$width, [int]$height, [double]$fraction, [string]$name) {
    $bitmap = New-Object System.Drawing.Bitmap $width, $height, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        $g.Clear([System.Drawing.Color]::Transparent)
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
        $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
        $side = [int][Math]::Round([Math]::Min($width, $height) * $fraction)
        $x = [int][Math]::Floor(($width - $side) / 2)
        $y = [int][Math]::Floor(($height - $side) / 2)
        $attributes = New-Object System.Drawing.Imaging.ImageAttributes
        $attributes.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
        $rect = New-Object System.Drawing.Rectangle $x, $y, $side, $side
        $g.DrawImage($icon, $rect, 0, 0, $icon.Width, $icon.Height, [System.Drawing.GraphicsUnit]::Pixel, $attributes)
        $bitmap.Save((Join-Path $OutDir $name), [System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $g.Dispose()
        $bitmap.Dispose()
    }
}

New-Item -ItemType Directory -Force $OutDir | Out-Null
Get-ChildItem $OutDir -Filter *.png | Remove-Item
$icon = [System.Drawing.Image]::FromFile((Resolve-Path $Source))
try {
    foreach ($scale in 100, 200) {
        $f = $scale / 100
        # Start menu tile, taskbar and lists (the app list icon fills its square).
        Write-Logo $icon (44 * $f) (44 * $f) 1.0 "Square44x44Logo.scale-$scale.png"
        Write-Logo $icon (150 * $f) (150 * $f) 0.66 "Square150x150Logo.scale-$scale.png"
        Write-Logo $icon (310 * $f) (150 * $f) 0.66 "Wide310x150Logo.scale-$scale.png"
        Write-Logo $icon (50 * $f) (50 * $f) 1.0 "StoreLogo.scale-$scale.png"
    }
    # Exact sizes for the taskbar, title bar, Explorer and file icons, on no plate.
    foreach ($size in 16, 24, 32, 48, 256) {
        Write-Logo $icon $size $size 1.0 "Square44x44Logo.targetsize-$size.png"
        Write-Logo $icon $size $size 1.0 "Square44x44Logo.targetsize-${size}_altform-unplated.png"
    }
} finally {
    $icon.Dispose()
}
Get-ChildItem $OutDir -Filter *.png | Select-Object Name, Length
