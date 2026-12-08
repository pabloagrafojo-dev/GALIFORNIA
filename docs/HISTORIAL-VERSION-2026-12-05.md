> **Nota:** documento histórico. Las BATs que menciona se sustituyeron por los presets de Ajustes (`mejor`, `normal`, `reflejos`, `cache`, `rt`, `personal`; `texturas` se retiró el 6-dic por el fallo de tablas dinámicas). El lanzador actual es `GALIFORNIA.exe`.

# GALIFORNIA — versión mejorada (5-dic-2026)

Build final: `compilar.cmd` **0 0**, motor `290648B1…7F93` (5-dic 10:51),
lanzador `E5B85C74…6AF5` (5-dic 11:33). Esta es la versión que sale de la última tanda de pruebas. No es una promesa de
“30 FPS en todas partes”: es la combinación medida que mejor va y la que deja
más margen para seguir afinando.

## Arranque

- **Versión normal mejorada**: `GALIFORNIA-MEJORADA.cmd` (con
  `VACA_PIPELINE_FAST_CORES=1` para los pipelines lentos).
  - DLSS **Quality** (antes DLAA a 1440p).
  - Frame Generation **2X** (no 3X en RTX 40).
  - **Envío separado** (`VACA_SUBMIT_SPLIT=1`).
  - Caché de vistas apagada; fue la combinación de la mejor corrida.
- **Reflejos baratos (simulación de RT)**: `GALIFORNIA-MEJORADA-REFLEJOS.cmd`.
  - Reflejos screen-space + miss de ambiente (`VACA_AMBIENT_SPECULAR=0.3`,
    `VACA_RAYMISS_KEEP=1`, `VACA_AMBIENT_ONCE=1`), **sin BVH ni DXR**.
  - Estable; no es RT real, pero da parte del aspecto de reflejos/rebote sin
    el TDR del RT hardware.
- **Variante de hilos**: `GALIFORNIA-MEJORADA-HILOS.cmd`.
  - Listas en E-cores (`VACA_LIST_ECORES=1`) y pipelines lentos en P-cores.
  - A/B contra la mejorada normal.
- **A/B de caché**: `GALIFORNIA-MEJORADA-CACHE.cmd` (`VACA_VIEW_CACHE=1`,
  1M texels), para comparar contra la normal que va sin caché.
- **RT hardware experimental**: `GALIFORNIA-MEJORADA-RT.cmd` **no se usa**.
  - El 5-dic a las 10:55 volvió a caer: `0x887A0005`, device removed, con
    `VACA_HW_RT=1`. El arreglo de ray-miss es correcto, pero este port de RT
    no es estable. Se queda solo como diagnóstico.

## Últimos números medidos

- Mejor corrida normal (`10:36`): **30,4–30,9 FPS** a ~5.000 draws; 32,4–32,9 ms;
  preparación 16,6–18,0 ms; copias 9–11 ms; texturas 0,5–0,7 ms.
- Escenas más densas: 24–26 FPS.
- La corrida `prueba-17` con envío separado: **26–31 FPS**, `preparing`
  14–17 ms, espera del cerrojo 0,7 ms.
- `prueba-18` (`GUARD_LOCKFREE`) perdió el dispositivo (`0x887A0006`): **no se
  usa**.
- La corrida normal posterior al RT (`10:55`) dio 27,3 FPS a 4.492 draws y 30,9
  a 3.614; en las zonas de 10.000+ draws bajó a 16–22. No es comparable con la
  mejor corrida de 5.000 draws: si la notas peor que la caché-cerca anterior,
  prueba `GALIFORNIA-MEJORADA-CACHE.cmd` y `...-HILOS.cmd` antes de decidir.
- `prueba-19` planea ~9 envíos de cómputo por frame para una segunda cola; aún
  no está activada.

## Cachés de shaders y pipelines

No se han tocado a ciegas; el estado medido es bueno:

- `shader_hits=4.305`, `shader_misses=0–2`; `left_out`/`dropped` son pases de RT
  sin estrutura, no fallos de traducción.
- `known-shaders.bin` (~194 MB) y `host-pipelines.bin` (~440 MB); 4.735
  pipelines tempranos, 0 fallos de host, `pipeline workers=24`.
