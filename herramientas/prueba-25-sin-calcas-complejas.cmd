@echo off
rem Prueba 25 (7-dic): deja fuera las calcomanias proyectadas de las teselas complejas
rem (CS_ProjDecalResolve_Scalarized, e4a9f58e3acfcf7b), que en NVIDIA va en forma aproximada.
rem Es una MEDIDA, no un arreglo: faltaran algunas marcas en la carretera. Si con esto el
rem pixelado del asfalto desaparece, la causa es ese programa. 7b2c...: el ahorro de siempre.
rem Mirar el mismo tramo de carretera de siempre y pulsar F12 donde antes se veia mal.
set VACA_LEAVE_OUT=7b2c3c1db2298f44,e4a9f58e3acfcf7b
start "" "%~dp0..\GALIFORNIA.exe"
