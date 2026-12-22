# Capture high-resolution screenshot from QEMU monitor
$Qemu = "C:\Users\victus\qemu\qemu-system-x86_64.exe"
$Proc = Start-Process -FilePath $Qemu -ArgumentList "-kernel dist/holaos-kernel-x86_64.elf -monitor tcp:127.0.0.1:4444,server,nowait -display none -serial null" -PassThru
Start-Sleep -Seconds 2

try {
    $Client = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 4444)
    $Stream = $Client.GetStream()
    $Writer = New-Object System.IO.StreamWriter($Stream)
    $Writer.WriteLine("screendump dist/desktop.ppm")
    $Writer.Flush()
    Start-Sleep -Seconds 1
    $Writer.WriteLine("quit")
    $Writer.Flush()
    $Client.Close()
} catch {
    Write-Host "Failed to connect to monitor: $_"
}

$Proc.WaitForExit(5000)
if (-not $Proc.HasExited) {
    Stop-Process -Id $Proc.Id -Force
}

