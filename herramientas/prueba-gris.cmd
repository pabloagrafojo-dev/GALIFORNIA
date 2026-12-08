@echo off
rem Prueba del gris de espera (2-dic): el motor pinta en MAGENTA el relleno que pone mientras una textura
rem nueva no ha llegado a la tarjeta (normalmente gris, 13-60 por fotograma en el registro 154300).
rem Si los arboles lejanos parpadean en magenta, el parpadeo es ese relleno; si parpadean igual sin magenta, es otra cosa.
rem Solo es una prueba: al abrir GALIFORNIA.exe normal vuelve el gris.
set VACA_AB=
set VACA_NEUTRAL_MARK=1
start "" "%~dp0..\GALIFORNIA.exe"