- `pipeline known` y el libro de shaders incluyen el estado de pipeline; cambiar
  DLSS/FG no obliga a retraducir shaders.
- Los binds de pipeline ya se evitan en `State::bind` si no cambian; no hay
  “repeated state calls” que coalescer.

**Conclusión:** el problema no era la compilación de shaders/pipelines. La
siguiente mejora de caché es la de **refrescos vacíos** (90 % de los refrescos
conocidos de copiar nada), no otra caché de shaders.

## Flujo CPU/GPU e hilos

- `VACA_SUBMIT_SPLIT=1`: un `vaca-send` envía mientras el hilo principal prepara
  el siguiente envío. Bajó la espera del cerrojo de envío a 0,7 ms y solapó
  CPU/GPU.
- `VACA_FAST_CORES=2` está activo; el mensaje del log que dice `=0` es texto
  fijo antiguo, no el valor real.
- `VACA_WIDE_THREADS=8`, `vaca-list x8`, `relay`, `heap-sync`, `land`, `records`
  y `under` repartidos; no se toca la afinidad sin un perfil que lo justifique.
- La segunda cola de GPU sigue en plan (`VACA_ASYNC_QUEUE=plan`), no activa.

## Texturas y capas

- Pasada de texturas en la corrida buena: **0,5–0,7 ms**; las subidas ya no son
  el cuello.
- Texturas repintadas: ~1.000–2.000 avisos de “changed after upload” por tanda;
  el recheck existente las corrige, pero es el siguiente candidato a caché de
  páginas/niveles.
- **Ray-miss**: con RT hardware activo ya **no se omite** el miss de reflejos
  opacos/alpha; se quitó el `zero_miss_output` en ese camino. Esto afecta a las
  capas de reflejo (suelo, cristal, agua) y evita el grano/halo blanco.
- Capas de calor/alpha: el HLE no tiene un objeto “capa” que cachear; lo que
  controla es el miss de reflejos y la sincronización de texturas. El resto es
  del renderer del título.

## Duplicación y siguiente paso

- **Copias de buffers del título**: 2–6 por frame, **0 continuables**.
- **Estado repetido de listas**: 0.
- **Vistas**: 38.458 nuevas por frame; la caché global cubre las de textura, las
  de buffer/placed/dinámicas no se cachean por los fantasmas que dieron.
- **Refrescos**: 10.155 por frame, **9.028 conocidos de copiar nada**, 33 flushes,
  7,8 ms. Ésa es la duplicación real que queda: una caché de rangos ya
  comprobados sin escritura, por copia y generación, es el siguiente prototipo.
- **Objetos fuera de cámara**: el HLE no recibe cámara/frustum/posición; no se
  puede hacer culling seguro desde aquí. El culling es del título.

## Revertir

- Ajustes anteriores: `galifornia-ajustes.antes-submitsplit-*.txt`.
- Lanzador anterior: `GALIFORNIA.antes-rayos.exe`.
- Motor anterior: `runtime\neon-engine.antes-rayos.exe`.
- Cachés v1–v4: `runtime\neon-engine.view-cache-v*.exe`.

## Lo que hay que probar

1. `GALIFORNIA-MEJORADA.cmd`, 4 minutos en la misma calle de día.
2. Si va bien, `GALIFORNIA-MEJORADA-RT.cmd` **solo para probar RT**, con
   `CAPTURAR-FOGONAZOS.cmd` si aparece un flash.
3. Para el RT barato: `GALIFORNIA-MEJORADA-REFLEJOS.cmd`; para hilos:
   `GALIFORNIA-MEJORADA-HILOS.cmd`.
4. Pásame el log de la corrida normal y, si hay RT, el punto exacto del fallo;
   con eso se decide si el RT se queda como experimental o se retira.

No se ha arrancado el juego en esta build.

## 9. El fogonazo blanco del 11:06: lo que dice el log

La captura no era un fogonazo de pantalla completa: el fondo estaba bien y
lo quemado era el personaje (piel, manos, camiseta). En esa corrida, el log
muestra dos cosas a la vez:

1. **`no free dynamic descriptor slots: a table is not made n=11`** a las
   11:06:25, 17 s antes de la captura. El heap dinámico iba con el valor
   antiguo de 262.144; al agotarse, una tabla no se hizo y el material del
   personaje se quedó sin su vista/iluminación correcta.
