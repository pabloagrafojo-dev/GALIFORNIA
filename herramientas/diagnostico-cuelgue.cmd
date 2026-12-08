@echo off
rem GALIFORNIA: tras un cuelgue o reinicio del equipo, reune lo que Windows apunto de el.
rem Solo LEE (registro de eventos, lista de volcados, estado de la tarjeta y memoria en uso).
rem Deja el resultado en logs\diag-cuelgue-FECHA-HORA.txt, que se lee desde el chat.
setlocal
for /f %%i in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmmss"') do set T=%%i
set "OUT=%~dp0..\logs\diag-cuelgue-%T%.txt"
echo Reuniendo datos, tarda unos segundos...
powershell -NoProfile -Command "'== ARRANQUE DE WINDOWS Y HORA DE AHORA' | Out-File -Encoding utf8 $env:OUT; (Get-CimInstance Win32_OperatingSystem).LastBootUpTime | Out-File -Append -Encoding utf8 $env:OUT; Get-Date | Out-File -Append -Encoding utf8 $env:OUT"
powershell -NoProfile -Command "'== SISTEMA: criticos, errores y avisos de 3 dias (energia, tarjeta, hardware, disco)' | Out-File -Append -Encoding utf8 $env:OUT; Get-WinEvent -FilterHashtable @{LogName='System'; Level=1,2,3; StartTime=(Get-Date).AddDays(-3)} -ErrorAction SilentlyContinue | Where-Object { $_.ProviderName -match 'Kernel-Power|nvlddmkm|WHEA|Display|EventLog|SystemErrorReporting|volmgr|Kernel-Boot|disk|stornvme|Ntfs' } | Sort-Object TimeCreated | Format-List TimeCreated, ProviderName, Id, LevelDisplayName, Message | Out-File -Append -Encoding utf8 -Width 300 $env:OUT"
powershell -NoProfile -Command "'== APLICACION: informes de error de 3 dias (LiveKernelEvent, pantalla azul, el motor)' | Out-File -Append -Encoding utf8 $env:OUT; Get-WinEvent -FilterHashtable @{LogName='Application'; Id=1000,1001,1002; StartTime=(Get-Date).AddDays(-3)} -ErrorAction SilentlyContinue | Where-Object { $_.Message -match 'LiveKernelEvent|BlueScreen|neon-engine|GALIFORNIA|nvlddmkm' } | Sort-Object TimeCreated | Format-List TimeCreated, ProviderName, Id, Message | Out-File -Append -Encoding utf8 -Width 300 $env:OUT"
powershell -NoProfile -Command "'== VOLCADOS DE WINDOWS (los 15 ultimos; vacio si no hay o no deja verlos)' | Out-File -Append -Encoding utf8 $env:OUT; Get-ChildItem 'C:\Windows\LiveKernelReports','C:\Windows\Minidump' -Recurse -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 15 FullName, Length, LastWriteTime | Format-Table -AutoSize | Out-File -Append -Encoding utf8 -Width 300 $env:OUT"
powershell -NoProfile -Command "'== TARJETA AHORA (nvidia-smi)' | Out-File -Append -Encoding utf8 $env:OUT; nvidia-smi --query-gpu=name,driver_version,temperature.gpu,power.draw,pcie.link.gen.current,pcie.link.width.current,pcie.link.width.max --format=csv 2>&1 | Out-File -Append -Encoding utf8 $env:OUT"
powershell -NoProfile -Command "'== MEMORIA: los 10 programas que mas ocupan ahora (MB)' | Out-File -Append -Encoding utf8 $env:OUT; Get-Process | Sort-Object WorkingSet64 -Descending | Select-Object -First 10 Name, @{n='MB';e={[int]($_.WorkingSet64/1MB)}} | Format-Table -AutoSize | Out-File -Append -Encoding utf8 $env:OUT"
echo.
echo Hecho: %OUT%
echo Ya puedes cerrar esta ventana y avisar en el chat.
pause
