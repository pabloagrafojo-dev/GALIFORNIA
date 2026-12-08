@echo off
rem Vuelve al motor anterior al prototipo de cache de vistas (R39d, 3-dic 15:41).
rem Cierra GALIFORNIA antes de ejecutarlo. No toca GALIFORNIA.exe ni los datos.
setlocal
set R=%~dp0..
if not exist "%R%\runtime\neon-engine.antes-view-cache.exe" (
  echo No encuentro runtime\neon-engine.antes-view-cache.exe
  exit /b 1
)
copy /y "%R%\runtime\neon-engine.antes-view-cache.exe" "%R%\runtime\neon-engine.exe"
if errorlevel 1 (
  echo No se pudo copiar; cierra GALIFORNIA y reintenta.
  exit /b 1
)
echo Restaurado el neon-engine.exe anterior al prototipo.
