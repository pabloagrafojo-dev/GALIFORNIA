@echo off
rem Prueba 2 (R36, 3-dic): A/B de VACA_SLOT_CHUNKS en la misma partida. Cada 30 s el motor alterna las ranuras
rem dinamicas por trozos (cada hilo toma un trozo entero y no pelea por el cerrojo del monton dinamico) y las de
rem siempre. En 220457 los hilos esperaban ese cerrojo unos 15 ms por fotograma (sumando los 8). El A/B de 140318
rem salio igual porque el TLS caro se comia la ganancia; con fast_local hay que volver a medirlo.
rem En la linea de FPS: "F<n>: SLOT_CHUNKS" encendido, "F<n>: -" apagado (cambia cada 30 s).
rem Uso: doble clic (en vez de GALIFORNIA.exe), entra en la partida y juega unos 5 minutos.
set VACA_AB=30,VACA_SLOT_CHUNKS
start "" "%~dp0..\GALIFORNIA.exe"
