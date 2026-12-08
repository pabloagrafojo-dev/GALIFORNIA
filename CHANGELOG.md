# Changelog

## 2026-12-07 — la cámara en primera persona deja de esperar un botón

- **Causa del fallo** (logs de las corridas del 06 y 07-dic, 37 partidas):
  `GALIFORNIA camera: gave up ... taps=0 seen=1`. El redirect del pool de
  cámaras solo arrancaba cuando el título *creaba* una cámara en primera
  persona (`first_person_made`), pero el título solo la crea si el jugador
  cambia a ella — y este título no tiene botón para eso. Óvulo-gallina: nunca
  se creaba, nunca se miraba el pool, y el log no decía nada (en 37 corridas no
  hay una sola línea de diagnóstico del pool).
- **Tres entradas en vez de una** (`vaca-hle/src/camview.rs`, con
  `pov=1`/`VACA_GALIFORNIA_CAM_POOL=1`):
  1. **Vigilancia del pool** desde el arranque (`watch_pool`): cada 2 s durante
     5 min mira qué hay y lo escribe en el log (`objects=… fp=… thirds=…`).
     Copia en cuanto aparezca una cámara en primera persona y la elegida del
     jugador; si `pov` está apagado, no toca la cámara.
  2. **Inyección por la fábrica del título**: el creador de la cámara en
     tercera persona (`0x143236290`) se vigila y, en sus llamadas, se usa para
     crear una cámara en primera persona nuestra con los mismos argumentos
     (máximo 3 intentos, `INJECT_MOST`). Rompe el óvulo-gallina.
  3. **Copia del objeto** (`copy_fp_over`): la cámara elegida en los ajustes
     (`camara_primera`, `VACA_GALIFORNIA_POV_SLOT`) pasa a ser la de primera
     persona. Ahora comprueba que el destino es escribible antes de copiar.
- **Código compartido**: el barrido del pool estaba duplicado en dos sitios;
  ahora es `scan_pool` + `choose_target` + `pool_state`, con dos tests nuevos
  (`the_slot_chooses_which_camera_becomes_first_person`,
  `the_pool_says_what_it_holds`). El destino ya no exige "exactamente 3" ni
  usa siempre la tercera: usa la que diga el ajuste.
- **Diagnóstico**: cada llamada al creador de la cámara en tercera persona se
  registra (las 8 primeras y luego cada 16), con `pool` y `wanted`. Una corrida
  ahora dice por qué la cámara cambió o por qué no.
- **Verificado**: `herramientas\verificar.cmd --engine` → TODO VERDE (541
  archivos sin mojibake, 26 tests del lanzador, 1602 del motor). Motor
  recompilado (`compilar.done` = `0 0`): `runtime\neon-engine.exe` de 14:11
  con las cinco cadenas nuevas presentes a bytes.
- **Sin probar aquí**: que la cámara cambie de verdad en el juego. Hace falta
  una partida; el log dirá qué vio el pool. Detalle y lo que te toca decidir:
  [`docs/INFORME-FABRICA-2026-12-07.md`](docs/INFORME-FABRICA-2026-12-07.md).

## 2026-12-06 (noche) — fábrica de verificación y correcciones de codificación

- **Fábrica**: `herramientas\verificar.cmd [--engine]` — lint de codificación
  (caza mojibake en todo el repo) + `cargo test` del lanzador (y con
  `--engine`, las libs de `vaca-hle`/`vaca-gpu`). Deja `verificar.log` y
  `verificar.done` ("<ok> <fallos>"), como `compilar.cmd`.
- **Corregido el mojibake** en `exo\src\ui\hidpad.rs` (8 cadenas de log con
  tildes y eñes dobles-codificadas: "está", "genérico", "leídos", "menús",
  "buscará" salían rotas) y en la cabecera de `galifornia-ajustes.txt`
  (430 firmas). `GALIFORNIA.exe` recompilado limpio; el viejo
  (con las cadenas rotas) quedó en `runtime\GALIFORNIA.prev-mojibake.exe`.
- **Chroma scrub coherente con su corrección del 6-dic**: la base lo pone a
  `1` (on, el default del motor; off hacía parpadear las copas de los
  árboles), pero los presets seguían forzándolo a `0` después y anulaban la
  corrección. Los presets ya no lo tocan; solo `rt` lo apaga, con el resto de
  los retoques de luz. El test `the_preset_keeps_the_repaint_and_turns_green_off`
  pasa a llamarse `..._and_the_scrub_on`.
