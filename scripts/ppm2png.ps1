param(
    [string]$ppmPath = "dist/desktop.ppm",
    [string]$pngDist = "dist/desktop.png"
)
Add-Type -AssemblyName System.Drawing

$pngArtifact = "C:\Users\victus\.gemini\antigravity\brain\e169fb67-b880-4f6f-89c1-fa3dc2a2895c\" + [System.IO.Path]::GetFileName($pngDist)

$bytes = [System.IO.File]::ReadAllBytes($ppmPath)
$idx = 0
$newlines = 0
while ($newlines -lt 3 -and $idx -lt $bytes.Length) {
    if ($bytes[$idx] -eq 10) {
        $newlines++
    }
    $idx++
}

$bmp = New-Object System.Drawing.Bitmap(1024, 768, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
$rect = New-Object System.Drawing.Rectangle(0, 0, 1024, 768)
$bmpData = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::WriteOnly, $bmp.PixelFormat)
$ptr = $bmpData.Scan0
$pixels = New-Object byte[] (1024 * 768 * 3)

for ($i = 0; $i -lt (1024 * 768); $i++) {
    $pixels[$i * 3 + 2] = $bytes[$idx + $i * 3]
    $pixels[$i * 3 + 1] = $bytes[$idx + $i * 3 + 1]
    $pixels[$i * 3]     = $bytes[$idx + $i * 3 + 2]
}

[System.Runtime.InteropServices.Marshal]::Copy($pixels, 0, $ptr, $pixels.Length)
$bmp.UnlockBits($bmpData)

$bmp.Save($pngDist, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Save($pngArtifact, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Host "Screenshot saved to $pngDist and $pngArtifact"

