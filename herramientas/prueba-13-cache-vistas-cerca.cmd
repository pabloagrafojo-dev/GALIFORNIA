@echo off
rem Prueba 13b (5-dic): cache de vistas encendida y tope de textura mas bajo (proxy de cercania).
rem Prueba esto si la version normal aun deja halos en texturas grandes: solo cachea texturas de
rem hasta 1024x1024 texels (1.048.576), y deja pasar las grandes/nuevas.
set VACA_VIEW_CACHE=1
set VACA_VIEW_CACHE_MAX_TEXELS=1048576
start "" "%~dp0..\GALIFORNIA.exe"
