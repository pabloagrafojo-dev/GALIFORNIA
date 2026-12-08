@echo off
rem Prueba 4 (R36, 3-dic): A/B de VACA_LIST_AFFINITY. Cada 30 s el motor alterna "cada lista del juego en su hilo
rem de siempre" (la cache de vistas del hilo sirve de un fotograma al siguiente) y el reparto de siempre.
rem Solo ayuda si el juego usa la misma lista para el mismo trabajo en cada fotograma: el registro lo dice
rem (lineas "lists with a home thread" y vistas "taken from an earlier list").
rem En la linea de FPS: "F<n>: LIST_AFFINITY" encendido, "F<n>: -" apagado (cambia cada 30 s).
rem Uso: doble clic (en vez de GALIFORNIA.exe), entra en la partida y juega unos 5 minutos.
set VACA_AB=30,VACA_LIST_AFFINITY
start "" "%~dp0..\GALIFORNIA.exe"
