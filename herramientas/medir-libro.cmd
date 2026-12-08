@echo off
rem Medicion del "libro" (2-dic): cuanto de lo que el juego manda cada fotograma es identico a lo de 1-3 fotogramas antes
rem (listas enteras, mismas llamadas con otros datos, llamadas sueltas, dibujos con su estado). Solo cuenta.
rem Ademas, en todas las partidas, el registro ya apunta los vatios de la tarjeta (NVML) cada 5 s.
rem Uso: doble clic, entra en la partida y quedate en la escena de siempre unos 3 minutos; luego cierra.
set VACA_AB=
set VACA_THIN_REPEAT=1
start "" "%~dp0..\GALIFORNIA.exe"
