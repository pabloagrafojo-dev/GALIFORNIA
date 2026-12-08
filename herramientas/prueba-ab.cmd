@echo off
rem A/B en caliente (Ronda GALIFORNIA, 2-dic; revisado R36, 3-dic): abre GALIFORNIA con VACA_AB para que el motor
rem alterne un interruptor cada 30 s en la misma partida y apunte los tiempos de cada fase en el registro.
rem Ahora: VACA_LIST_HOLDS (la lista guarda las texturas de sus tablas). Va APAGADO por defecto desde 211108
rem (el jugador vio el pelo peor con el); este A/B es para mirar si el pelo cambia al cambiar de fase.
rem A/B 201108: traduccion 10,22 -> 9,20 us por llamada (-10 %), unos -10 ms por fotograma a igual trabajo.
rem En la linea de FPS: "F<n>: LIST_HOLDS" encendido, "F<n>: -" apagado (cambia cada 30 s).
rem Uso: doble clic (en vez de GALIFORNIA.exe), entra en la partida, quedate cerca de un personaje y juega
rem unos 5 minutos. Apunta en que fase (F<n>) ves el pelo peor, si lo ves.
set VACA_AB=30,VACA_LIST_HOLDS
start "" "%~dp0..\GALIFORNIA.exe"
