# Los tres proyectos punteros de PortWatch VI

**Fecha del análisis:** 6-dic-2026.  
**Fuente de ranking:** `https://portwatch-vi.xyz/` y sus datos
`data/tracker.json` / `data/community.json`.  
**Método:** lectura estática de repositorios públicos, solo lectura. No se
ejecutó ningún juego, no se descargaron assets y no se copió código.

> **Aviso de selección.** En la tabla viva de PortWatch Lab los tres primeros
> builds públicos del 6-dic son **CNF (`gamingwithhomie/larp`)**, **larp-amd
> (`iceboerg00/larp-amd`)** y **ReVictory-RDNA3
> (`VGLALALA/ReVictory-RDNA3`)**, con 88,1 / 86,0 / 79,1 de score Lab. Los
> líderes históricos del ranking manual (**Belobug** y **VIctory-NVIDIA**)
> están dados de baja por DMCA/ToS; por eso no se puede leer su código y no
> entran en el análisis técnico. Las cifras de FPS son las reportadas por
> PortWatch/cada proyecto; no se reprodujeron aquí.

## Resumen ejecutivo

Los tres son **capas de compatibilidad Rust** para el ejecutable Xbox, no
emuladores completos. Todos parten de la misma familia (VIctory → larp /
ReVictory) y han llegado a soluciones parecidas:

| Problema | CNF / larp | larp-amd | ReVictory-RDNA3 |
|---|---|---|---|
| Traducción de listas | Directa a listas host, sin IR | Igual, con tuning AMD | **Stream de palabras + N traductores** |
| Envío | Hilo dedicado + flights/relay | Igual | **Lane única ordenada + submit**; present adelantado |
| Colas | 2 host (gráfica/cómputo) + razones de espera | Igual + copy queue | Una lane para todas; copy queue para uploads |
| Sincronización | Fences/valor, cortes de lista | Igual, UMA/write-watch | Fences por lane, waits por valor; 64 en vuelo |
| Descriptores | Heap espejo, slots y stripes | Heap de 1M, tuning AMD | **Locks shardeados**, refs lock-free |
| Caché shader | BLAKE3 content-addressed | Igual | **Pack append-only + mmap** |
| Caché PSO | **Un blob por pipeline**, escritura atómica | Igual, libera PSOs no usadas | **Librería mapeada**, rechazo por adaptador |
| Frame gen | DLSS FG, FSR FG, **MVFG propio**, Streamline | Igual, FSR FG con pin de versión | FSR FG por swapchain FFX; DLSS/Streamline |
| Pacing/HUDless | Pacer propio + HUDless | Igual | FFX swapchain + HUDless + overlay aparte |
| Poda de caché | No visible | No visible | Packed; tampoco poda clara |

La lección común: **no hacer esperar al hilo del título por el presente ni por
una traducción**. El trabajo se registra, se traduce en paralelo, se envía en
una línea y se “aterriza” en otro hilo; el present se adelanta y el pacing se
hace aparte.

---

## 1. CNF — `gamingwithhomie/larp` (`459db13`, 6-dic-2026)

Fork de VIctory, GPL-3.0-or-later, ~54 MB de fuente. Es el que está más arriba
en la tabla viva (88,1) y el que más ha movido el árbol últimamente (merge del
PR de PSO blobs el mismo día).

### Hilos y flujo

- **No hay IR intermedio**: el HLE anula los punteros inline de los paquetes
  de la consola y graba directamente sobre la command list de D3D12 del PC
  (`crates/larp-gpu/src/list.rs`). Esto ahorra una capa, pero obliga a
  traducir en el momento de grabar.
- **Hilo de envío con línea de flights**: el título no espera a que la GPU
  termine cada envío. Un `larp-relay` aterriza los vuelos en orden —merge de
  lo que escribieron los shaders, comparaciones, read-backs, escrituras de
  fin de pipe y señales de fence— mientras `larp-land` recicla listas y
  `larp-late-wait` mira lo que queda retenido (`larp-gpu/src/host.rs`).
- **Present y settle separados**: el present no es punto de asentamiento. Hay
  seis puntos exactos donde sí se asienta, y se limita lo que vuela a 256
  listas (`host.rs`). Es la misma idea que ya usa GALIFORNIA con el envío
  separado, pero llevada más lejos.
- **Colas**: el título tiene 1 gráfica + 4 compute; el host usa dos colas
  `DIRECT` (gráfica y cómputo). El orden entre ellas solo se impone por
  motivos enumerados (value-wait, recurso compartido, envío propio, vista no
  rastreada, setup y fetch), con contadores de pares sin ordenar
  (`crates/larp-gpu/src/queues.rs`).
