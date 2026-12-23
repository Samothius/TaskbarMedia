# Regenerate the Microsoft Store tiles in store\Assets from assets\app-icon.svg.
#
#   .\build-tiles.ps1            # rewrite every tile in store\Assets
#   .\build-tiles.ps1 -Preview   # also write store\tiles-preview.png (contact sheet on grey)
#
# Icon renders come straight from the SVG via Inkscape (crisp at each pixel size); composition
# and the "Taskbar Media" wordmark use GDI+ with the app's own Inter SemiBold face. Needs
# Inkscape (same install the app icon uses - set $env:INKSCAPE to override) and Windows PowerShell.
param(
    [switch]$Preview
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = Split-Path -Parent $root
$svg = Join-Path $repo "assets\app-icon.svg"
$assets = Join-Path $root "Assets"
$fontFile = Join-Path $repo "rust\assets\fonts\Inter-SemiBold.ttf"
if (-not (Test-Path $svg)) { throw "missing $svg" }
if (-not (Test-Path $fontFile)) { throw "missing $fontFile" }

$inkscape = @($env:INKSCAPE, "C:\Program Files\Inkscape\bin\inkscape.exe", "C:\Program Files\Inkscape\bin\inkscape.com") |
    Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $inkscape) { throw "Inkscape not found - set `$env:INKSCAPE" }

$BG = [System.Drawing.Color]::FromArgb(21, 23, 26)      # #15171A (manifest BackgroundColor)
$FG = [System.Drawing.Color]::FromArgb(238, 242, 244)   # #EEF2F4 wordmark
$GLOW = [System.Drawing.Color]::FromArgb(40, 47, 62)    # #282F3E soft halo behind the icon

# ---- icon renders (Inkscape, cached per pixel size) ---------------------------------------

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("tbm-tiles-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmp | Out-Null
$iconCache = @{}
function Get-Icon([int]$size) {
    if ($iconCache.ContainsKey($size)) { return $iconCache[$size] }
    $png = Join-Path $tmp "icon_$size.png"
    & $inkscape $svg --export-type=png "--export-width=$size" --export-background-opacity=0 "--export-filename=$png" | Out-Null
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $png)) { throw "Inkscape failed for ${size}px" }
    $iconCache[$size] = [System.Drawing.Image]::FromFile($png)
    return $iconCache[$size]
}

# ---- GDI+ helpers -------------------------------------------------------------------------

$fonts = New-Object System.Drawing.Text.PrivateFontCollection
$fonts.AddFontFile($fontFile)
$semi = $fonts.Families[0]

function New-Graphics([System.Drawing.Bitmap]$bmp) {
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAlias
    return $g
}

