@echo off
rem Prueba 16 (5-dic): DLSS Quality + FG 2x + cache de vistas cerca.
rem La comparacion directa contra prueba-15 (sin cache).
set VACA_DLSS_MODE=quality
set VACA_FRAMEGEN=1
set VACA_FRAMEGEN_X=2
set VACA_VIEW_CACHE=1
set VACA_VIEW_CACHE_MAX_TEXELS=1048576
start "" "%~dp0..\GALIFORNIA.exe"
