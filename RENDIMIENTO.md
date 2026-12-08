# Rendimiento medido

Datos de las corridas del **5-dic-2026** en un equipo de referencia:
RTX 4090, i9-13900K, 32 GB, 2560×1440, Windows 11, driver NVIDIA de la fecha.
Son FPS **nativos** del motor; la generación de fotogramas muestra ~2×.

## Resultado principal

| Modo | FPS mediana | p5 | p95 | Frame mediano | Draws |
|---|---:|---:|---:|---:|---:|
| Normal, DLSS Quality + FG2 + envío separado | **28,9** | 24,1 | 38,7 | 34,6 ms | 7.208 |
| Reflejos baratos (screen-space, sin DXR) | **31,1** | 25,8 | 35,6 | 32,2 ms | 6.804 |
| Hilos en E-cores (descartada) | 25,4 | 17,4 | 35,7 | 39,3 ms | 6.104 |

En zonas densas (10.000+ draws) el modo normal baja a 22–26 FPS nativos. El
objetivo de 30 FPS se cumple en escenas medias, no en todas.

## Qué se cambió para llegar aquí

- **DLAA → DLSS Quality**: 1440p nativo saturaba la GPU; Quality baja la
  resolución de render y deja margen a la CPU.
- **FG 2X**, no 3X: en RTX 40 el 3X real necesita el MFG Unlocker y producía
  fallos de present/fogonazos.
- **Envío separado** (`VACA_SUBMIT_SPLIT=1`): un hilo manda mientras el otro
  prepara. En la prueba 17: 26–31 FPS, `preparing` 14–17 ms, espera del
  cerrojo 0,7 ms.
- **Slots dinámicos**: 393.216 para evitar tablas sin hacer; a cambio, el
  título se queda con 606.783 vistas. El A/B `TEXTURAS` usaba 262.144 y dejaba
  737.855 al título, pero agotaba las tablas y cerraba el juego con
  `0x80070057`; se retiró.
- **Memo de refrescos**: 256 slots por copia (antes 64) para no repetir
  lecturas de rangos ya comprobados.
- **Caché de vistas**: apagada en la versión normal; fue la combinación de la
  mejor corrida. Se puede probar con el preset **Caché**.

## Dónde queda el cuello

- `preparing`: ~17–18 ms.
- Refrescos: ~7,1 ms; 7.238 de 8.328 conocidos de copiar nada.
- Copias: ~1,3 ms; texturas ~0,5 ms.
- GPU: ~93 % en el modo normal.
- El LOD de árboles y el bokeh son del título; no se pueden cambiar desde el
  HLE. El límite de 1.000.000 de descriptores es de NVIDIA.

## Presets y cuándo usarlos

| Preset | Efecto |
|---|---|
| **Mejor** (default) | Quality + FG2 + envío separado, sin stand-in; 28,9 FPS medidos |
| **Normal** | Igual que Mejor; se conserva el nombre |
| **Rendimiento** | Igual, con DLSS Balanced y sin FG; más FPS, menos definición |
| **Reflejos** | Añade el stand-in (31,1 FPS en la medición antigua) |
| **Caché** | A/B de caché de vistas |
| **RT** | No estable; solo diagnóstico |
| **Personal** | Ajustes individuales |

El antiguo **Texturas** se retiró: su `VACA_DYNAMIC_SLOTS=262144` agotaba las
tablas dinámicas y el motor fallaba al cerrar la lista de comandos
(`0x80070057`).

## Reproducir la medida

1. Cierra el juego.
2. Arranca `GALIFORNIA.exe` y elige el preset.
3. Juega 4 minutos en la misma calle de día, sin cambiar de zona.
4. Compara `logs\galifornia-*.log` (`fps`, `preparing`, `the relay`, `card's
   clock`) y `logs\bench-galifornia-*.csv`.

No compares corridas de escenas distintas: los draws cambian y el resultado
no es comparable.
## A/B de cuatro palancas

> Las BATs que cita esta sección (`PRUEBA-20-CUATRO-CONFIGS.cmd`,
> `CIUDAD-COLA.cmd`, `CIUDAD-LIMPIA.cmd`) se retiraron en la limpieza del
> 6-dic-2026. Los datos quedan como histórico.

`..\PRUEBA-20-CUATRO-CONFIGS.cmd` arranca el juego con:

```text
VACA_AB=30,VACA_SUBMIT_SPLIT,VACA_FLUSH_SIFT,VACA_FRONT_SIFT,VACA_VIEW_CACHE
```

Son cuatro interruptores ya implementados, 16 combinaciones de 30 s (8 min).
En el overlay sale `F<n>` y en `logs\galifornia-*.log` las líneas `A/B phase`.
No cambia el formato de caché: mide las palancas de sincronización, sifting y
vista que ya tenemos.

