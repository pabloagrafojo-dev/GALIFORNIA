@echo off
rem Prueba 3 (R36, 3-dic): cola de relecturas de texturas cada 64 fotogramas en vez de 256 (VACA_RECHECK_TAIL=64).
rem Una textura que el juego cambia tarde se ve vieja como mucho unos 4 s en vez de unos 17 s. Coste estimado:
rem unos 0,2 ms por fotograma. Toda la partida con 64: comparar con la prueba 1 (cola de 256), por el mismo sitio.
rem Uso: doble clic (en vez de GALIFORNIA.exe), entra en la partida y juega unos 5 minutos.
set VACA_RECHECK_TAIL=64
start "" "%~dp0..\GALIFORNIA.exe"
