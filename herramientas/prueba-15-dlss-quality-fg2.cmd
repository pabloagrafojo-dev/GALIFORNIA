@echo off
rem Prueba 15 (5-dic): baseline DLSS Quality + FG 2x, SIN cache de vistas.
rem Sirve para ver si con la GPU descargada se llega a 30 FPS y para comparar con la cache.
set VACA_DLSS_MODE=quality
set VACA_FRAMEGEN=1
set VACA_FRAMEGEN_X=2
set VACA_VIEW_CACHE=0
start "" "%~dp0..\GALIFORNIA.exe"
