# Ajuste DLSS, GPU y flujo de objetos/pipelines

**5-dic-2026.** Basado en las capturas en directo:
`MEDICIONES/SESION-20261205-093555-monitor`, `logs/galifornia-20261205-094739.log` (FG off,
cache cerca) y `logs/galifornia-20261205-095227.log` (FG on, cache cerca).

## 1. Lo que dicen los datos

| Corrida | Ajuste | FPS nativo | Frame mediano | GPU | Card | Present FG |
|---|---|---:|---:|---:|---:|---:|
| 09:47 | cache cerca, **FG off** | 19,9–22,9 | 43,7–50,4 ms | 100 % | 39–41 ms | 0 |
| 09:52 | cache cerca, **FG on (2X real)** | 19,6–21,1 | 47,4–51,2 ms | 97–100 % | 36 ms | ~20 ms |
| 09:35 | cache cerca, FG on, 2 min | **22,87** | 43,73 ms | 94 % | 36 ms | ~20 ms |

- La **GPU está al 100 %** con **DLAA a 2560×1440**: ese es el techo real, no la caché.
- **FG 3X no está funcionando**: el motor carga `mfg_loaded=false`, pide `VACA_FRAMEGEN_X=2` y
  el present de FG cuesta ~20 ms. `fg=3` + `m_forzar_mfg=1` no es una configuración válida en
  una RTX 4090 sin el MFG Unlocker cargado; el registro muestra desconexiones de FG, reseteos
  del frame timer y un present saltado.
- La **caché de vistas** va al **99,9–100 % de aciertos** y no muestra fallos. No es la causa
  principal del fogonazo.
- **Pipelines**: `shader_misses=5–22`, `pipeline failures=0`, 4.735 pipelines tempranos y
  `host-pipelines.bin` de 440 MB. La caché de pipelines ya está haciendo su trabajo; no hay un
  fallo que “arreglar” ahí, sino afinarlo después de bajar la carga de GPU.
- **Objetos**: la vista global ya cubre los descriptores de los draws; los objetos de juego
  (culling/LOD) no están en el HLE. Lo que queda por optimizar es el **estado de draw** y las
  copias, no la visibilidad.

## 2. Configuración corregida

`galifornia-ajustes.txt` (backup en `galifornia-ajustes.antes-dlss-<fecha>.txt`):

```ini
dlss=quality          # antes dlaa: 2560x1440 nativo satura la 4090
fg=2                  # 2X estable, no 3X en RTX 40
m_forzar_mfg=         # sin MFG Unlocker forzado
texturas_repintadas=1 # menos churn de repintado
```

Además, el lanzador ahora **no deja que el menú pida 3X en una RTX 40 sin el mod**: `fg=3` se
queda en 2X (el `--fg3` explícito sigue existiendo para probar el MFG Unlocker). En una RTX 50
sí se permite más de 2X.

**Por qué Quality:** DLSS Quality renderiza a ~1707×960 (44 % de los píxeles de 1440p). Con
DLAA la GPU tarda 36–41 ms; con Quality debería bajar a ~20–25 ms, y como la CPU prepara en
~25 ms, el frame debería quedar cerca de 30–33 ms: los 30 FPS que buscas. FG 2X se puede volver
a encender después, cuando el nativo esté por encima de 30.

## 3. Objetos, pipelines y flujo CPU/GPU

- **Vistas/descriptores**: caché global + caché de hilo, admisión por dos fotogramas, solo
  texturas title-filled, ni buffers ni placed/tiled ni render targets; 99,9–100 % de aciertos.
- **Pipelines**: ya hay caché en disco y en memoria (`known-pipelines.bin`,
  `host-pipelines.bin`, 4.735 early pipelines). No se toca: no hay fallos.
- **Bindings**: el camino de `State::bind` ya evita re-bindear pipeline/root signature cuando no
  cambian; no merece la pena una caché nueva sin un perfil que lo pida.
- **Flujo CPU/GPU**: con DLSS Quality la GPU deja de estar al 100 %; luego se puede atacar
  `preparing` (25 ms) y las copias (9,7–22 ms / 56–142 MB), que son el siguiente cuello. No
  tiene sentido optimizar objetos/pipelines mientras la GPU siga saturada por DLAA.

## 4. Build instalada

- `compilar.cmd`: **`0 0`**.
- `GALIFORNIA.exe` nuevo, `5-dic-2026 10:31`, hash `469C1DD8…097A` (con `m_envio_separado=1`).
- Lanzador anterior guardado en `GALIFORNIA.antes-submitsplit.exe`.
- `runtime\neon-engine.exe` v4, hash `CE4C32E0…F69A`.
- Ajustes anteriores en `galifornia-ajustes.antes-dlss-20261205-095931.txt` y
  `galifornia-ajustes.antes-submitsplit-*.txt`.
- `cargo test` del lanzador: **20/20**.
- No se ha arrancado el juego.

## 5. Plan de prueba

1. **Baseline sin caché**: `herramientas\prueba-15-dlss-quality-fg2.cmd` (Quality + FG 2X).
   Mira si llega a 30 FPS.
2. **Con caché cerca**: `herramientas\prueba-16-calidad-fg2-cache-cerca.cmd`; compara con la
   anterior. Así se separa el efecto de DLSS/GPU del de la caché.
