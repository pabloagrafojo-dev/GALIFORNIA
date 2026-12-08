@echo off
rem Medicion de GALIFORNIA con NVIDIA Nsight Systems, SIN tocar el juego: nada se inyecta en el motor.
rem Se mide todo el sistema desde fuera: hilos y nucleos (muestreo de CPU y cambios de contexto),
rem la cola de la tarjeta y sus esperas (WDDM) y, si la tarjeta lo permite, sus contadores (GPU metrics).
rem Uso: 1) abre GALIFORNIA.exe como siempre y entra en tu partida.  2) doble clic aqui (pide administrador).
rem Mide 120 s (2 min) mientras juegas; el juego sigue abierto despues. El informe queda en mediciones\ y en SQLite.
setlocal
net session >nul 2>&1
if errorlevel 1 (
  powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
  exit /b
)
set R=%~dp0..\
set NSYS=
for /f "delims=" %%N in ('dir /b /s "%ProgramFiles%\NVIDIA Corporation\nsys.exe" 2^>nul ^| findstr /i /c:"Nsight Systems" ^| findstr /i "target-windows-x64"') do set "NSYS=%%N"
if not defined NSYS (
  echo No encuentro Nsight Systems. Instalalo desde https://developer.nvidia.com/nsight-systems/get-started
  pause
  exit /b 1
)
tasklist /fi "imagename eq neon-engine.exe" | findstr /i "neon-engine.exe" >nul
if errorlevel 1 (
  echo El juego no esta en marcha. Abre GALIFORNIA.exe, entra en tu partida y vuelve a abrir medir.cmd.
  pause
  exit /b 1
)
for /f %%T in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmmss"') do set T=%%T
set OUT=%R%mediciones\nsys-%T%
mkdir "%R%mediciones" 2>nul
cd /d "%R%"
echo Nsight: %NSYS%
rem Sin programa al que seguir, nsys en Windows no respeta --duration (2-dic: 20 min en "Collecting data..." y Ctrl+C no guarda nada).
rem Por eso sigue a un programa que solo espera 120 s: al acabar este, nsys para y guarda. Al juego no lo toca.
echo Midiendo 2 minutos (todo el sistema, sin tocar el juego). Despues tarda unos minutos en montar el informe: NO cierres esta ventana ni pulses Ctrl+C hasta que diga Hecho.
"%NSYS%" profile --trace=wddm --wddm-additional-events=true --wddm-memory-trace=false --sample=system-wide --cpuctxsw=system-wide --sampling-frequency=100 --gpu-metrics-devices=all --gpu-metrics-frequency=200 --output="%OUT%" powershell -NoProfile -Command "Start-Sleep -Seconds 120" > "%OUT%.txt" 2>&1
if not exist "%OUT%.nsys-rep" (
  echo No se pudieron leer los contadores de la tarjeta; repito sin ellos, otros 2 min.
  "%NSYS%" profile --trace=wddm --wddm-additional-events=true --wddm-memory-trace=false --sample=system-wide --cpuctxsw=system-wide --sampling-frequency=100 --output="%OUT%" powershell -NoProfile -Command "Start-Sleep -Seconds 120" >> "%OUT%.txt" 2>&1
)
if not exist "%OUT%.nsys-rep" (
  echo.
  echo LA MEDICION HA FALLADO. Motivo:
  type "%OUT%.txt"
  echo fallo > "%OUT%.done"
  echo Avisa a Claude: mediciones\nsys-%T%.txt
  pause
  exit /b 1
)
echo Exportando a SQLite (solo hilos, nucleos, tarjeta y colas)...
"%NSYS%" export --type sqlite --force-overwrite=true --tables="SCHED_EVENTS,ThreadNames,StringIds,PROCESSES,GPU_METRICS,TARGET_INFO_.*,WDDM_.*,ANALYSIS_.*,ENUM_.*,META_DATA_.*" --output="%OUT%.sqlite" "%OUT%.nsys-rep"
echo listo > "%OUT%.done"
echo Hecho. Avisa a Claude: mediciones\nsys-%T%.sqlite
pause