2. **`VACA_RAYMISS_KEEP=1` heredado del entorno** (la línea dice “del
   entorno; GALIFORNIA habría puesto vacío”), probablemente de haber probado
   el BAT de RT/reflejos. Sin RT activo, forzar el miss puede dar luz de cielo
   de más en piel y ropa.

Corregido en esta build:

- `VACA_DYNAMIC_SLOTS=393216` por defecto y en los BAT (antes 262.144).
- La versión normal **limpia** `VACA_HW_RT`, `VACA_RAYMISS_KEEP` y
  `VACA_AMBIENT_SPECULAR` antes de arrancar, para que no herede el modo RT.
- El modo reflejos baratos sigue poniendo sus valores a propósito.
- Si el aviso vuelve con 393.216, el siguiente escalón es 524.288, que es el
  máximo seguro con la vista de 1.000.000 de NVIDIA.

Esto no toca píxeles ni caché de vistas: es la tabla de descriptores y el
entorno del proceso. Es la corrección que el log señala; hay que probarla en
la misma calle antes de darla por cerrada.

## 10. Duplicado de caché del botón (corregido) y última velocidad

**El botón “Actualizar caché de shaders”** lanzaba `neon-engine.exe preload`
con `VACA_HW_RT=1` siempre. La partida normal arranca con `VACA_HW_RT` vacío,
y `shader_cache` mete ese interruptor en la clave: el botón fabricaba shaders
de RT que la partida normal no usaba, y luego los traducía otra vez. Eso era
el duplicado de caché.

Corregido:

- `Precarga::start` recibe `hw_rt` y solo pone `VACA_HW_RT=1` si el ajuste
  `trazado_rayos` está encendido; si no, lo quita del entorno del preload.
- El botón pasa `self.ajustes.on("trazado_rayos")`, así que construye la
  misma clave que usará la partida.
- Tests del lanzador: **20/20**. Build: **0 0**.
- La caché vieja de RT que ya esté en disco no se borra; simplemente deja de
  ser la que se fabrica por defecto.

**Velocidad medida con la build nueva:**

| Modo | FPS nativos mediana | p5 | p95 | Frame | Draws |
|---|---:|---:|---:|---:|---:|
| Normal | **28,9** | 24,1 | 38,7 | 34,6 ms | 7.208 |
| Reflejos baratos | **31,1** | 25,8 | 35,6 | 32,2 ms | 6.804 |
| Hilos E-cores | 25,4 | 17,4 | 35,7 | 39,3 ms | 6.104 |

- **Hilos E-cores no ayuda**; se queda como A/B y no como versión.
- Los **slots dinámicos** ya no muestran `no free dynamic descriptor slots` en
  las corridas nuevas.
- La duplicación que queda es la de **refrescos vacíos**: ~7,5 ms/frame, no la
  de shaders/pipelines. Ése es el siguiente prototipo, no otra caché de vistas.
- Con FG 2X, en pantalla se ve ~2x: ~58 FPS en normal y ~62 en reflejos, pero
  el render real es el de la tabla.

**Recomendación:** `GALIFORNIA-MEJORADA-REFLEJOS.cmd` si no reaparece el
blanco del personaje; `GALIFORNIA-MEJORADA.cmd` como opción conservadora.

## 11. Refrescos y botón de caché: último ajuste

### El botón de caché ya fabrica la clave correcta

Antes: `Precarga::start` lanzaba `neon-engine.exe preload` con
`VACA_HW_RT=1` **siempre**, aunque la partida normal arrancase con
`VACA_HW_RT` vacío. Como ese interruptor entra en la clave del shader cache,
el botón construía shaders de RT que la partida normal no usaba y luego ésta
volvía a traducir. Duplicado real, no sospecha.

Ahora:

- `Precarga::start(..., hw_rt)` recibe el ajuste.
- Con `trazado_rayos=0` hace `env_remove("VACA_HW_RT")`; con `1` lo pone.
- El botón pasa `self.ajustes.on("trazado_rayos")`.
- La caché antigua de RT que ya esté en disco no se borra, pero ya no se
  fabrica por defecto.
- Tests del lanzador: **20/20**.

