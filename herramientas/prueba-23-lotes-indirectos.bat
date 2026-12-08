@echo off
rem Prueba 23 (7-dic): dibujos indirectos SIN lotes, para ver si se va el parpadeo de arboles, sombras y luces.
rem VACA_INDIRECT_BATCH=0: los argumentos de cada dibujo indirecto se preparan justo antes de ejecutarlo.
rem Mas lento (se esperan 2-5 ms mas por fotograma). No cambia los ajustes de los menus: solo vale para esta partida.
rem Jugar 4 minutos por la zona de siempre mirando arboles, palmeras, sombras y luces.
set VACA_INDIRECT_BATCH=0
start "" "%~dp0..\GALIFORNIA.exe"
