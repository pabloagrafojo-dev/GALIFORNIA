@echo off
rem Recupera una medicion de Nsight cuyo informe no se llego a montar (ventana cerrada o Ctrl+C
rem mientras ponia "Generating ... .qdstrm" o el [1/1] de porcentajes): los datos en bruto quedan en
rem %LOCALAPPDATA%\nsys-%USERNAME%\*.qdstrm. Este script toma el mas reciente, lo convierte en
rem mediciones\nsys-recuperada-<fecha>.nsys-rep y lo exporta a SQLite. Tarda: deja la ventana abierta.
setlocal
net session >nul 2>&1
if errorlevel 1 (
  powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
  exit /b
)
set R=%~dp0..\
set NSYS=
for /f "delims=" %%N in ('dir /b /s "%ProgramFiles%\NVIDIA Corporation\nsys.exe" 2^>nul ^| findstr /i /c:"Nsight Systems" ^| findstr /i "target-windows-x64"') do set "NSYS=%%N"
set IMP=
for /f "delims=" %%N in ('dir /b /s "%ProgramFiles%\NVIDIA Corporation\QdstrmImporter.exe" 2^>nul ^| findstr /i /c:"Nsight Systems"') do set "IMP=%%N"
if not defined IMP (
  echo No encuentro QdstrmImporter.exe dentro de Nsight Systems.
  pause
  exit /b 1
)
set Q=
for /f "delims=" %%F in ('powershell -NoProfile -Command "Get-ChildItem -Path $env:LOCALAPPDATA -Filter *.qdstrm -Recurse -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1 -ExpandProperty FullName"') do set "Q=%%F"
if not defined Q (
  echo No queda ningun .qdstrm en %LOCALAPPDATA%: los datos en bruto se borraron. Habra que repetir la medicion.
  pause
  exit /b 1
)
for /f %%T in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmmss"') do set T=%%T
set OUT=%R%mediciones\nsys-recuperada-%T%
echo Datos en bruto: %Q%
dir "%Q%"
echo Convirtiendo (puede tardar 15-30 min; no cierres esta ventana)...
"%IMP%" -i "%Q%" > "%OUT%.txt" 2>&1
set "REP=%Q:.qdstrm=.nsys-rep%"
if exist "%REP%" move /y "%REP%" "%OUT%.nsys-rep" >> "%OUT%.txt" 2>&1
if not exist "%OUT%.nsys-rep" (
  echo.
  echo LA RECUPERACION HA FALLADO. Motivo:
  type "%OUT%.txt"
  echo fallo > "%OUT%.done"
  pause
  exit /b 1
)
echo Exportando a SQLite...
"%NSYS%" export --type sqlite --output="%OUT%.sqlite" "%OUT%.nsys-rep" >> "%OUT%.txt" 2>&1
echo listo > "%OUT%.done"
echo Hecho. Avisa a Claude: mediciones\nsys-recuperada-%T%.sqlite
pause
