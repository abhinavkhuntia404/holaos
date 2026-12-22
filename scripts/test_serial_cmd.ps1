# Automated acceptance test runner for HOLA OS Phase 2+3
param(
    [string]$Command = "help"
)

$Qemu = "C:\Users\victus\qemu\qemu-system-x86_64.exe"
$Proc = Start-Process -FilePath $Qemu -ArgumentList "-kernel dist/holaos-kernel-x86_64.elf -display none -serial tcp:127.0.0.1:5555,server,nowait" -PassThru
Start-Sleep -Seconds 2

try {
    $Client = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 5555)
    $Stream = $Client.GetStream()
    $Reader = New-Object System.IO.StreamReader($Stream)
    $Writer = New-Object System.IO.StreamWriter($Stream)

    # Send command
    $Writer.WriteLine($Command)
    $Writer.Flush()
    Start-Sleep -Seconds 1

    # Read output
    $buffer = New-Object char[] 4096
    $bytesRead = $Reader.Read($buffer, 0, 4096)
    if ($bytesRead -gt 0) {
        $output = New-Object string($buffer, 0, $bytesRead)
        Write-Host $output
    }

    $Writer.WriteLine("exit")
    $Writer.Flush()
    $Client.Close()
} catch {
    Write-Host "Error during serial test: $_"
}

$Proc.WaitForExit(4000)
if (-not $Proc.HasExited) {
    Stop-Process -Id $Proc.Id -Force
}

