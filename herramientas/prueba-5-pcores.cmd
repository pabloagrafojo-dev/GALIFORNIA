@echo off
rem Prueba 5 (R38, 3-dic): A/B de VACA_LIST_PCORES. Cada 30 s los 8 hilos de traduccion pasan de dejarse al
rem planificador (Nsight 094243: 64 % de su tiempo en los nucleos E) a ir fijos en los nucleos P.
rem Con fast_local cada traductor trabaja ~15 ms de cada fotograma de ~40: ya caben en los P sin estorbar al envio.
rem En la linea de FPS: "F<n>: LIST_PCORES" fijos en P, "F<n>: -" como siempre. Juega 4-5 min, mejor en ciudad.
set VACA_AB=30,VACA_LIST_PCORES
start "" "%~dp0..\GALIFORNIA.exe"
