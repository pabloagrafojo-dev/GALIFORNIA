@echo off
rem GALIFORNIA: la fabrica de verificacion. Lint de codificacion + tests del lanzador (y del engine con --engine).
rem Uso: herramientas\verificar.cmd [--engine]. Resultado: herramientas\verificar.log y verificar.done ("<ok> <fallos>"; 0 fallos = bien).
setlocal
set H=%~dp0
set R=%~dp0..
if "%~1"=="--engine" (
    python "%H%verificar.py" --engine
) else (
    python "%H%verificar.py"
)
exit /b %ERRORLEVEL%
