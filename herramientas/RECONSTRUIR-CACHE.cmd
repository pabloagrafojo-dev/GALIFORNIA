@echo off
setlocal
cd /d "%~dp0"
rem Reconstruir la cache: renombra la actual (no la borra) y deja una vacia.
rem Cierra el juego antes. Despues pulsa Ajustes -> Actualizar cache de shaders.
tasklist /fi "imagename eq neon-engine.exe" | findstr /i "neon-engine.exe" >nul
if not errorlevel 1 (
  echo Cierra el juego antes de reconstruir la cache.
  pause
  exit /b 1
)
for /f %%T in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmmss"') do set STAMP=%%T
if exist cache (
  ren cache "cache-antes-%STAMP%"
  echo Cache anterior guardada como cache-antes-%STAMP%.
)
mkdir cache 2>nul
echo Cache vacia preparada. Abre GALIFORNIA.exe y pulsa "Actualizar cache de shaders".
pause
