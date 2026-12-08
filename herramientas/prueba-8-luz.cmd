@echo off
rem Prueba 8 (R38, 3-dic): la luz de las sondas de pantalla entre el follaje, en fases de 30 s.
rem VACA_AMBIENT_CHROMA_SCRUB quita los picos verdes y cian que dejan las sondas viejas o sin hacer en los bordes
rem finos del follaje, sin tocar la luz neutra, el cielo, el agua ni el rebote natural de las hojas.
rem Sospechoso de las manchas en la piel en sombra al amanecer entre arboles.
rem En la linea de FPS: "F<n>: AMBIENT_CHROMA_SCRUB" encendido, "F<n>: -" apagado. Quedate entre arboles con
rem el personaje en sombra 4 min y apunta en que fase se ve mejor la piel.
set VACA_AB=30,VACA_AMBIENT_CHROMA_SCRUB
start "" "%~dp0..\GALIFORNIA.exe"
