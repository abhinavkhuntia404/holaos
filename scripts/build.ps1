# HOLA OS Reproducible Build Script (PowerShell)
# Architecture: x86_64 Long Mode Bare-Metal
# Targets: Rust no_std Kernel + Freestanding C Subsystem

param (
    [switch]$Release = $true
)

$ErrorActionPreference = "Stop"

$RootDir = Resolve-Path "$PSScriptRoot\.."
Set-Location $RootDir

Write-Host "=======================================================" -ForegroundColor Cyan
Write-Host "            HOLA OS Build Automation                   " -ForegroundColor Cyan
Write-Host "=======================================================" -ForegroundColor Cyan

# 1. Locate Compilers & Toolchains
$Cargo = "C:\Users\victus\.cargo\bin\cargo.exe"
if (-not (Test-Path $Cargo)) {
    $Cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
}
if (-not $Cargo) {
    Write-Error "Cargo was not found in PATH or standard location."
}

$Tcc = "C:\Users\victus\tcc\tcc\tcc.exe"
if (-not (Test-Path $Tcc)) {
    $Tcc = (Get-Command tcc -ErrorAction SilentlyContinue).Source
}
if (-not $Tcc) {
    Write-Error "Tiny C Compiler (TCC) was not found."
}

$LlvmAr = "C:\Users\victus\.rustup\toolchains\stable-x86_64-pc-windows-msvc\lib\rustlib\x86_64-pc-windows-msvc\bin\llvm-ar.exe"
if (-not (Test-Path $LlvmAr)) {
    $LlvmAr = "C:\Users\victus\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\llvm-ar.exe"
}
if (-not (Test-Path $LlvmAr)) {
    $LlvmAr = (Get-Command llvm-ar -ErrorAction SilentlyContinue).Source
}
if (-not $LlvmAr) {
    Write-Error "llvm-ar was not found."
}

# 2. Compile Freestanding C Subsystem
Write-Host "[1/3] Compiling C subsystem with TCC..." -ForegroundColor Yellow
if (-not (Test-Path "target")) {
    New-Item -ItemType Directory -Path "target" | Out-Null
}

& $Tcc -c kernel/src/c_src/hola_c.c -o target/hola_c.o
if ($LASTEXITCODE -ne 0) {
    Write-Error "Failed to compile C source file."
}

# 3. Archive C object file into libcpart.a
Write-Host "[2/3] Archiving C object into target/libcpart.a..." -ForegroundColor Yellow
& $LlvmAr rcs target/libcpart.a target/hola_c.o
if ($LASTEXITCODE -ne 0) {
    Write-Error "Failed to create C static library."
}

# 4. Compile Rust Kernel Binary
$ProfileFlag = if ($Release) { "--release" } else { "" }
$ProfileName = if ($Release) { "release" } else { "debug" }

Write-Host "[3/3] Compiling Rust bare-metal kernel ($ProfileName profile)..." -ForegroundColor Yellow
if ($ProfileFlag) {
    & $Cargo build --package kernel --target x86_64-unknown-none $ProfileFlag --offline
} else {
    & $Cargo build --package kernel --target x86_64-unknown-none --offline
}

if ($LASTEXITCODE -ne 0) {
    Write-Error "Kernel compilation failed."
}

$KernelBin = "target/x86_64-unknown-none/$ProfileName/kernel"
if (Test-Path $KernelBin) {
    if (-not (Test-Path "dist")) {
        New-Item -ItemType Directory -Path "dist" | Out-Null
    }
    Copy-Item $KernelBin -Destination "dist/holaos-kernel-x86_64.elf" -Force
    $Hash = (Get-FileHash -Path "dist/holaos-kernel-x86_64.elf" -Algorithm SHA256).Hash
    "$Hash  holaos-kernel-x86_64.elf" | Out-File -FilePath "dist/CHECKSUMS.sha256" -Encoding ascii
    Write-Host "`n=======================================================" -ForegroundColor Green
    Write-Host " BUILD SUCCESSFUL" -ForegroundColor Green
    Write-Host " Kernel Binary: dist/holaos-kernel-x86_64.elf" -ForegroundColor Green
    Write-Host " SHA-256:       $Hash" -ForegroundColor Green
    Write-Host "=======================================================" -ForegroundColor Green
} else {
    Write-Error "Kernel binary not found at $KernelBin"
}

