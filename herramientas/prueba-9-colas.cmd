@echo off
rem Prueba 9 (R39, 3-dic): cuanto trabajo de computo del juego podria ir en una segunda cola de la tarjeta.
rem Solo mide y planea: todo sigue en la cola de siempre, la imagen y los FPS no cambian.
rem En la consola ese computo va a la vez que el dibujo; aqui va todo en fila (Nsight 09:42: computo asincrono 1,2 %%,
rem SM emitiendo 13 %%, 220 W). El registro dira cuantos envios irian a la otra cola y cuantas esperas costaria.
rem Uso: juega 3 minutos en la escena de siempre (calle, de dia) y cierra.
set VACA_AB=
set VACA_ASYNC_QUEUE=plan
start "" "%~dp0..\GALIFORNIA.exe"
