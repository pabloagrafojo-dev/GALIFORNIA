@echo off
rem Prueba 10 (R39, 3-dic): recortar las comprobaciones repetidas del hilo de envio, en fases de 30 s.
rem VACA_AHEAD_NARROW: cuando el juego escribe un trozo de memoria, solo se vuelven a comprobar las copias que
rem ese trozo toca, no todas. En la linea de FPS: "F<n>: AHEAD_NARROW" encendido, "F<n>: -" apagado.
rem El registro trae ademas, en todas las partidas, el desglose de las comprobaciones y las esperas de los cerrojos.
rem Uso: juega 4 minutos en la calle, de dia, y cierra. Si en alguna fase ves texturas o sombras que fallan, apunta cual.
set VACA_AB=30,VACA_AHEAD_NARROW
start "" "%~dp0..\GALIFORNIA.exe"
