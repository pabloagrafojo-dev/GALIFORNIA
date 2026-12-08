@echo off
rem Prueba 14 (5-dic): cache cerca + frame generation APAGADA, para ver si el fogonazo viene de FG.
rem Si con FG apagada desaparece, el fogonazo es de la generacion de fotogramas, no de la cache.
set VACA_VIEW_CACHE=1
set VACA_VIEW_CACHE_MAX_TEXELS=1048576
set VACA_FRAMEGEN=0
start "" "%~dp0..\GALIFORNIA.exe"
