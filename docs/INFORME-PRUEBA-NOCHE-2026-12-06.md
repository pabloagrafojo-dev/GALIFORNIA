# Informe de prueba en vivo — 6-dic-2026, noche

Sesión: 21:56:34 → 22:03:19 (hora local). Binario: `GALIFORNIA.exe` recompilado 21:37
(con `VACA_DYNAMIC_SLOTS`=393.216 y el preflight de driver). Ajustes del usuario:
preset personal, DLSS Quality, FG=2, `m_vram_texturas`=96, sin límite de FPS.

## Veredicto: la corrección de la fábrica se sostiene

1. **Cierre limpio.** El juego terminó a las 22:03:19 sin `0x80070057` ni ningún
   error de tablas dinámicas. `stale_layers`=0 y `neutral`=0 en los 30.160 frames.
   La corrección de las 393.216 vistas funciona en partida real, no solo en tests.
2. **30 fps estables, con la mejor cola del día.** En frames de juego
   (draws>0, 5–200 ms): media 30,1 fps, p95 **43,9 ms**, p99 **55,4 ms**.
   Es la mejor latencia de cola entre todas las corridas pesadas de hoy
   (mañana: p95 50–69 ms; tarde: p95 44–50 ms).
3. **Sin esperas de cerca (fence).** `fence_ms`>0 en 0 frames de la sesión y 0 en
   todas las corridas de hoy. La copy queue heredada no estrangulara el arranque.
4. **Un solo ticón, al entrar al mundo.** Frame único de **5,6 s** en t=34 s
   (27.702 draws en un fotograma, submit de 4,1 s): es la subida inicial de la
   primera zona, no compilación de shaders (la caché ya estaba caliente de las
   corridas de hoy). Después de ese frame, ningún tirón >100 ms en 6 minutos.

## Comparativa con las corridas de hoy (mismas métricas)

| corrida | fps juego | p95 ms | p99 ms | submit ms | copies ms |
|---|---|---|---|---|---|
| 09:58 (mañana, pre-corrección) | 27,9 | 50,0 | 65,9 | 21,6 | 2,33 |
| 12:35 | 40,2 | 45,1 | 67,6 | 11,6 | 1,22 |
| 16:42 | 27,8 | 50,5 | 99,6 | 17,2 | 1,51 |
| 19:14 | 30,0 | 46,4 | 62,5 | 16,1 | 1,74 |
| 20:10 | 28,0 | 45,9 | 58,2 | 17,3 | 1,82 |
| **21:56 (esta noche, post-fábrica)** | **30,1** | **43,9** | **55,4** | **16,3** | 1,85 |

`submit_ms` medio 16,3 ms sigue siendo el mayor coste por fotograma (CPU enviando
listas de comandos); a objetivo 30 fps (~33 ms) hay margen. Para pursued 40–60 fps
estables sería la palanca siguiente, pero no es un defecto: es el techo de esta
configuración a 1440p.

## Pendiente opcional (no bloquea el ship)

Suavizar el frame inicial de zona: repartir la subida de ~27k draws en varios
fotogramas o precargarla durante la pantalla de carga, para convertir el ticón de
5,6 s en algo invisible. Es coste de una sola vez al entrar al mundo.
