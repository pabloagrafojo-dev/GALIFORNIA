# LEEME rápido

## 1. Coloca el juego

Dentro de esta carpeta debe existir:

```text
GALIFORNIA\
  game\
    game_scarlett_master.exe
    ... (el resto de datos del juego)
```

No dejes `game\game\...`; el ejecutable tiene que estar **directamente** en
`game\`. Instrucciones para mover los 208 GB: [INSTRUCCIONES.md](INSTRUCCIONES.md).
Si prefieres dejar el juego donde está, escribe su carpeta en
`galifornia-rutas.txt`:

```text
juego=C:\GTA6\DEEPSEEK\game
```

## 2. Arranca

Doble clic en:

```text
GALIFORNIA.exe
```

El preset **Mejor** va de fábrica: DLSS Quality, Frame Generation 2X y envío
separado, sin stand-in de reflejos (28,9 FPS medidos). Los demás modos están
en **Ajustes → Preset de rendimiento**: Normal (igual que Mejor), Rendimiento
(DLSS Balanced, sin FG), Reflejos, Caché, RT (solo diagnóstico) y Personal. El antiguo
**Texturas** se retiró: bajaba las tablas dinámicas y el juego fallaba al
cerrar la lista de comandos (`0x80070057`).

## 3. Primera vez

La primera partida tarda más porque se compilan shaders y pipelines. Cuando
termines, cierra el juego y pulsa **Ajustes → Actualizar caché de shaders**
para dejarla al día. No hace falta instalar nada: la carpeta es portátil.

Si **actualizas el driver de NVIDIA**, la librería de pipelines se rechaza
(`0x887E0002`, creada para otra versión del driver) y la primera partida
recompila más de 1.600 pipelines: la pantalla puede quedarse negra o marcar
“no responde” varios minutos. Deja que termine o pulsa **Actualizar caché de
shaders** con el juego cerrado antes de jugar.

## 4. Problemas

- Si dice que no encuentra el juego: revisa que
  `game\game_scarlett_master.exe` exista o que `galifornia-rutas.txt` apunte a
  su carpeta.
- Si el juego va lento la primera vez: deja terminar la caché; luego reinicia.
- Si el personaje se ve blanco o faltan materiales: vuelve a **Mejor** y
  reinicia; si sigue, adjunta el `logs\galifornia-*.log` más reciente.
- **No uses** el preset **RT**: el RT hardware acabó en device removed en las
  pruebas. Si el primer vídeo sale negro, pon **Pausar Frame Generation en los
  vídeos = No** (`fg_pausa_videos=0`, el valor probado) y prueba **Normal** o
  `GALIFORNIA.exe --fg0`.
- La **primera partida** compila shaders y pipelines: la pantalla puede quedarse
  negra o marcarse como “no responde” varios minutos. Deja que termine; no la
  cierres a mitad.
- Si el juego se cierra con `0x80070057` al cerrar una lista de comandos, es
  el fallo de las tablas dinámicas corregido el 6-dic-2026. Comprueba que
  `GALIFORNIA.exe` es el de esa fecha y que el preset es **Mejor**.
- Los registros están en `logs\`.

Más detalle: [INSTRUCCIONES.md](INSTRUCCIONES.md) y
[README.md](README.md).
