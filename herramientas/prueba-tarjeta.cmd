@echo off
rem Prueba del bloque de 185 MB en la tarjeta (2-dic, VACA_PORT_CARD=1): el bloque del juego vive en la memoria de la tarjeta;
rem al empezar cada envio la tarjeta copia de su sitio solo lo que la CPU escribio, y lo que escribe la tarjeta no vuelve al PC
rem (salvo los trozos que lee la CPU, una vez por fotograma). Mirar: que arranque, ecos o siluetas en lo que se mueve, cosas congeladas.
rem Solo en esta prueba: GALIFORNIA.exe normal sigue con el bloque en el PC.
set VACA_AB=
set VACA_PORT_CARD=1
start "" "%~dp0..\GALIFORNIA.exe"