- **Test nuevo** `a_legacy_file_with_a_retired_value_keeps_the_default`:
  un `galifornia-ajustes.txt` viejo con `boton_camara=auto` (valor retirado)
  cae al default `view` en vez de envenenar el ajuste.
- **README**: `VACA_RECHECK_TAIL` 8 → 32, que es lo que el lanzador escribe
  ya (la tormenta de arranque cae cuatro veces). RENDIMIENTO.md no se toca:
  describe corridas pasadas medidas con 8.
- Detalle y decisiones pendientes: [`docs/INFORME-FABRICA-2026-12-06.md`](docs/INFORME-FABRICA-2026-12-06.md).

## 2026-12-06 — corrección del cierre `0x80070057`

### Lanzador (tarde)

- **Preflight de driver/caché**: al abrir, si el INF de NVIDIA es más nuevo
  que `host-pipelines.bin`, avisa de que hay que actualizar la caché de
  shaders antes de jugar. Evita el `0x887E0002` y la recompilación de 1.600+
  pipelines a medio camino.
- Nuevo preset **Rendimiento**: la misma base segura, con DLSS **Balanced** y
  **sin FG** (el present de FG se iba a 17 ms y dejaba la GPU esperando).
  No cambia el default **Mejor**.

### Causa

Los presets del 6-dic bajaban `VACA_DYNAMIC_SLOTS` a **262.144** para dejar
más vistas de título. Es el mínimo interno del motor y se agota al cargar una
zona nueva: una tabla de descriptores no se hace y la lista de comandos del
host falla al cerrar con `0x80070057`. Pasó en las corridas de 08:00 y 08:44;
la de 07:33 era la copy queue. El propio historial del 5-dic ya lo avisaba.

### Corregido

- **`VACA_DYNAMIC_SLOTS=393216`** en el ejecutable y en todos los presets
  (el valor de la release estable).
- **Preset `Texturas` retirado**: era el que bajaba a 262.144. Un
  `preset=texturas` viejo cae a `Mejor`.
- Los presets ponen **`VACA_AMBIENT_CHROMA_SCRUB=0`**, no vacío: el motor
  interpreta una variable ausente como filtro verde encendido.
- Los presets **limpian** del proceso `VACA_HW_RT`, `VACA_RAYMISS_KEEP`,
  `VACA_AMBIENT_SPECULAR`, `VACA_AMBIENT_ONCE`, `VACA_PAINTED_EVERY`,
  `VACA_UPLOAD_QUEUE` y `VACA_PIPELINE_FAST_CORES` heredados de una BAT o
  consola; antes el entorno ganaba y podía reaparecer el modo RT.
- El lanzador avisa del fallo del motor gráfico leyendo el final del log, y
  el error de “no encuentro el juego” dice cómo usar `galifornia-rutas.txt`.
- `galifornia-ajustes.txt` vuelve a `filtro_verde=0` y
  `texturas_repintadas=4` (la base sin cabezas fantasma).
- Limpieza de los artefactos de las pruebas: logs, CSV, volcados de crash,
  binarios `.old`, caché temporal `cache\cpu-mirrors` y BATs de ciudad.

### Contrato y texturas dinámicas (tarde)

- La pantalla muestra **lo que el preset aplica** (`mostrado`) y ya no un
  valor que el motor ignora: `preset=mejor` + `dlss=balanced` enseña Quality.
- Al tocar DLSS, FG, modo, reflejos, filtro verde, luz de un rebote o RT, el
  preset pasa a **Personalizado**, para que el ajuste elegido se aplique.
- El preset ya **no fuerza el repintado a vacío**. Las texturas dinámicas
  (caras/manos) se quedaban dos frames viejas y salían cabezas fantasma; la
  base usa `texturas_repintadas=4` (cada 4 fotogramas), no 0.
- `galifornia-ajustes.txt` vuelve a `texturas_repintadas=4`.
- `VACA_PRESENT_QUEUE=1` retirado: el `Present` vuelve al camino clásico. La
  swap chain en cola propia podía saltarse capas del composite; no compensa
  si se pierde la capa de calor o el desenfoque.
- Texturas: `VACA_RECHECK_TAIL=8` (antes 64) y `texturas_repintadas=0` con
  `modelo_dlss=m`, `nitidez=0.3`: el fantasma baja de 64 a 8 frames sin
  repintar los árboles cada frame.
- Diagnóstico de los draws que faltaban: **no eran shaders sin compilar** y
  **no son la capa de calor ni el desenfoque**. El motor de diagnóstico dio:
  `shades ray-tracing hits without BVH` y `a stage of the ray-tracing
  structure builder, which is off`. Son pases RT (reflejos/GI) que se omiten
  a propósito con RT off; no se arreglan con presupuesto ni preload. El motor
  de diagnóstico se retiró y se restauró el estable.
