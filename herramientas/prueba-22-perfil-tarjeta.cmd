@echo off
rem Prueba 22 (7-dic): PERFIL de la tarjeta, pipeline a pipeline. No cambia nada del dibujo; es una medida.
rem VACA_CARD_METER_PIPELINES=1: el log dice cuantos ms de tarjeta gasta cada pipeline del juego por fotograma
rem (dos marcas de tiempo mas en cada cambio de pipeline: los FPS de esta partida salen algo mas bajos).
rem Jugar 4 minutos por la zona de siempre y cerrar. Lo demas, los ajustes de los menus.
set VACA_CARD_METER_PIPELINES=1
start "" "%~dp0..\GALIFORNIA.exe"