- **Value waits**: un hilo `larp-value-wait` sondea cada 100 µs palabras de
  memoria que una cola espera; las listas se cortan en cada espera y el envío
  se parte (`queue.rs`). Evita el deadlock que tenía el submit bloqueante.
- **Hilos de grabación extra**: añade workers de lista, pipeline makers
  (75 % de los núcleos lógicos), reaper de COM, texturas y un pacer de FG.
  También fija hilos del título a núcleos rápidos (`LARP_CORES`).

### Frame generation

Soporta **cuatro** generadores: DLSS FG (NGX, 1–3 frames), FSR FG (1),
**MVFG propio** (compute, 1–3; portado de un mod de la versión PS5) y
Streamline opt-in. Reglas clave:

- Las entradas (depth, motion vectors) se copian en el **dispatch del
  upscaler**, no en el present; la cámara sale del registro del viewport.
- El primer frame generado se muestra al present; los demás van a un **pacer
  propio** con pasos `intervalo/(n+1)`, clamp 4–100 ms.
- **HUDless**: se copia el color antes del draw de composición de UI y se
  recompone la UI sobre el frame generado.
- **Nunca bloquea al título**; contadores por causa de fallo; tras **8 fallos
  consecutivos** apaga el generador para el resto de la ejecución; un frame
  generado tarde se descarta y se muestra el del título.
- `LARP_FG_PACE_MADE` ancla los pasos a la finalización GPU del primer frame
  generado, no al present (fix de judder).

### Cachés

- **Shader/DXIL**: BLAKE3 sobre fuentes del traductor, versión, switches
  `LARP_*`, límites de heap, reglas y contenedor. Entrada dañada → retraducir
  y borrar; dos intentos.
- **PSO**: un **fichero blob por pipeline**, nombre = hash de la descripción
  host completa (root sig, código traducido, estado gráfico), cabecera
  tag+len+hash, temp+rename, escritor único de baja prioridad. Sustituyó una
  librería monolítica de 5,35 GB / 79 s. Carpeta por adaptador/driver/PIX y
  por host vkd3d; nada se reescribe salvo rechazo/daño.
- **Lista de creaciones**: `created-pipelines.bin`, `created-shaders.bin` y
  `quad-pipelines.txt`; ~60.000 PSOs al arrancar, ~23.500 al pulsar start,
  precarga mientras el menú está en pantalla.
- **Descriptors**: heaps espejo de los slots del título + slots dinámicos,
  generación por slot, 64 stripes de lock, stage con `IDLE_FRAMES`, recursos
  retenidos para evitar page faults.
- **Texturas/mips**: handles con generación, detile en CPU, arena de pager
  con commit/decommit, budget del título, expulsión de copias idle.
