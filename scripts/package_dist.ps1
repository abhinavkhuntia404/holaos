# HOLA OS 5.0 Distribution Packaging & Verification Script
$ErrorActionPreference = "Stop"

Write-Host "[1/4] Building HOLA OS Kernel (Release, x86_64-unknown-none)..." -ForegroundColor Cyan
& "C:\Users\victus\.cargo\bin\cargo.exe" build --package kernel --target x86_64-unknown-none --release --offline
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[2/4] Updating dist/holaos-kernel-x86_64.elf..." -ForegroundColor Cyan
Copy-Item "target\x86_64-unknown-none\release\kernel" "dist\holaos-kernel-x86_64.elf" -Force

Write-Host "[3/4] Generating SHA-256 Checksums..." -ForegroundColor Cyan
$artifacts = @(
    "holaos-kernel-x86_64.elf",
    "hola_disk.img",
    "HOLA_OS_User_Guide.pdf",
    "run.ps1",
    "run.bat",
    "run.sh"
)
$lines = @()
foreach ($a in $artifacts) {
    $p = Join-Path "dist" $a
    if (Test-Path $p) {
        $hash = (Get-FileHash $p -Algorithm SHA256).Hash
        $lines += "$hash  $a"
    }
}
$lines | Out-File "dist\CHECKSUMS.sha256" -Encoding ascii
Get-Content "dist\CHECKSUMS.sha256"

Write-Host "[4/4] Running Automated QEMU Regression Suite..." -ForegroundColor Cyan
powershell -ExecutionPolicy Bypass -File .\scripts\regression_suite.ps1
