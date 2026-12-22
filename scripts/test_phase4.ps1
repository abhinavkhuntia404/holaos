# Automated acceptance test runner for HOLA OS Phase 4 (Protected Multitasking & VMM)
$Qemu = "C:\Users\victus\qemu\qemu-system-x86_64.exe"
$Proc = Start-Process -FilePath $Qemu -ArgumentList "-kernel dist/holaos-kernel-x86_64.elf -display none -serial tcp:127.0.0.1:5555,server,nowait -monitor tcp:127.0.0.1:4444,server,nowait" -PassThru
Start-Sleep -Seconds 2

try {
    $Client = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 5555)
    $Stream = $Client.GetStream()
    $Reader = New-Object System.IO.StreamReader($Stream)
    $Writer = New-Object System.IO.StreamWriter($Stream)

    # 1. Test Diagnostics (IDT, PMM, VMM, C-FFI)
    $Writer.WriteLine("diag")
    $Writer.Flush()
    Start-Sleep -Milliseconds 800

    # 2. Test Process Table
    $Writer.WriteLine("ps")
    $Writer.Flush()
    Start-Sleep -Milliseconds 800

    # 3. Test Ring 3 User Process Spawning & Syscall
    $Writer.WriteLine("spawn")
    $Writer.Flush()
    Start-Sleep -Milliseconds 800

    # 4. Test Fault Isolation (User Page Fault)
    $Writer.WriteLine("spawn fault")
    $Writer.Flush()
    Start-Sleep -Milliseconds 800

    # 5. Capture Screenshot from QEMU monitor
    $MonClient = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 4444)
    $MonStream = $MonClient.GetStream()
    $MonWriter = New-Object System.IO.StreamWriter($MonStream)
    $MonWriter.WriteLine("screendump dist/desktop_phase4.ppm")
    $MonWriter.Flush()
    Start-Sleep -Milliseconds 800
    $MonWriter.WriteLine("quit")
    $MonWriter.Flush()
    $MonClient.Close()

    # Read all serial console output
    $buffer = New-Object char[] 8192
    $bytesRead = $Reader.Read($buffer, 0, 8192)
    if ($bytesRead -gt 0) {
        $output = New-Object string($buffer, 0, $bytesRead)
        Write-Host $output
    }

    $Writer.WriteLine("exit")
    $Writer.Flush()
    $Client.Close()
} catch {
    Write-Host "Error during Phase 4 test: $_"
}

$Proc.WaitForExit(4000)
if (-not $Proc.HasExited) {
    Stop-Process -Id $Proc.Id -Force
}

