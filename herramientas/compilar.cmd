@echo off
rem GALIFORNIA: compila el motor (vaca.exe -> runtime\neon-engine.exe) y el lanzador (GALIFORNIA.exe).
rem Se ejecuta con el juego y GALIFORNIA cerrados. Resultado: herramientas\compilar.log y compilar.done ("motor lanzador", 0 0 = bien).
rem GALIFORNIA.exe solo se actualiza si el motor tambien compilo (van emparejados).
setlocal
set H=%~dp0
set R=%~dp0..\
set LOG=%H%compilar.log
del "%H%compilar.done" 2>nul
cd /d "%R%engine"
echo inicio motor %date% %time% > "%LOG%"
cargo build --release --locked -p vaca --features ab >> "%LOG%" 2>&1
set M=%ERRORLEVEL%
echo fin motor %date% %time% codigo %M% >> "%LOG%"
set G=-
if not "%M%"=="0" goto fin
rem Una copia que falla (el juego abierto tiene el .exe en uso) no da 0 0: el motor nuevo no esta puesto.
copy /y "target\release\vaca.exe" "%R%runtime\neon-engine.exe" >> "%LOG%" 2>&1
if errorlevel 1 (
    set "M=copia"
    echo no se pudo copiar neon-engine.exe: cierra el juego y GALIFORNIA>> "%LOG%"
    goto fin
)
copy /y "target\release\vaca.exe" "%R%runtime\neon-engine.release.exe" >> "%LOG%" 2>&1
if errorlevel 1 (
    set "M=copia"
    echo no se pudo copiar neon-engine.release.exe>> "%LOG%"
    goto fin
)
cd /d "%R%exo"
echo inicio lanzador %date% %time% >> "%LOG%"
cargo build --release >> "%LOG%" 2>&1
set G=%ERRORLEVEL%
echo fin lanzador %date% %time% codigo %G% >> "%LOG%"
if not "%G%"=="0" goto fin
copy /y "target\release\GALIFORNIA.exe" "%R%GALIFORNIA.exe" >> "%LOG%" 2>&1
if errorlevel 1 (
    set "G=copia"
    echo no se pudo copiar GALIFORNIA.exe: cierra GALIFORNIA>> "%LOG%"
)
:fin
rem La redireccion va delante: "0> fichero" seria el canal 0 y el fichero quedaria vacio.
> "%H%compilar.done" echo %M% %G%
