$Qemu = "C:\Users\victus\qemu\qemu-system-x86_64.exe"
$Kernel = "dist\holaos-kernel-x86_64.elf"
$DiskImg = "dist\hola_disk.img"

$QemuArgs = @(
    "-kernel", $Kernel,
    "-netdev", "user,id=net0",
    "-device", "virtio-net-pci,netdev=net0",
    "-serial", "tcp:127.0.0.1:44450,server,nowait",
    "-display", "none"
)
if (Test-Path $DiskImg) {
    $QemuArgs += @("-drive", "file=$DiskImg,format=raw,if=virtio")
}

$proc = Start-Process -FilePath $Qemu -ArgumentList $QemuArgs -PassThru
Start-Sleep -Seconds 3

$transcript = @()
try {
    $serialClient = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 44450)
    $sStream = $serialClient.GetStream()
    $sStream.ReadTimeout = 500
    $sWriter = New-Object System.IO.StreamWriter($sStream)
    $sReader = New-Object System.IO.StreamReader($sStream)

    function Drain-Serial($waitMs = 600) {
        $deadline = (Get-Date).AddMilliseconds($waitMs)
        while ((Get-Date) -lt $deadline) {
            try {
                while ($sStream.DataAvailable) {
                    $line = $sReader.ReadLine()
                    if ($null -eq $line) { break }
                    $script:transcript += $line
                }
            } catch {}
            Start-Sleep -Milliseconds 50
        }
    }

    function Send-Cmd($cmd, $waitMs = 700) {
        $sWriter.WriteLine($cmd)
        $sWriter.Flush()
        Drain-Serial $waitMs
    }

    Drain-Serial 1800
    Send-Cmd "acpi" 700
    Send-Cmd "service" 700
    Send-Cmd "whoami" 500
    Send-Cmd "recovery" 900
    Send-Cmd "update status" 700
    Send-Cmd "pkg install hello-elf" 900
    Send-Cmd "pkg run hello-elf" 900
    Send-Cmd "pkg rm hello-elf" 700
    Send-Cmd "ping 10.0.2.2" 1800
    Send-Cmd "spawn pf" 1600
    Send-Cmd "diag" 2400

    $serialClient.Close()
} catch {
    Write-Error "Serial connection failed: $_"
}

if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
$transcript | Out-File "scripts\regression_last.log" -Encoding utf8
Write-Host "Regression suite captured $($transcript.Count) lines."

$joined = $transcript -join "`n"
$checks = @(
    @{ Name = "ACPI RSDP/MADT/FADT"; Pattern = "RSDP: found=true" },
    @{ Name = "ServiceManager"; Pattern = "vfs_svc" },
    @{ Name = "Capabilities"; Pattern = "caps=0x1F" },
    @{ Name = "Recovery Check"; Pattern = "HOLA Recovery & Integrity Check" },
    @{ Name = "Update & Channel"; Pattern = "active_slot=A" },
    @{ Name = "Pkg Install"; Pattern = "Installed Hello Ring3" },
    @{ Name = "Pkg Run"; Pattern = "Hello" },
    @{ Name = "Pkg Remove"; Pattern = "Removed" },
    @{ Name = "ICMP Ping"; Pattern = "10.0.2.2" },
    @{ Name = "Ring3 Fault Isolation"; Pattern = "Page Fault" },
    @{ Name = "Kernel Diagnostics"; Pattern = "diag" }
)

$failed = 0
foreach ($c in $checks) {
    if ($joined -match [regex]::Escape($c.Pattern)) {
        Write-Host "[PASS] $($c.Name)" -ForegroundColor Green
    } else {
        Write-Host "[FAIL] $($c.Name) (missing '$($c.Pattern)')" -ForegroundColor Red
        $failed++
    }
}
if ($failed -gt 0) { exit 1 }
