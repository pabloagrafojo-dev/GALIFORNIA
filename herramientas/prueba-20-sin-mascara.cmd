@echo off
rem Prueba 20 (7-dic): arboles SIN la mascara de fundido de niveles de detalle.
rem VACA_SAMPLE_MASK=0: los dos niveles se dibujan enteros, sin punteado (como antes de la mascara).
rem Si los arboles dejan de parpadear asi, la causa esta en como se emula la mascara
rem (los pases solo de profundidad no la aplican). Los demas ajustes, los de los menus.
set VACA_SAMPLE_MASK=0
start "" "%~dp0..\GALIFORNIA.exe"