**Cómo comprobarlo:** con la partida cerrada, pulsa “Actualizar caché de
shaders”; al terminar, el `preload-*.log` no debe construir la variante RT si
`trazado_rayos=0`. La siguiente partida no debería volver a traducir esos
shaders.

### Refrescos: memo de 64 a 256 slots

La memo de `Shadow` (`VACA_RANGE_MEMO`, encendida por defecto) recuerda los
rangos que ya se demostraron enteros. Tenía **64 slots** por copia; en las
copias grandes del mundo se olvidaban rangos entre envíos y se volvían a leer
y comparar: los `9.028 de 10.155 refrescos conocidos de copiar nada`.

Ahora tiene **256 slots** (24 bytes cada uno; ~28 MB con 4.565 copias), cuatro
veces más pruebas recordadas. No cambia la corrección: un slot solo evita
volver a leer; una escritura lo invalida como antes. Es el ajuste que ataca
directamente los refrescos duplicados.

Build instalada:

- `compilar.cmd`: **0 0**.
- Motor: `4CCFF586…1574` (11:40).
- Lanzador: `E5B85C74…6AF5` (11:33).
- No se ha arrancado el juego.

Lo que queda medido: HILOS E-cores es peor (25,4 FPS de mediana frente a 28,9
de la normal y 31,1 de reflejos baratos). Se descarta como versión.

## 12. Árboles, LOD, bokeh y carga de texturas

**Los árboles que aparecen y desaparecen no los puede tocar el HLE.** El LOD,
la distancia de representación, el número de polígonos de cada malla y el
bokeh/DOF son decisiones del renderer del título: al HLE le llegan las listas
de dibujo ya culled y con el LOD elegido. No hay una variable `VACA_LOD` ni
una cámara en la capa que permita cambiarlo sin reescribir la lógica del
juego. Cualquier “arreglo” desde aquí sería inventar geometría o visibilidad,
y eso es peor que el pop-in.

**Lo que sí se puede y se ha revisado: la carga de texturas.**

- El upload copia **todos los mips y todas las capas**, conservando el
  formato; las vistas de profundidad/stencil no se suben (son del camino GPU).
- Las texturas title-written (color, specular, roughness, emisivas) van por
  el camino normal; las GPU-written (sombras, luces, render targets) quedan
  fuera de la caché de vistas, que es lo correcto para no congelar luces.
- **Límite real encontrado:** el heap de descriptores de NVIDIA admite
  1.000.000 de vistas. El título pide **1.245.184**; con 393.216 dinámicos
  sólo caben **606.783** de título, y las vistas por encima leen un slot null.
  Ese aviso ya existía antes de este cambio. Con 262.144 dinámicos caben
  **737.855** de título, pero vuelve el riesgo de quedarse sin tablas
  dinámicas (el blanco del personaje de la captura).
- Por eso **no cambio el reparto por defecto**. Dejo
  `GALIFORNIA-MEJORADA-TEXTURAS.cmd` como A/B: da 131.072 vistas más al
  título; si no aparecen tablas sin hacer, úsala para escenas con muchas
  capas de material; si aparece el personaje lavado, vuelve a la normal.
- Las **re-subidas repetidas** que llena el log (200+ en una tanda) son en su
  mayoría texturas dinámicas del título (vídeo/UI/repintados), no los mips
  estáticos de los árboles; la pasada de texturas cuesta sólo 0,5 ms.
- **Shader cache/pipeline**: 0 misses en la última corrida; 0 fallos. La
  caché del botón ya se fabrica con la clave correcta (sin `VACA_HW_RT`
  cuando la partida va sin RT).

**Velocidad de la última corrida (31,8–33,5 FPS nativos a ~6.000 draws):**
`preparing` 17–18 ms; refrescos 7,1–7,2 ms (7.238 de 8.328 conocidos de
copiar nada); copias 1,3 ms; texturas 0,5 ms; GPU 93 %. La memo de 256 slots
baja algo los refrescos, pero el límite de descriptores y el LOD del título
siguen ahí.

**Entrega:** la versión estable es `GALIFORNIA-MEJORADA.cmd`; para el aspecto
de reflejos, `GALIFORNIA-MEJORADA-REFLEJOS.cmd`; para probar el reparto de
descriptores, `GALIFORNIA-MEJORADA-TEXTURAS.cmd`. RT hardware sigue fuera.

