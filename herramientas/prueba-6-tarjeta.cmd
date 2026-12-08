@echo off
rem Prueba 6 (R38, 3-dic): la tarjeta y el hilo de envio, en fases de 30 s en la misma partida.
rem Dos interruptores, 4 combinaciones que se repiten cada 2 min (fase 0: los dos apagados; 1: barreras;
rem 2: pasos en la tarjeta; 3: los dos). En la linea de FPS: "F<n>: NARROW_BARRIERS CARD_STEPS" o "F<n>: -".
rem  - VACA_NARROW_BARRIERS: barreras mas estrechas entre trabajos de la tarjeta (hoy va al 90% ocupada
rem    pero a media potencia: trabaja a trozos). Se midio cuando mandaba el procesador (sin efecto); ahora no.
rem  - VACA_CARD_STEPS: pasos de copia hechos en la tarjeta (hoy encendido). Sospechoso de fallos de
rem    texturas y parpadeos (ronda 7d): mira si el sol, la carretera o lo cercano cambian con la fase.
rem Juega 8 min por el mismo sitio y apunta la etiqueta F<n> cuando veas algo raro.
set VACA_AB=30,VACA_NARROW_BARRIERS,VACA_CARD_STEPS
start "" "%~dp0..\GALIFORNIA.exe"
