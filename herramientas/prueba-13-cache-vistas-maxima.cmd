@echo off
rem Prueba 13c (5-dic): cache al maximo para medir el techo de FPS, con mas riesgo visual.
rem Admision inmediata (sin esperar 2 fotogramas) y sin tope de tamano de textura.
set VACA_VIEW_CACHE=1
set VACA_VIEW_CACHE_MIN_FRAMES=1
set VACA_VIEW_CACHE_MAX_TEXELS=0
start "" "%~dp0..\GALIFORNIA.exe"
