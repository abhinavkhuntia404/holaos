# Launch QEMU with Monitor and Serial, capture Dark Mode, switch to Light Mode, and capture Light Mode
$Qemu = "C:\Users\victus\qemu\qemu-system-x86_64.exe"
$Proc = Start-Process -FilePath $Qemu -ArgumentList "-kernel dist/holaos-kernel-x86_64.elf -monitor tcp:127.0.0.1:4444,server,nowait -serial tcp:127.0.0.1:5555,server,nowait -display none" -PassThru
Start-Sleep -Seconds 2

try {
    # 1. Connect to Serial COM1
    $SerialClient = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 5555)
    $SerialStream = $SerialClient.GetStream()
    $SerialWriter = New-Object System.IO.StreamWriter($SerialStream)

    # Run help and uptime in dark mode
    $SerialWriter.WriteLine("help")
    $SerialWriter.Flush()
    Start-Sleep -Milliseconds 600

    $SerialWriter.WriteLine("uptime")
    $SerialWriter.Flush()
    Start-Sleep -Milliseconds 600

    # 2. Connect to Monitor and capture dark mode screenshot
    $MonClient = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 4444)
    $MonStream = $MonClient.GetStream()
    $MonWriter = New-Object System.IO.StreamWriter($MonStream)

    $MonWriter.WriteLine("screendump dist/desktop_dark.ppm")
    $MonWriter.Flush()
    Start-Sleep -Milliseconds 800

    # 3. Switch to Light Mode via terminal command
    $SerialWriter.WriteLine("theme light")
    $SerialWriter.Flush()
    Start-Sleep -Milliseconds 800

    # 4. Capture light mode screenshot
    $MonWriter.WriteLine("screendump dist/desktop_light.ppm")
    $MonWriter.Flush()
    Start-Sleep -Milliseconds 800

    $MonWriter.WriteLine("quit")
    $MonWriter.Flush()

    $MonClient.Close()
    $SerialClient.Close()
} catch {
    Write-Host "Error during interactive capture: $_"
}

$Proc.WaitForExit(4000)
if (-not $Proc.HasExited) {
    Stop-Process -Id $Proc.Id -Force
}
