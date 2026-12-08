@echo off
rem Prueba 19 (5-dic): plan de segunda cola de GPU con la configuracion buena.
rem Solo mide y planea; no cambia la imagen. Sirve para ver cuanto computo podria
rem ir a otra cola y cuantas esperas costaria.
set VACA_DLSS_MODE=quality
set VACA_FRAMEGEN=1
set VACA_FRAMEGEN_X=2
set VACA_VIEW_CACHE=1
set VACA_VIEW_CACHE_MAX_TEXELS=1048576
set VACA_ASYNC_QUEUE=plan
start "" "%~dp0..\GALIFORNIA.exe"
