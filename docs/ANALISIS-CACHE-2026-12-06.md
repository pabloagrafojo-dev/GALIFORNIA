# Caché de pipelines: datos de la corrida estable (6-dic-2026)

## Lo que dicen los datos

Preload de 09:56:31 a 09:57:52 (**81 s**):

- **25.789 shaders** en caché; **244 no traducen**; 7 s de lectura.
- **3.291 pipelines** en la librería: 2.849 hechas, 442 cargadas,
  3.654 marcadas para arranque temprano.
- `host-pipelines.bin`: **191,7 MB escritos** (208,5 MB en disco), cargado
  en **2 s**, ya **mapeado** en memoria.
- `known-shaders.bin` 189,4 MB; `known-pipelines.bin` 50,8 MB.
- `cache\shaders`: **26.029 ficheros sueltos, 972 MB**.
- `cache\images`: 117 MB.

Partida de 09:58 en adelante:

- 26–30 FPS nativos, 33,3–38,0 ms/frame, 4.875–6.998 draws.
- GPU al **99 %**, 167 W, 54 °C, 17,3 GB de VRAM.
- Sin TDR nuevo, sin `0x80070057`, sin cierre.

## Qué cambia respecto al plan de los otros repos

El plan de CNF/larp/ReVictory decía:

1. **PSO en un blob por pipeline**, porque su librería monolítica pesaba
   5,35 GB y tardaba 79 s.
2. **Pack de shaders + mmap**.
3. **Locks de descriptor shardeados**.
4. **Pacer/HUDless de FG**.

Con nuestros datos:

| Mejora | Veredicto |
|---|---|
| PSO en blobs | **No hacerla ahora**: nuestra librería son 208 MB y carga en 2 s, y ya está mapeada. El problema de 5,35 GB/79 s no existe aquí. Cambiarla fuerza otra recompilación y añade riesgo sin FPS. |
| Pack de shaders + mmap | **P2**: 26.029 ficheros/972 MB; empaquetar puede ahorrar ~200 MB y algo de arranque, pero no sube FPS. |
| Locks shardeados | **Ya está**: 4.096 locks en `descriptor/host.rs`. |
| Pacer/HUDless | **P2**: sirve para judder/frames negros, no para FPS nativos; es la parte más delicada. |

La razón es simple: con la GPU al 99 %, el frame está limitado por el render.
La caché de pipelines ya no está en el camino crítico de la partida (2 s de
carga, 0 fallos de pipeline en la corrida). Optimizarla más no sube FPS; solo
mejora arranque/estabilidad.

## Qué sí corregiría

### P0 — estabilidad

- **Aviso/preflight de caché y driver**: si el driver es más nuevo que
  `host-pipelines.bin`, avisar nada más abrir y ofrecer **Actualizar caché de
  shaders**. Evita el `0x887E0002` y los 1.600 pipelines a medio compilar.
- Mantener **`fg_pausa_videos=0`**: era lo que retenía los presents del primer
  Bink y dejaba el vídeo negro.
- Driver: 621.40 está estable de momento. Si aparece un TDR, 617.42.

### P1 — FPS

- La palanca es **DLSS**, no la caché. Probar en la misma calle 4 minutos:
  - Quality actual: 1706×960.
  - Balanced: 1484×835.
  - Performance: 1280×720.
- Con GPU al 99 %, Balanced/Performance deberían subir FPS de forma clara.
  Si Balanced gana sin verse mal, añadir un preset **Rendimiento**; no cambiar
  **Mejor** sin medirlo.

### P2 — caché, solo arranque/espacio

- **Poda** de los 26.029 ficheros de shader: quitar huérfanos y los 244 que no
  traducen; no toca FPS.
- **Pack + mmap** solo si se quiere bajar de 26.000 ficheros a uno; ahorro
  estimado ~200 MB y unos segundos de preload. Hacerlo en rama aparte, con A/B
  de preload y partida.

### P3 — suavidad

- Pacer/HUDless de FG y métricas de “Thin Stall”/“slot lock waits”. Es lo que
  puede quitar judder, no subir FPS nativos.

## Corrida con FG (09:58–10:21)

Muestreo de 2 s durante 4m41s, juego en primer plano 133/137 muestras:

- **130/137** títulos con `frame gen`: FG 2X activo todo el rato.
- Media: **22,1 FPS nativos**, **44,0 FPS con FG**, **78,7 % GPU**,
  **32,4 % CPU**, 153,8 W, 47,1 ms/frame, 7.784 draws.
- En la zona densa (8k–10k draws): 19,5–21 FPS nativos, 39–43 con FG,
  GPU 79–95 %, CPU 32–34 %.
- Sin TDR ni cierre. El FG hace su 2X; el bajón es de la escena, no del FG.

El log de esa corrida sí muestra un problema de CPU/copias:

```text
preparing per frame: 40,9 ms
copies 29,8 ms 73,9 MB
refreshes 27,5 ms en 35 flushes de 8.917;
  7.592 de ellos conocidos de copiar nada
dropped 307 draws/frame
shader_misses=28
```

En la corrida estable de 08:44 el mismo bloque daba `preparing` 12,8 ms y
`refreshes` 3,8 ms. **El paso atrás no está en la caché de pipelines**:
está en el **camino de refrescos/copias de texturas**. La librería de
pipelines son 208 MB/2 s y no es el cuello.

La mejora pendiente que ataca esto es la **caché global de refrescos** que
mencionaba el informe de PortWatch: hoy 7.592 de 8.917 rangos ya se saben
sin cambios y aun así cuestan 27,5 ms. Necesita invalidación por generación
de escritura; es un cambio de motor, en rama y con A/B, no un parche suelto.

## Qué significa

| Dato | Lectura |
|---|---|
| 3.291 pipelines, 208 MB, 2 s | Caché de pipelines sana; no tocar el formato ahora. |
| 26.029 shaders sueltos, 972 MB | Pack/poda = arranque/espacio, no FPS. |
| `preparing` 40,9 ms, refrescos 27,5 ms | **Cuello real en escenas densas**: refrescos/copias de texturas. |
| GPU 79–95 %, CPU 32 % | La GPU no siempre está al 100 %; el hilo de envío/preparing pesa. |
| 22 nativos / 44 FG | FG funciona; comparar nativos con una corrida sin FG y misma escena. |

## Siguiente paso recomendado

> Implementado el 6-dic por la tarde: **preflight de driver/caché** en el
> lanzador y preset **Rendimiento** (DLSS Balanced). El default sigue siendo
> **Mejor**.

1. **Preflight de driver/caché** en el lanzador (app): evitar el
   `0x887E0002` y los 1.600 pipelines a medio compilar.
2. **A/B de DLSS** en la misma calle: Quality vs Balanced vs Performance.
   Es la palanca de FPS más barata y reversible.
3. **Caché global de refrescos** en rama aparte: es lo que puede bajar el
   `preparing` de 40,9 a la zona de 15 ms y subir FPS en zonas densas.
4. Poda/pack de shaders y pacer/HUDless, después.

## Lo que no tocaría ahora

- PSO en blobs por pipeline: el dato no lo justifica.
- Copy queue: ya produjo `0x80070057`.
- Bajar `VACA_DYNAMIC_SLOTS` de 393.216.
- Cambiar el formato de la caché con la partida estable: obliga a recompilar
  otra vez y no da FPS.