- **Riesgo**: no hay poda visible de las cachés; cada cambio del traductor o
  de un switch crea claves nuevas y el usuario debe borrar `cache\` tras
  cambiar driver.

### Qué aporta frente a VIctory

El repo declara ser “a modified version of VIctory”; conserva la fuente
original y añade audio XMA/Opus, resolución custom, input, i18n, reverb DSP,
budget de pipelines, `nv-profile`, fixes AMD, MFG Unlocker, loader de mods,
HDR/exposición, advisor/zip-logs, tuning DirectStorage y Streamline. Hay
código portado y acreditado de **Darner** y de **VIctory**; MVFG viene de un
mod de PS5. Por tanto: la orquestación de cuatro generadores y las cachés son
de esta línea, pero no todo es original. [NO DETERMINADO] el porcentaje exacto
sin el historial completo (el clon es shallow).

---

## 2. larp-amd — `iceboerg00/larp-amd` (`a02f916`, 5-dic-2026)

Fork AMD de larp. Es el mismo diseño de CNF, con la versión declarada
**2026.12.05-amd-4.1**, basada en larp **v1.1.0**. Su interés no es un diseño
nuevo, sino **qué cambia cuando el objetivo es Radeon**.

### Hilos y flujo

- Mantiene la línea de flights, el relay, el lander, el value-wait, los dos
  host queues y el corte de listas en waits. **No hay async runtime**:
  `std::thread`, `Mutex`, `Condvar`, `mpsc`.
- **UMA/write-watch**: la memoria del título se vigila con write-watch del
  kernel a páginas de 4 KiB (unidad de copia 64 KiB) y un journal propio; las
  peticiones se agrupan porque cada llamada cuesta 30–70 µs. Sustituye a los
  page guards que la FAQ dice haber eliminado.
- **Subidas**: eventos de textura por dirección/descripción; las subidas se
  encolan delante de las listas del envío siguiente. Mips por handles,
  detile CPU y una textura host por cambio.
- **Hilos de grabación extra**: reubica arrays estáticos y reapunta ~4.000
  instrucciones para añadir hasta 8 hilos de grabación; apaga el async
  compute del título. Es potente, pero **atado al build**.
- **Colas**: añade copy queue para uploads; las esperas se ordenan por motivo
  y se cuentan.

### Frame generation

Tres generadores: DLSS (NGX), FSR (FidelityFX, 1 frame) y **MVFG** propio
(1–3). No usa swapchain de reemplazo para FSR: despacho manual
configure→prepare→generate. Pacing con pasos pares, clamp 4–100 ms; HUDless;
8 fallos y se apaga; cambios solo en el present; **nunca espera el present**.
Pin de versión FSR FG (3.1/4.0) con fallback a la más nueva. Riesgos
documentados: HUD “wobble” con FG en Series X y parpadeo del icono de llamada
con FSR FG.

### Cachés

- Shader content-addressed, escritura atómica; sin tope visible.
- **PSO en un blob por pipeline**, con hash de descripción host, carpeta por
  adaptador/host, **liberación de gráficos no pedidos** (~11,7 GB de RAM
  residente evitados con ~95.000 PSOs). La librería anterior pesaba 5,35 GB y
  tardaba 79 s por guardado.
- Precarga de PSOs con barra de progreso e input retenido hasta 3 s de cola
  vacía.
- Descriptor heap de **1.000.000** de vistas, null slot 999.999, slots
  single `2^17` y staged `2^18`; el tamaño debe casar con los shaders de
  reemplazo o la imagen sale negra (bug AMD RDNA3 documentado).
- DirectStorage con store BCPack hasta 256 GB; texturas/mips con handles y
  presupuesto de VRAM por clases; copias host refrescadas por página escrita.
- **Riesgo**: sin poda de shader/PSO; borrar `cache` a mano tras driver.

### Qué cambia frente a CNF/larp

Es el fork **AMD**: heap de 1M, fences atómicas de BVH, reintentos de
traducción para olas de 32, pin de versión FSR FG, `gpu_debug`/DRED, launcher,
ratón de Darner, fixes `amdxc64` y de agua. Atribuye portes a
VIctory-Belobug-AMD, DexNom, Darner y VIctory PR 62. [NO DETERMINADO] qué
parte nació en CNF y qué parte en VIctory: no hay historial en el clon.

---

## 3. ReVictory-RDNA3 — `VGLALALA/ReVictory-RDNA3` (`9e02f52`, 5-dic-2026)

Fork de ReVIctory afinado para RX 7000. Es el más “de sistemas” de los tres:
sus mejoras no son solo caché, sino **arquitectura de hilos y memoria**.

### Hilos y flujo: el modelo “thin”

- El título emite **45.000–60.000 llamadas de lista por frame**; traducirlas
  en la propia llamada costaba 160–190 ms de CPU. La solución:
  - la llamada solo **escribe argumentos en un stream de palabras**
    (`victory-gpu/src/list/thin.rs`);
  - N hilos `victory-list-i` traducen cada `Recording` a una lista host y
    **empiezan mientras el título aún graba**;
  - lo que D3D12 lee al ejecutar (arrays, RTV/DSV) se copia al grabar; las
    listas no enviadas se abandonan.
- **Una sola lane ordenada** para todas las colas y un único
  `victory-submit`: presents, fences y señales son entradas de la lane. Un
  submit no vuelve con más de **64 submissions en vuelo**; un present no
  vuelve hasta que el anterior se envió. El submit, mientras espera, **ayuda a
  traducir listas urgentes**.
- El present se manda **adelantado**; un hilo `victory-relay` aterriza los
  vuelos sin el lock de submit y `victory-land` reparte la copia de vuelta en
  piezas de 64 KiB.
- **Hilos auxiliares**: `victory-textures` (pase de texturas en paralelo),
  `victory-heap-sync` (copia los records de descriptores ~4 ms antes de que
  el submit los pida), `victory-wide-N` (1/4 de CPUs), pools de records/vistas,
  pipeline makers, ahead/split, later y meter.
- **Copy queue** para subidas CPU→GPU: 76,6 MB pasan de ~5 ms bloqueando la
  draw queue a ~0,2 ms solapados (`host/upq.rs`).
- **Cuello medido**: “Thin Stall”, la espera del submit por listas aún no
  traducidas; el benchmark lo extrae como SLO (`STOOD_LISTS`,
  `scripts/bench.ps1`). El submit pasó de 37,7 a 26,2 ms/frame y la espera por
  la tarjeta de 14,7 a 0,5 ms.

### Frames

- **FSR upscaling** servido por la DLL de PC de FidelityFX sobre el device
  host; la FG que pide el título se rechaza en el HLE.
- **FSR FG opt-in** por `VICTORY_FSR_FRAMEGEN`, con swapchain de reemplazo
  FFX; FSR 4 si el SDK la ofrece, si no 3.1; `VICTORY_FRAMEGEN_VERSION=3` la
  fuerza. Para FSR4 FG se inyecta una cámara fija (la del upscaler falta).
- **Gating**: solo genera si hubo un `prepare` grabado para ese present;
  menús/cargas no se interpolan.
- **HUDless**: color sin UI antes del composite; overlay propio en textura
  aparte sobre cada frame.
- **Estabilidad**: contextos retirados a los 8 frames con settle y
  `wait_for_presents`; el contador de fps presentados se valida contra los
  reales (1×–4×).
- **Pacing**: reloj propio con tick por intervalo o
  `VICTORY_FRAME_INTERVAL_MS` (launcher: 33,333 ms → 30 fps).
- **DLSS**: ruta NVIDIA nativa por Streamline (swapchain DLSS-G y Reflex low
  latency). La FG de NVIDIA por ZLUDA (“DLSS 5 en AMD”) se eliminó por coste
  de frame time.

### Cachés

- **Shader/DXIL packed**: BLAKE3 (converter id + versión + bytes) y
  `shaders-pack.bin` append-only `[key32][len4][payload VSH2]`, índice en RAM
  y **mmap**. Compatible con ficheros sueltos; **763,65 MiB / 25.985
  shaders** frente a 935,63 MiB sueltos (README). Sin poda; crece con shaders
  nuevos.
- **PSO**: librería mapeada, clave = descripción host completa; se rechaza si
  driver/adaptador no casan; pipelines hechas por workers en el primer draw,
  no al crear (60.000 del título, pocas docenas usadas).
- **Precarga**: `known-shaders.bin`/`known-pipelines.bin` append-only;
  `victory warm` en **procesos hijos** (≤8), crash/hang aislado,
  `warm-bad.txt`, respeta las 10 partes del `DxcCache` AMD; 180 s por
  pipeline se considera hang; RSS 3,5 GB recicla worker.
- **Descriptors**: locks **shardeados** (14, separados 128 B, hash por
  índice) en vez de un lock único; referencias por slot lock-free (puntero
  atómico); chunks dinámicos por lane; heurística de “free run demasiado
  largo” para no recorrer 131.072 slots. Esto explica el **slot lock
  ~0 ms** del README.
- **Texturas/mips**: **tabla de páginas software** + fault-on-touch en vez de
  `MapViewOfFile3/UnmapViewOfFile2` por página (0,15–2 ms/página); cap de
  16.384 vistas parciales y poda a 60 s.
- **Store de niveles**: forma + digest de mips pequeños (≥32 KiB) para dar
  los grandes por iguales; 4 GiB en RAM, `texstore` off por defecto, ficheros
  nunca se recortan.
- **VRAM**: % del presupuesto Windows vigente; drena bajo 85 %, admite hasta
  93 %, repack desde 80 %, evicta texturas ociosas.
- **PipeMaking=0**: las PSO se hacen en workers; si no hay pipeline a tiempo,
  el draw/dispatch se **descarta** ese frame (`draw.rs`). El frame line
  muestra `dropped N without a host pipeline (0 being made)`.

### Originalidad

Fork declarado de ReVIctory v0.5.0. Son propios/adaptados: kernels
recompilados en Rust con AVX-512 (`victory-recomp`), fix `WAVE32_RELAX` para
Wave64 sin barreras/exchange LDS de NVIDIA, empaquetado de shaders, placement
de hilos X3D, BC7 con BMI2 `pext`, FSR Native AA y herramientas. Son portados
y acreditados: lane/relay de `fxceless/victory-fork`, helpers de cores del
mismo, presupuestos de residencia de `codec-d/cool_fox`, FSR4 de
`lobomfz/VIctory-xmem`. [NO DETERMINADO] el diff exacto contra upstream por el
clon shallow.

---

## Comparación: qué problema resolvió cada uno

| Pregunta | Mejor solución vista | Proyecto |
|---|---|---|
| Evitar que el título espere a la GPU | Lane ordenada + present adelantado + relay; settle solo en seis puntos | ReVictory / CNF |
| Evitar que el submit espere a la traducción | Stream de palabras + N traductores + cola urgente; medir “Thin Stall” | ReVictory |
| Evitar un lock global de descriptores | 64 stripes (CNF) / 14 shards alineados a caché + refs lock-free (ReVictory) | Ambos |
| Caché de shaders rápida y portable | Content-addressed + pack append-only + mmap; clave con versión del traductor y switches | ReVictory / CNF |
| PSOs sin librería de 5 GB | Un blob por pipeline, temp+rename, carpeta por adaptador, liberar no usadas | CNF / larp-amd |
| Precalentar sin bloquear | Lista de creaciones + input retenido + workers; warm en procesos hijos | CNF / ReVictory |
| FG estable | Inputs en dispatch del upscaler; HUDless; pacer propio; 8 fallos y fallback; nunca bloquear | CNF / larp-amd / ReVictory |
| Menos copy-back | Relay/land en piezas de 64 KiB, sin el lock de submit | Todos |
| VRAM bajo control | Presupuesto por clases; cache→placeable→título→requerido; drenar al 85 % | larp-amd / ReVictory |

## Qué adoptar en GALIFORNIA, por orden

1. **PSO en blobs por pipeline** (CNF/larp): sustituir la librería monolítica
   de `host-pipelines.bin` por un fichero por PSO, cabecera con hash,
   temp+rename, escritor de baja prioridad y carpeta por adaptador/driver.
   Nuestra caché de 440 MB y el arranque se beneficiarían; no cambia el frame.
2. **Pack de shaders + mmap** (ReVictory): un `shaders-pack.bin` append-only
   con índice, en vez de miles de ficheros; poda/GC con presupuesto.
3. **Locks de descriptor shardeados** (ReVictory): 14 shards alineados a
   línea de caché y referencias atómicas por slot; nuestro heap único es un
   candidato claro. Medir `slot lock waits` antes/después.
4. **Pacer/HUDless de FG** (CNF/ReVictory): copiar depth/MV en el dispatch
   del upscaler, HUDless antes del composite, pacer con pasos
   `intervalo/(n+1)` y fallback tras N fallos. Ya tenemos DLSS/FG2; esto
   ataca el judder y los frames negros.
5. **Caché de shaders con identidad del traductor** y switches de entorno
   (todos): nuestra clave ya incluye `VACA_HW_RT`; falta versión explícita y
   poda.
6. **Warm en procesos hijos** (ReVictory): aislar crash/hang de un pipeline
   al precompilar; útil para RT experimental.
7. **Copy queue para uploads** (ReVictory/larp-amd): separar las subidas de
   la draw queue; ya tenemos parte, pero medir el copy queue.
8. **Métricas SLO** (ReVictory): “Thin Stall”, “slot lock waits” y pares de
   cola sin ordenar; sin métricas, los fallbacks silenciosos no se ven.

## Qué no copiar

- Código GPL sin cumplir la licencia; aquí se copian **patrones**, no líneas.
- Parcheo de hilos y offsets atado a un build (larp-amd): frágil.
- Hashes de UI/composite (HUDless) sin fallback: se rompen al cambiar build.
- Cachés sin poda: crecen sin límite.
- Workarounds AMD/NVIDIA sin switch y DRED: mejor conmutables y medidos.
- Los `.exe` y assets del juego: no se tocan ni se redistribuyen.

## Sobre REA y el `.exe`

- **REA no está instalado** en este equipo y el Node del harness
  (24.21.0) no cumple el mínimo de la rama 24 (24.22.1+), así que ni siquiera
  se podría ejecutar sin instalar/actualizar Node y `rea-agents`; eso requiere
  permiso explícito.
- Además, el `.exe` de GTA VI es **software propietario**: la guía de REA sólo
  autoriza software propio, open source o comportamiento público dentro de
  los términos. Descompilarlo o saltarse protecciones queda fuera. Sí se
  pueden leer **repositorios públicos** y el **código propio** de GALIFORNIA;
  el binario del juego no es un objetivo autorizado.
- Lo que sí hice fue leer los repositorios públicos de los tres proyectos y
  el código fuente de nuestro HLE; no decompilé el ejecutable del juego.

## Fuentes

- PortWatch VI: https://portwatch-vi.xyz/ · `data/tracker.json` ·
  `data/community.json`
- CNF/larp: https://github.com/gamingwithhomie/larp
- larp-amd: https://github.com/iceboerg00/larp-amd
- ReVictory-RDNA3: https://github.com/VGLALALA/ReVictory-RDNA3
- ReVIctory: https://github.com/ReTerryDavis/ReVIctory
- VIctory (histórico): https://github.com/Marvisak/VIctory
- VIctory-NVIDIA (histórico): https://github.com/trustno1-coder/VIctory-NVIDIA