- Presupuestos de compilación de vuelta a los valores seguros (2,5 s pantalla,
  1,5 s compute, 0,5 s resto).
- El preload normal sigue calentando solo las pipelines usadas. `--all`
  (88.721 conocidas, ~15 min) es opcional y no se pone por defecto.
- El preflight de caché usa `%WINDIR%\INF`, no una ruta fija `C:\Windows`.

Los números de 28,9 FPS (Mejor/Normal) y 31,1 FPS (Reflejos) no cambian; el
31,1 era con el stand-in, que `Mejor` ya no usa.

## 2026-12-05 — primera versión

### Rendimiento

- DLSS **Quality** en lugar de DLAA a 1440p.
- Frame Generation **2X**; 3X en RTX 40 requiere el MFG Unlocker y no se usa.
- **Envío separado** (`VACA_SUBMIT_SPLIT=1`): `preparing` 14–17 ms en la
  prueba 17 y 26–31 FPS nativos.
- **Slots dinámicos** 393.216 para evitar tablas sin hacer; A/B de texturas
  con 262.144.
- **Memo de refrescos** de 64 a 256 slots por copia.
- Caché de vistas apagada por defecto; A/B disponible.

### Lanzador y presets

- Un solo **`GALIFORNIA.exe`**; los modos son presets de Ajustes.
- Preset **Mejor** por defecto: Quality, FG2, envío separado y stand-in de
  reflejos (31,1 FPS medidos).
- Presets **Normal** (28,9 FPS), **Reflejos**, **Texturas**, **Caché**, **RT**
  (experimental) y **Personal**.
- `VACA_PIPELINE_FAST_CORES` solo se usa en el `preload`; en la partida se
  quitó para aislar el vídeo negro.
- El `preload` de caché usa `VACA_PIPELINE_FAST_CORES=1` para los pipelines
  lentos, y construye la clave RT cuando el preset es RT.

### Caché y texturas

- El botón **Actualizar caché de shaders** construye la clave correcta:
  `VACA_HW_RT` solo si `trazado_rayos=1`. Antes generaba caché RT y la
  partida normal volvía a traducir.
- La caché de vistas excluye texturas GPU-written (sombras/luces/render
  targets) y solo admite title-written.
- Se revisó la subida de todos los mips/capas y formatos; el límite de
  1.000.000 de descriptores de NVIDIA queda documentado (el título pide
  1.245.184).

### Visual

- Corregido el path de **ray-miss** con estructuras hardware: el miss ya no se
  omite ni se pone a cero con RT/builder activo.
- Modo **reflejos baratos** con screen-space y `VACA_AMBIENT_SPECULAR`, sin
  DXR, como alternativa estable al RT hardware.
- Limpieza de `VACA_HW_RT`, `VACA_RAYMISS_KEEP` y `VACA_AMBIENT_SPECULAR` en
  las BAT normales para no heredar el modo RT.

### Límites conocidos

- RT hardware: device removed (`0x887A0005`) en las pruebas; no se recomienda.
- LOD de árboles, distancia y bokeh: controlados por el título, no por el HLE.
- Personaje blanco: corregido el camino de slots/miss; si reaparece, A/B de
  texturas y revisar `logs`.

## Versiones anteriores

- `GALIFORNIA.antes-rayos.exe`: lanzador previo al arreglo de ray-miss.
- `neon-engine.antes-rayos.exe`: motor previo al arreglo.
- Las cachés de vistas v1–v4 se conservan en `runtime\` como referencia
  histórica.
### Pruebas de caché (6-dic)

- `PRUEBA-20-CUATRO-CONFIGS.cmd`: A/B de `SUBMIT_SPLIT`, `FLUSH_SIFT`,
  `FRONT_SIFT` y `VIEW_CACHE`, 16 fases de 30 s.
- `RECONSTRUIR-CACHE.cmd`: renombra la caché y deja una limpia para reconstruir
  desde Ajustes.
- Revisión de las cuatro mejoras del informe: locks shardeados ya están;
  shader cache ya está packed; PSO blobs y caché global de refrescos quedan
  para una rama con medición, no para la estable.

### Corrida de ciudad

- `CIUDAD-LIMPIA.cmd`: FG off, sin copy queue ni shards experimentales.
- Copy queue retirada: produjo `0x80070057` y texturas corruptas.
- Caché reconstruida: 3 shader misses tras la primera partida.
