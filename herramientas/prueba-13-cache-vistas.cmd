@echo off
rem Prueba 13 (5-dic): A/B de VACA_VIEW_CACHE, la cache global de vistas.
rem Cada 30 s alterna encendida/apagada; el registro dice "global view cache (VACA_VIEW_CACHE=1)"
rem con lookups, hits, inserts y hit_rate, y las tablas de descriptores con cuantas vistas
rem se toman de una lista anterior.
rem Uso: doble clic, entra en la partida y juega unos 5 minutos. Mira pelo, texturas,
rem coches en movimiento y arboles; si algo parpadea o desaparece, cierra y prueba sin la cache.
set VACA_AB=30,VACA_VIEW_CACHE
start "" "%~dp0..\GALIFORNIA.exe"
