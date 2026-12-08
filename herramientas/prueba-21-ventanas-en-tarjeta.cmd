@echo off
rem Prueba 21 (7-dic): mas memoria del juego en la tarjeta (ventanas de vertices, indices y constantes).
rem El cupo por defecto es 5120 MB y se llena al minuto; las ventanas siguientes quedan en la RAM del PC
rem y la tarjeta las lee por PCIe (4-5 GB/s). VACA_CARD_WINDOWS_MB=8192 sube el cupo 3 GB; no devuelve memoria.
rem Mirar en el log: "PCIe from the PC" y "ms in the title's lists" (deben bajar). Lo demas, los ajustes de los menus.
set VACA_CARD_WINDOWS_MB=8192
start "" "%~dp0..\GALIFORNIA.exe"