function New-Tile([int]$w, [int]$h, [System.Drawing.Color]$bg) {
    $bmp = New-Object System.Drawing.Bitmap($w, $h, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = New-Graphics $bmp
    $g.Clear($bg)
    return @{ bmp = $bmp; g = $g }
}

function Add-Icon($g, [int]$size, [int]$x, [int]$y) {
    $img = Get-Icon $size
    $g.DrawImage($img, $x, $y, $size, $size)
}

# Soft radial halo behind the icon: the app icon is very dark at its bottom edge, so without a
# slightly lighter backdrop the squircle would melt into the #15171A tile.
function Add-Glow($g, [int]$cx, [int]$cy, [int]$radius) {
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddEllipse(($cx - $radius), ($cy - $radius), (2 * $radius), (2 * $radius))
    $br = New-Object System.Drawing.Drawing2D.PathGradientBrush($path)
    $br.CenterPoint = New-Object System.Drawing.PointF($cx, $cy)
    $br.CenterColor = $GLOW
    $br.SurroundColors = @($BG)
    $old = $g.SmoothingMode
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.FillPath($br, $path)
    $g.SmoothingMode = $old
    $br.Dispose()
    $path.Dispose()
}

function New-RoundRect([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $r * 2
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc(($x + $w - $d), $y, $d, $d, 270, 90)
    $p.AddArc(($x + $w - $d), ($y + $h - $d), $d, $d, 0, 90)
    $p.AddArc($x, ($y + $h - $d), $d, $d, 90, 90)
    $p.CloseFigure()
    return $p
}

# Text as a GraphicsPath so ink bounds (not line boxes) can be positioned exactly.
function Get-TextPath([string]$text, [single]$em) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $fmt = [System.Drawing.StringFormat]::GenericTypographic.Clone()
    $p.AddString($text, $semi, [int][System.Drawing.FontStyle]::Regular, $em, (New-Object System.Drawing.PointF(0, 0)), $fmt)
    return $p
}

function Move-Path($p, [single]$dx, [single]$dy) {
    $m = New-Object System.Drawing.Drawing2D.Matrix
    $m.Translate($dx, $dy)
    $p.Transform($m)
    $m.Dispose()
    return $p
}

# Draws text so that its ink box top-left (left) or ink-box centre (cx) lands on the target.
function Add-Text($g, [string]$text, [single]$em, [single]$x, [single]$y, $brush, [switch]$CenterX) {
    $p = Get-TextPath $text $em
    $b = $p.GetBounds()
    $tx = if ($CenterX) { $x - ($b.X + $b.Width / 2) } else { $x - $b.X }
    $p = Move-Path $p $tx ($y - $b.Y)
    $g.FillPath($brush, $p)
    $p.Dispose()
}

function Save-Tile($tile, [string]$name) {
    $tile.g.Dispose()
    $w = $tile.bmp.Width
    $h = $tile.bmp.Height
    $path = Join-Path $assets $name
    $tile.bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $tile.bmp.Dispose()
    Write-Host ("  {0}  {1}x{2}" -f $name, $w, $h)
}

$brush = New-Object System.Drawing.SolidBrush($FG)
$platedBrush = New-Object System.Drawing.SolidBrush($BG)

# ---- square tiles: dark tile, icon centred ------------------------------------------------

function New-SquareTile([int]$w, [int]$icon) {
    $t = New-Tile $w $w $BG
    $off = [int][Math]::Round(($w - $icon) / 2.0)
    Add-Glow $t.g ($w / 2) ($w / 2) ([int]($icon * 0.86))
    Add-Icon $t.g $icon $off $off
    return $t
}

Write-Host "Tiles -> $assets"
Save-Tile (New-SquareTile 150 99) "Square150x150Logo.png"
Save-Tile (New-SquareTile 310 204) "Square310x310Logo.png"
Save-Tile (New-SquareTile 310 170) "LargeTile.png"

# ---- wide tile: icon left, wordmark stacked in two lines -----------------------------------

$t = New-Tile 310 150 $BG
Add-Glow $t.g 70 75 72
Add-Icon $t.g 84 28 33
$line1 = "Taskbar"; $line2 = "Media"
$probe = Get-TextPath $line1 24
$size = 24 * 95.0 / $probe.GetBounds().Width     # "Taskbar" ink 95 px wide in the old tile
$probe.Dispose()
Add-Text $t.g $line1 $size 131 59 $brush
Add-Text $t.g $line2 $size 131 86 $brush
Save-Tile $t "Wide310x150Logo.png"

# ---- splash screen: icon above, single centred wordmark ------------------------------------

$t = New-Tile 620 300 $BG
Add-Glow $t.g 310 122 103
Add-Icon $t.g 120 250 62
$text = "Taskbar Media"
$probe = Get-TextPath $text 30
$size = 30 * 197.0 / $probe.GetBounds().Width
$probe.Dispose()
Add-Text $t.g $text $size 310 206 $brush -CenterX
Save-Tile $t "SplashScreen.png"

# ---- app-list icons: full-bleed (Store/44) and the targetsize set ---------------------------

foreach ($pair in @(@("StoreLogo.png", 50), @("Square44x44Logo.png", 44))) {
    $t = New-Tile $pair[1] $pair[1] ([System.Drawing.Color]::FromArgb(0, 0, 0, 0))
    Add-Icon $t.g $pair[1] 0 0
    Save-Tile $t $pair[0]
}

# targetsize-N: plated = rounded #15171A plate with the icon inset; unplated = icon alone.
foreach ($n in 16, 24, 32, 48, 64, 256) {
    $t = New-Tile $n $n ([System.Drawing.Color]::FromArgb(0, 0, 0, 0))
    $plate = New-RoundRect 0 0 $n $n ([single]($n * 0.18))
    $t.g.FillPath($platedBrush, $plate)
    $plate.Dispose()
    $inset = [int][Math]::Round($n * 0.86)
    if ($inset -lt 1) { $inset = $n }
    $off = [int][Math]::Round(($n - $inset) / 2.0)
    Add-Icon $t.g $inset $off $off
    Save-Tile $t ("Square44x44Logo.targetsize-$n.png")

    $t = New-Tile $n $n ([System.Drawing.Color]::FromArgb(0, 0, 0, 0))
    Add-Icon $t.g $n 0 0
    Save-Tile $t ("Square44x44Logo.targetsize-${n}_altform-unplated.png")
}

# ---- optional contact sheet for a quick look -------------------------------------------------

if ($Preview) {
    $sheet = New-Object System.Drawing.Bitmap(1010, 700)
    $g = New-Graphics $sheet
    $g.Clear([System.Drawing.Color]::FromArgb(74, 74, 74))
    $items = @(
        @("Square310x310Logo.png", 310, 310, 10, 10),
        @("Square150x150Logo.png", 150, 150, 334, 10),
        @("LargeTile.png", 150, 150, 498, 10),
        @("StoreLogo.png", 50, 50, 662, 10),
        @("Square44x44Logo.png", 44, 44, 726, 10),
        @("Square44x44Logo.targetsize-48.png", 48, 48, 662, 76),
        @("Square44x44Logo.targetsize-48_altform-unplated.png", 48, 48, 726, 76),
        @("Square44x44Logo.targetsize-32.png", 32, 32, 662, 138),
        @("Square44x44Logo.targetsize-32_altform-unplated.png", 32, 32, 726, 138),
        @("Square44x44Logo.targetsize-24.png", 24, 24, 662, 184),
        @("Square44x44Logo.targetsize-24_altform-unplated.png", 24, 24, 726, 184),
        @("Square44x44Logo.targetsize-16.png", 16, 16, 662, 222),
        @("Square44x44Logo.targetsize-16_altform-unplated.png", 16, 16, 726, 222),
        @("Square44x44Logo.targetsize-64.png", 64, 64, 820, 250),
        @("Square44x44Logo.targetsize-64_altform-unplated.png", 64, 64, 900, 250),
        @("Wide310x150Logo.png", 310, 150, 334, 180),
        @("SplashScreen.png", 470, 227, 334, 350)
    )
    foreach ($it in $items) {
        $img = [System.Drawing.Image]::FromFile((Join-Path $assets $it[0]))
        $g.DrawImage($img, $it[3], $it[4], $it[1], $it[2])
        $img.Dispose()
    }
    $g.Dispose()
    $out = Join-Path $root "tiles-preview.png"
    $sheet.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
    $sheet.Dispose()
    Write-Host "preview -> $out"
}

foreach ($img in $iconCache.Values) { $img.Dispose() }
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "done"
