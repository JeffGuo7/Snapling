# Package a transparent master PNG as a Windows multi-resolution ICO.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$source = [System.Drawing.Bitmap]::FromFile((Join-Path $PSScriptRoot 'swift.png'))
$sizes = 16,20,24,32,40,48,64,96,128,256
$frames = foreach($size in $sizes) {
    $img = [System.Drawing.Bitmap]::new($size,$size,[System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($img)
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'Half'
    $g.CompositingMode = 'SourceCopy'
    $g.DrawImage($source,0,0,$size,$size)
    $g.Dispose()
    $ms = [System.IO.MemoryStream]::new()
    $img.Save($ms,[System.Drawing.Imaging.ImageFormat]::Png)
    [pscustomobject]@{size=$size;bytes=$ms.ToArray()}
    $ms.Dispose()
    $img.Dispose()
}
$source.Dispose()
$out = [System.IO.BinaryWriter]::new([System.IO.File]::Create((Join-Path $PSScriptRoot 'snapling.ico')))
try {
    $out.Write([uint16]0)
    $out.Write([uint16]1)
    $out.Write([uint16]$frames.Count)
    $offset = 6 + 16*$frames.Count
    foreach($item in $frames) {
        $out.Write([byte]($item.size%256))
        $out.Write([byte]($item.size%256))
        $out.Write([uint16]0)
        $out.Write([uint16]1)
        $out.Write([uint16]32)
        $out.Write([uint32]$item.bytes.Length)
        $out.Write([uint32]$offset)
        $offset += $item.bytes.Length
    }
    foreach($item in $frames){$out.Write([byte[]]$item.bytes)}
} finally {$out.Dispose()}
