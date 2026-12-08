@echo off
rem Cache global de vistas ENCENDIDA (sin A/B) para una primera prueba de humo.
rem Si el juego se ve mal, cierra y arranca GALIFORNIA.exe normal: la cache esta apagada por defecto.
set VACA_VIEW_CACHE=1
start "" "%~dp0..\GALIFORNIA.exe"
