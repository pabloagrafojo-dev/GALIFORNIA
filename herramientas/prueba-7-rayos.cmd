@echo off
rem Prueba 7 (R38, 3-dic): trazado de rayos encendido con el diagnostico ligero de caidas de la tarjeta.
rem Si la tarjeta se cae ("device removed"), el registro dira en que lista y en que orden cayo y la direccion
rem del fallo (VACA_D3D12_DRED=light: migas por orden y direccion de la falta; cuesta poco).
rem Juega con rayos hasta que se caiga o 5 min, y cierra. Para jugar sin rayos: GALIFORNIA.exe normal.
set VACA_HW_RT=1
set VACA_D3D12_DRED=light
start "" "%~dp0..\GALIFORNIA.exe"
