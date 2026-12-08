@echo off
rem Prueba 17 (5-dic): DLSS Quality + FG2 + cache cerca + ENVIO SEPARADO.
rem VACA_SUBMIT_SPLIT: un hilo envia lo preparado mientras el de envio prepara el siguiente.
rem Objetivo: quitar los 6,6 ms de espera del cerrojo de envio y solapar mejor CPU/GPU.
set VACA_DLSS_MODE=quality
set VACA_FRAMEGEN=1
set VACA_FRAMEGEN_X=2
set VACA_VIEW_CACHE=1
set VACA_VIEW_CACHE_MAX_TEXELS=1048576
set VACA_SUBMIT_SPLIT=1
start "" "%~dp0..\GALIFORNIA.exe"
