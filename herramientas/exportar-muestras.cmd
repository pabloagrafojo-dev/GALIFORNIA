@echo off
rem MUESTRAS: exporta del informe de Nsight mas reciente las muestras de CPU (que funcion corria en cada
rem hilo), para ver en que se va el tiempo de los traductores. No hace falta el juego.
rem (Copia de exportar-medicion.cmd con otras tablas.) Si nsys lo permite, solo las tablas que analiza Claude
rem (hilos, nucleos, tarjeta y colas), que es mucho mas ligero que todo el informe.
rem --tables: lista separada por comas (patrones POSIX basicos: "|" no es "o"; asi salio vacio el 2-dic).
setlocal
net session >nul 2>&1
if errorlevel 1 (
  powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
  exit /b
)
set R=%~dp0..\
set M=%R%mediciones
set NSYS=
for /f "delims=" %%N in ('dir /b /s "%ProgramFiles%\NVIDIA Corporation\nsys.exe" 2^>nul ^| findstr /i /c:"Nsight Systems" ^| findstr /i "target-windows-x64"') do set "NSYS=%%N"
if not defined NSYS (
  echo No encuentro Nsight Systems.
  pause
  exit /b 1
)
set REP=
for /f "delims=" %%F in ('dir /b /o:d "%M%\*.nsys-rep"') do set "REP=%%~nF"
if not defined REP (
  echo No hay ningun informe .nsys-rep en mediciones.
  pause
  exit /b 1
)
echo Informe: %M%\%REP%.nsys-rep
"%NSYS%" export --help > "%M%\nsys-export-ayuda.txt" 2>&1
set OUT=%M%\%REP%-muestras.sqlite
findstr /c:"--tables" "%M%\nsys-export-ayuda.txt" >nul
if errorlevel 1 (
  echo Esta version no filtra tablas: exporto el informe entero, tarda mas.
  "%NSYS%" export --type sqlite --force-overwrite=true --output="%OUT%" "%M%\%REP%.nsys-rep"
) else (
  echo Exportando las muestras de CPU...
  "%NSYS%" export --type sqlite --force-overwrite=true --tables="COMPOSITE_EVENTS,SAMPLING_CALLCHAINS,ThreadNames,StringIds,PROCESSES,TARGET_INFO_.*,ANALYSIS_.*,ENUM_.*,META_DATA_.*" --output="%OUT%" "%M%\%REP%.nsys-rep"
)
set SIZE=0
if exist "%OUT%" for %%A in ("%OUT%") do set SIZE=%%~zA
if not "%SIZE%"=="0" (
  echo listo > "%M%\%REP%-muestras.done"
  echo Hecho. Avisa a Claude.
) else (
  echo LA EXPORTACION HA FALLADO: copia a Claude lo que pone arriba.
)
pause
