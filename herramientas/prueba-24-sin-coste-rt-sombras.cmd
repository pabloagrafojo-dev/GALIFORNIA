@echo off
rem Prueba 24 (7-dic): dejar fuera UN pase que solo sirve al trazado de rayos, que esta apagado.
rem CS_ShadowTileBalanceRTCost (7b2c3c1db2298f44): reparte el coste de las sombras trazadas por zonas de pantalla.
rem Es el pase suelto que mas tarjeta gasta: 1,5 ms por fotograma (perfil del 7-dic, 20:25).
rem Si las sombras se ven igual, se gana ese tiempo. Si fallan (desaparecen, parpadean, manchas), se descarta.
rem Solo vale para esta partida; no cambia ajustes ni cache. Jugar 3 minutos mirando sombras de dia y de noche.
set VACA_LEAVE_OUT=7b2c3c1db2298f44
start "" "%~dp0..\GALIFORNIA.exe"