3. Si el fogonazo sigue, usa `herramientas\prueba-14-cache-cerca-sin-fg.cmd` (FG off). Si
   desaparece, era FG; si no, miramos luz/exposición.
4. Para contar fogonazos, ejecuta `herramientas\CAPTURAR-FOGONAZOS.cmd 120` **ya dentro de la
   partida** (el detector grabó un falso positivo del escritorio al arrancar; hay que lanzarlo
   con el juego delante).
5. Si quieres el techo de la caché, `prueba-13-cache-vistas-maxima.cmd`; si quieres volver a la
   configuración anterior, restaura el backup de `galifornia-ajustes`.

## 6. Registro

- `galifornia-ajustes.antes-dlss-20261205-095931.txt`: ajustes previos.
- `GALIFORNIA.antes-dlss.exe`: lanzador anterior.
- `runtime\neon-engine*.exe`: versiones del motor de las cachés v1–v4.

## 7. Resultados de `prueba-15` y `prueba-16` (5-dic, 10:02/10:06)

- `prueba-15` (sin caché): en juego, 15,1–23,3 FPS; `preparing` 25–37 ms; texturas 7–10 ms;
  copias 13–24 ms / 72–124 MB.
- `prueba-16` (caché cerca): 20,7–27,6 FPS; `preparing` 18,9–21,6 ms; texturas 0,2–1,5 ms;
  copias 8,6–11,8 ms / 43–62 MB. La GPU bajó de ~100 % a **87 %** y la tarjeta queda parada
  ~6,5 ms.
- La caché de vistas iba al **99,5 % de aciertos** (7 inserciones, 69 caducadas).
- El `bench.csv` global no es comparable entre las dos porque la escena y los draws cambian
  (la segunda corrida tiene más objetos); lo claro es la bajada de trabajo de CPU por frame.

**Cuello actual**: `preparing` 31,7 ms en la parte densa, con 6,6 ms esperando el cerrojo de
envío, 12,6 ms en pasos de listas (7,8 de refrescos) y 3,7 ms enviando; el relay espera 34,2 ms
a la tarjeta mientras ésta está al 87 %. Ya no es textura: es **sincronización y solape**.

### Siguientes A/B (sin tocar más código todavía)

| Script | Qué cambia | Qué mirar |
|---|---|---|
| `prueba-17-envio-separado.cmd` | `VACA_SUBMIT_SPLIT=1` | línea `vaca-send`, `preparing`, espera del cerrojo, FPS/p95 |
| `prueba-18-cerrojo-lockfree.cmd` | A/B `VACA_GUARD_LOCKFREE` cada 30 s | fases de FPS y fallos/artefactos |
| `prueba-19-plan-colas.cmd` | `VACA_ASYNC_QUEUE=plan` | cuánto cómputo iría a otra cola y esperas |

**Objetos fuera de cámara**: el HLE no recibe la cámara ni el frustum; solo listas y draws. No se
puede hacer culling seguro desde aquí sin inventar geometría/posición; el culling es del título.
Lo que sí se puede es no gastar en draws vacíos (scissor/viewport) si aparecen, y mejorar el
solape. **Pipelines**: 4.735 early, `shader_misses=2–5`, 0 fallos; ya está sano.

## 8. Última tanda: envío separado sí, cerrojo lockfree no

- **`prueba-17` (`VACA_SUBMIT_SPLIT=1`)** fue estable: **26–31 FPS**, `preparing` 14–17 ms,
  `vaca-send` trabajando 6,8 ms y el hilo de envío con 4,4 ms de puesta en cola. La espera
  del cerrojo bajó a 0,7 ms. Se ha añadido como ajuste **`m_envio_separado=1`** (menú y archivo).
- **`prueba-18` (`VACA_GUARD_LOCKFREE`)** terminó con **device removed 0x887A0006** a las
  10:24:10, justo antes de cortar. **No se activa**: el flash/cierre de la última prueba es esa
  pérdida de dispositivo, no la caché ni DLSS.
- **`prueba-19` (`VACA_ASYNC_QUEUE=plan`)** planea ~9 envíos de la cola de cómputo por frame,
  pero todo sigue en la cola directa; no se ha activado.

### Duplicación real que queda

- **Refrescos**: 10.155 refrescos/frame, **9.028 conocidos de copiar nada** (90 %) y 33
  flushes, 7,8 ms. Ésa es la duplicación grande: el motor ya los descarta, pero aún los
  clasifica/atraviesa. El siguiente prototipo es una caché de “rango ya comprobado sin
  escritura” por copia y generación; no toca píxeles.
- **Vistas de tabla**: 38.458 vistas nuevas en el heap del hilo, 0 tomadas de otra lista; la
  caché global cubre las de textura (99,5 % de aciertos), pero las de buffer/placed/dinámicas
  no se cachean porque fueron las que produjeron fantasmas.
- **Copias de buffers del título**: 7/frame, **0 continuables**; no hay duplicado que unir.
- **Estado repetido de listas**: `repeated state calls left out 0`; no hay nada que coalescer.
- **Texturas**: 289.518 ranuras ya encontradas subidas por los draws; la deduplicación de
  subidas ya está haciendo su trabajo.

**Objetos fuera de cámara**: el HLE no recibe cámara/frustum ni posición de objeto. No se puede
hacer culling seguro desde aquí; el culling es del título. Se puede seguir recortando trabajo
redundante (refrescos, vistas no cacheables) sin tocar visibilidad.

