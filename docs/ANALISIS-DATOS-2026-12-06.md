# Análisis de datos — 6-dic-2026

> **Nota (limpieza del 6-dic):** los logs y CSV citados aquí se retiraron
> después del análisis. Los extractos que importan están en
> [`INFORME-CRASH-2026-12-06.md`](INFORME-CRASH-2026-12-06.md); este documento
> queda como histórico del método.

## Entradas revisadas

- **Ocho grabaciones** en
  `C:\Users\usuario\Videos\Grabaciones de pantalla\` (30 nov – 2 dic).
- **Corrida A/B** del **6-dic 06:46** en
  `C:\Users\usuario\Desktop\GALIFORNIA\logs\galifornia-20261206-064621.log`.
- **Preload/caché** reconstruida a las 06:44:
  `logs\preload-20261206-064458.log`.
- `bench-galifornia-20261206-064621.csv`.

No se ejecutó el juego; todo el análisis es de archivos existentes.

## 1. Vídeos: no hay negros ni fogonazos claros

Los ocho son **2560×1440, H.264, 30 fps**. Medido sobre los frames:

| # | Grabación | Dur. | FPS real* | Duplicados exactos | Brillos | Nitidez | Negro | Flash |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | 2-dic 18:13 | 35,1 s | 29,2 | 2,8 % | 83,0 | 8,51 | 0 | 0 |
| 2 | 2-dic 08:50 | 24,6 s | 28,6 | 4,6 % | 85,8 | 8,01 | 0 | 14** |
| 3 | 1-dic 03:26 | 17,3 s | 29,6 | 1,4 % | 102,4 | 6,01 | 0 | 0 |
| 4 | 1-dic 00:06 | 15,0 s | 29,5 | 1,6 % | 93,9 | 5,93 | 0 | 0 |
| 5 | 30-nov 23:48 | 24,5 s | 29,8 | 0,7 % | 85,3 | 7,13 | 0 | 0 |
| 6 | 30-nov 23:47 | 7,1 s | 29,7 | 1,0 % | 102,3 | 7,41 | 0 | 0 |
| 7 | 30-nov 23:39 | 52,0 s | 29,7 | 1,2 % | 88,4 | 7,34 | 0 | 0 |
| 8 | 30-nov 11:37 | 17,2 s | 29,8 | 0,8 % | 118,9 | 6,44 | 0 | 0 |

\* FPS estimados por frames únicos; la grabación está a 30 fps y el juego no
duplica apenas frames.
\** El “flash” de la grabación 2 es un **cambio de exposición** al pasar de
sombra a la marina, no un fogonazo de pantalla: los frames siguientes son
normales (personaje y agua bien expuestos).

**Conclusión de vídeo:** las grabaciones son suaves (~29–30 fps únicos), sin
frames negros ni fogonazos. La nitidez varía por escena/luz, no permite
comparar configuraciones sin saber qué versión había en cada una.

## 2. La corrida A/B del 06:46

La caché se reconstruyó antes (preload de 06:44), y el juego arrancó con
`VACA_AB=30`. Las fases del A/B fueron:

| Fase | Interruptores | Media ms | Draws/frame |
|---:|---|---:|---:|
| 0 | ninguno (menú) | 2,0 | 12 |
| 1 | S | 25,4 | 539 |
| 2 | FL | 18,2 | 1.388 |
| 3 | S+FL | 46,2 | 5.461 |
| 4 | FR | 31,7 | 5.436 |
| 5 | S+FR | 27,7 | 5.797 |
| 6 | FL+FR | 32,0 | 7.725 |
| 7 | S+FL+FR | 25,8 | 3.622 |
| 8 | V | 25,9 | 3.005 |
| 9 | S+V | 4,1 | 162 |
| 10 | FL+V | 45,4 | 4.860 |
| 11 | S+FL+V | 54,5 | 6.141 |
| 12 | FR+V | 69,9 | 10.177 |
| 13 | S+FR+V | 45,7 | 7.635 |
| 14 | FL+FR+V | 45,1 | 8.856 |
| 15 | S+FL+FR+V | 24,9 | 1.962 |
| 16 | ninguno | 18,9 | 2.889 |
| 17 | S | 49,9 | 9.638 |
| 18 | FL | 40,2 | 3.840 |
| 19 | S+FL | 7,8 | 282 |
| 20 | FR | 4,5 | 280 |
| 21 | S+FR | 33,7 | 4.371 |
| 22 | FL+FR | 37,1 | 4.964 |
| 23 | S+FL+FR | 32,4 | 4.366 |
| 24 | V | 36,5 | 5.506 |
| 25 | S+V | 32,8 | 4.395 |
| 26 | FL+V | 42,1 | 5.061 |

`S` = SUBMIT_SPLIT, `FL` = FLUSH_SIFT, `FR` = FRONT_SIFT, `V` = VIEW_CACHE.

**Conclusión:** los datos no comparan configuraciones. La escena cambia entre
fases: 12 draws en el menú, 539 en una carga, 10.177 en una calle. El tiempo
por frame sigue a los draws y a la escena, no a los interruptores. Las fases
21, 23 y 25, que tienen draws parecidos (4.371 / 4.366 / 4.395), dan
33,7 / 32,4 / 32,8 ms: diferencia dentro del ruido.

**Para que el A/B sirva** hay que repetirlo en una escena fija, sin menús ni
cargas, con dos ciclos completos y el mismo punto de mira.

## 3. Caché reconstruida: funciona, pero quedan misses

- Preload: de **05:44:58 a 05:45:56** (~58 s).
- Se cargaron **1.339 pipelines** en la pipeline library en ~2 s.
- Librería inicial: 107,8 MB; al final del juego: **208,9 MB**.
- `host pipeline library saved early=3208 made=1487 loaded=1737`.
- **`shader_misses=180`** en el juego, frente a 0–2 de corridas
  anteriores. No es un fallo de imagen, pero indica que **la caché
  reconstruida no cubrió todos los shaders que el juego pidió**.
- `shader_hits=3111`; 0 shaders no traducidos; 0 fallos de pipeline.
- **Caché de vistas**: en las fases con `V`, **99,9 % de aciertos**, solo
  **16 inserciones** y 75 caducadas. Está sirviendo las mismas vistas, no
  descubriendo muchas nuevas.
- **Heap de vistas**: sigue el aviso de siempre:
  `606.783 title + 393.216 dynamic`, con 1.245.184 vistas pedidas. No es
  nuevo, pero explica por qué algunas vistas leen null.

**Acción:** antes de sacar conclusiones de rendimiento, probar una corrida
normal sin A/B y comprobar si `shader_misses` vuelve a 0–2. Si no vuelve,
la clave de la caché todavía no está alineada con la partida.

## 4. Métricas de la corrida

- Final en juego: **28,2 FPS**, 35,4 ms/frame.
- `preparing` 14–17 ms.
- Refrescos **3,8–5,4 ms** (7.238–9.439 de 10.140–10.463 conocidos de copiar
  nada).
- Copias 6,3–6,9 ms / 25 MB; texturas 0,4–0,5 ms.
- GPU 93–98 %; relay espera 28–33 ms a la tarjeta.
- **Sin `device removed`, sin `no free dynamic`, sin errores.**
- `HERO LEAD` esporádico, ya conocido.

## 5. Qué se puede concluir

1. Los **vídeos están bien**: no hay negros ni fogonazos; el “flash” de la
   grabación 2 es una transición de luz.
2. El A/B **no es válido** para decidir qué interruptor gana: cambia la
   escena. Hay que repetirlo en una calle fija.
3. La **caché reconstruida funciona**, pero deja **180 shader misses**; antes
   de medir FPS hay que comprobar la clave/preload.
4. La caché de vistas va al 99,9 %, pero con solo 16 inserciones: no parece
   la fuente de una ganancia grande.
5. El **heap de 1M** sigue siendo el límite conocido; el A/B `Texturas` es
   la válvula, no una solución.
6. La siguiente mejora real sigue siendo la **caché global de refrescos**,
   pero necesita una prueba controlada y una invalidación por escritura.

## 6. Próxima prueba recomendada

1. Corrida normal, sin `VACA_AB`, en una calle fija de día, 3 minutos.
2. Comprobar `shader_misses` y `preparing` en el log.
3. Después, A/B de una sola palanca (empezar por `SUBMIT_SPLIT`), dos ciclos,
   misma escena.
4. No mezclar en la misma prueba `VIEW_CACHE` con `AB`: la caché de vistas
   tiene su propio estado y puede contaminar las fases.

## Archivos generados

- `C:\GTA6\video-frames\mosaico.png` — primer fotograma de cada vídeo.
- `C:\GTA6\video-frames\flash\mosaico.png` — transición de luz de la
  grabación 2.
- `C:\GTA6\video-frames\analisis.csv` — brillo/nitidez por segundo.

## 7. Corrida limpia de las 07:08 (dato nuevo)

Esta corrida es la que hay que mirar: **sin A/B**, preset Mejor, `VACA_VIEW_CACHE=0`,
caché reconstruida.

- **`shader_misses=3`** (frente a 180 en la corrida A/B): después de cargar
  una vez, el preload ya cubre la partida. La caché está bien.
- **`preparing` 13,5 ms**, con **refrescos 3,4–3,6 ms**.
  En la A/B eran 14–17 y 4,5–5,4: la A/B y la caché de vistas estaban
  metiendo trabajo extra.
- Copias 6,5–7,1 ms; texturas 0,4–0,6 ms; GPU 94–100 %.
- Juego: **25–36 FPS** según zona; la última línea es 25,2 FPS a 5.568 draws.
- **Sin `device removed`, sin `no free dynamic`, sin errores de pipeline**.
- **DLSS FG**: 26 presents con FG, 52 frames generados; el present tarda
  **12,8 ms** de media (máximo 29,4 ms). Se **rearma 6 veces** y hay un
  `queue still stood at a wait at a present: it was not met`.
- 263 avisos de textura cambiada tras subirla, y varios `HERO LEAD`; son
  texturas dinámicas/repintadas, no un fallo de caché.

### Conclusión nueva

1. **La caché está bien**: 3 misses, 0 fallos, preload útil.
2. **No uses `VACA_VIEW_CACHE` en la corrida normal**: la A/B con vistas
   empeoró `preparing` y los refrescos.
3. **El problema que queda es Frame Generation**: present de 12,8 ms,
   6 rearmes y una espera de present. Ahí es donde se pueden ver judder,
   frames negros o fogonazos.
4. La siguiente prueba debe ser **FG off vs FG 2X en escena fija**, y después
   un pacer/HUDless como el de CNF/ReVictory.