`herramientas\RECONSTRUIR-CACHE.cmd` renombra `cache\` a
`cache-antes-<fecha>`, deja una vacía y recuerda pulsar **Ajustes →
Actualizar caché de shaders**.

### Estado de las cuatro mejoras del informe

| Mejora | Estado |
|---|---|
| Caché global de refrescos | no implementada; requiere invalidación por generación de escritura |
| PSO en blobs + mmap | no implementada; la pipeline library D3D12 actual no se puede trocear sin rediseñar el cargador |
| Shader cache empaquetada + poda | el archivo ya es packed; falta poda; el script de reconstrucción permite empezar limpio |
| Locks de descriptor shardeados | **ya implementada**: 4096 locks en `descriptor/host.rs` |

No meto las dos primeras a ciegas: una caché de refrescos mal invalidada da
texturas viejas, y partir la pipeline library exige cambiar el formato y la
carga. Se hará en rama aparte, con A/B y replay, no en la versión estable.

## Corrida limpia de ciudad (FG off)

`CIUDAD-LIMPIA.cmd` arranca con:

```text
VACA_FRAMEGEN=0
VACA_SUBMIT_SPLIT=1
VACA_VIEW_CACHE=0
```

Sirve para medir CPU/GPU sin generación de frames y **sin** la copy queue.
Juega 4 minutos en la misma calle de día y guarda el log.

La **copy queue** se probó y se retiró: con subidas de 8 MiB+ produjo un
cierre de command list inválido (`0x80070057`) y texturas corruptas en hojas y
manos. No se activa en la versión estable hasta corregir la sincronización.
La **caché global de refrescos** y los **PSO por pipeline** siguen pendientes
de una rama propia.

### A/B de copy queue

- `CIUDAD-COLA.cmd`: activa `VACA_UPLOAD_QUEUE=8`.
- `CIUDAD-LIMPIA.cmd`: no la activa.

La primera prueba con la cola acabó en `0x80070057` y texturas corruptas
(hojas/manos con ruido). El camino queda documentado, pero las BATs se
retiraron: la copy queue necesita corregir la sincronización antes de volver al
preset.

## Afinado de magentas y luces (6-dic)

- Los presets volvieron a **`VACA_DYNAMIC_SLOTS=393216`** (606.783 vistas de
  título). La prueba con 262.144 dejaba 737.855 vistas, pero es el mínimo
  interno del motor: se agotó al cargar la ciudad y la lista de comandos falló
  al cerrar (`0x80070057`). Las manchas magenta vuelven a ser un límite
  conocido; la solución de verdad es del motor, no bajar las tablas.
- El preset `Mejor` ya **no usa** `VACA_AMBIENT_SPECULAR=0.3` ni
  `VACA_RAYMISS_KEEP=1`; eso quita el stand-in que dejaba sombras/luces raras.
  `reflejos` lo conserva si se elige a propósito.

## Verde neón en vegetación (6-dic)

La causa era `filtro_verde=1`, que escribía `VACA_AMBIENT_CHROMA_SCRUB=1`.
Con el stand-in de reflejos ya quitado, ese filtro solo teñía la vegetación
de verde neón. Ahora:

- `filtro_verde` por defecto: **0**.
- Los presets ponen `VACA_AMBIENT_CHROMA_SCRUB=0`, no vacío: el motor trata
  una variable ausente como **encendida**.
- Sigue disponible en **Personal** si alguien lo enciende a mano.

## Caché, revisada

- `cache/shaders`: 26.025 archivos, 0,91 GB.
- `known-shaders.bin`: 189,4 MB; `known-pipelines.bin`: 50,8 MB.
- `host-pipelines.bin`: 224,3 MB.
- `warm-bad.txt`: vacío; `warm-done.txt` presente.
- Última corrida limpia: **3 shader misses**, 0 fallos de pipeline.
- No hace falta reconstruir la caché por el cambio de color: no toca claves
  de shader.

## Parpadeo de árboles lejanos (6-dic)

El log de la corrida 08:00 mostraba:

```text
textures picked by index found changed... painted ones 9-12
```

Eso es `VACA_PAINTED_EVERY=1`: el preset repintaba texturas cada frame. A lo
lejos se ve como parpadeo. La base usa **4** (cada 4 fotogramas) y
`VACA_RECHECK_TAIL=8`: las caras y manos dejan de quedarse 64 frames con la
memoria vieja sin repintar los árboles cada frame.

La build nueva incluye también el filtro verde off y las **393.216** tablas
dinámicas. La caché no se toca: el repintado no cambia claves de shader.
