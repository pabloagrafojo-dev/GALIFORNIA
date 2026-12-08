@echo off
rem Detector visual de fogonazos. Uso: doble clic; reproduce el fogonazo.
rem Lee la pantalla y guarda brillo.csv + PNG de los picos en mediciones\fogonazos-<fecha>.
setlocal
cd /d "%~dp0"
set SEG=%~1
if "%SEG%"=="" set SEG=120
start "" /min python "%~dp0capturar-fogonazos.py" %SEG% 8
