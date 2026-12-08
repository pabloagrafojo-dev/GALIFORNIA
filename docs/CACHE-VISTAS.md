# Prueba de la caché global de vistas

**Prototipo del 5-dic-2026.** Interruptor: `VACA_VIEW_CACHE=1`.
Por defecto está **apagada**: el juego arranca exactamente como R39d si no se pone nada.

## Qué se ha implementado

En `engine/crates/vaca-gpu/src/descriptor/host.rs`:

- Una caché **global** (32 shards, concurrencia por shard) de descriptores de **vistas de textura**
  ya construidos, indexada por las palabras del registro (`words`) y validada contra el recurso,
  la copia anfitriona y el nivel/base (`shader_view_key`).
- El descriptor de origen se guarda en un heap de CPU propio, no visible a los shaders, y se
  copia a la ranura dinámica de la lista. Se evita `make` (crear la vista), no la asignación de
  la ranura de la tabla.
- Entradas con TTL (`VACA_VIEW_CACHE_FRAMES`, por defecto 240) y tope
  (`VACA_VIEW_CACHE_SLOTS`, por defecto 65.536). Las caducadas sueltan su recurso; las ranuras del heap de la caché no se reutilizan, para que un descriptor de origen no cambie mientras otra lista lo copia.
- Estadísticas en el log: `global view cache (VACA_VIEW_CACHE=1)` con `lookups`, `hits`,
  `inserts`, `expired`, `full` y `hit_rate`.

Se han dejado fuera, por seguridad, las vistas de constantes, las de BLAS/TLAS, las que tienen
“raw twin”, las de buffers, las vistas de memoria *placed* (streaming) y las de texturas
*tiled*. La caché **no sustituye** el camino actual: si no hay acierto, se hace exactamente lo de
antes.

Además, en un acierto se copia el descriptor también a la cache **del hilo** y se registra en
`views.made`. Así la tabla llama a `listed_view` y corre el pase `readable`/de actualización de
texturas como en una vista recién hecha. Sin eso, el descriptor se usaba sin ese pase: era la
causa probable de fantasmas y halos.

## Afinado del 5-dic (segunda build)

La primera build enseñó el problema: los fantasmas y halos venían de que un acierto de la caché
global no dejaba la vista en la caché del hilo, así que la tabla no ejecutaba el pase
`listed_view`/`readable` de actualización de texturas. La segunda build:

- copia el descriptor también a la caché del hilo y lo registra en `views.made` (el pase de
  lectura/actualización corre como en una vista recién hecha);
- solo cachea **vistas de textura** (no buffers), **no placed** (streaming/aliasing) y **no
  tiled**;
- valida también **ancho, alto, mips y formato** de la copia anfitriona, para no reutilizar una
  vista de una copia que creció o cambió de forma;
- aplica `VACA_VIEW_CACHE_MAX_TEXELS` (por defecto 4.194.304) como proxy de proximidad: las
  texturas más grandes, normalmente las de cerca, se saltan la caché.

Si aún ves halos, baja el tope (`VACA_VIEW_CACHE_MAX_TEXELS=1048576` o `0` para quitarlo) y
compara fases. La cámara real no está disponible en el camino DLSS: el HLE no recibe una
posición por objeto; por eso el afinado usa tamaño de textura y estabilidad, no una distancia
real.

## Estado de esta build

Compilado e instalado el **5-dic-2026 a las 09:44** (`compilar.done = 0 0`), cuarta build con la
criba de texturas que la GPU escribe. El binario instalado es `runtime\neon-engine.exe` (hash
`CE4C32E0…62F69A`). El original anterior al prototipo esta en
`runtime\neon-engine.antes-view-cache.exe`; las versiones anteriores de la cache, en
`runtime\neon-engine.view-cache-v1.exe`, `...-v2.exe` y `...-v3.exe`.
`herramientas\volver-antes-cache-vistas.cmd` restaura el original.

## Ajustes actuales de imagen (5-dic, 10:00)

- `dlss=quality` (antes `dlaa`: 1440p nativo saturaba la 4090).
- `m_envio_separado=1` (`VACA_SUBMIT_SPLIT`): la prueba 17 estable, 26–31 FPS y `preparing`
  14–17 ms. Se puede poner a vacío para volver al envío de un solo hilo.
- `fg=2` (2X), `m_forzar_mfg` vacío: 3X en una RTX 40 sin MFG Unlocker daba fallos de present.
- `texturas_repintadas=1`.
- Baseline sin caché: `herramientas\prueba-15-dlss-quality-fg2.cmd`.
- Con caché cerca: `herramientas\prueba-16-calidad-fg2-cache-cerca.cmd`.

## Compilar

Con el juego y GALIFORNIA cerrados:

```bat
C:\GTA6\GALIFORNIA\herramientas\compilar.cmd
```

Tiene que terminar en `0 0` en `herramientas\compilar.done`. Si falla con `rustc.exe`
`0xc0000096`, es el fallo del equipo descrito en el informe; reintentar con el PC en frío.

## Probar

**A/B en caliente** (recomendado): doble clic en

```bat
herramientas\prueba-13-cache-vistas.cmd
```

El motor alterna la caché cada 30 s. Juega 5 minutos en la misma zona y mira el registro.
En la línea de FPS aparece la fase (`F<n>`) y `VACA_AB=30,VACA_VIEW_CACHE`.

**Encendida fija, para una primera prueba de humo**:

```bat
herramientas\prueba-13-cache-vistas-fija.cmd
```

**Si quedan halos en texturas grandes**, prueba el tope de texels más bajo:

```bat
herramientas\prueba-13-cache-vistas-cerca.cmd
```

**Para medir el techo de FPS** (más riesgo visual, admisión inmediata y sin tope de textura):

```bat
herramientas\prueba-13-cache-vistas-maxima.cmd
```

Así se separa “la caché no da más FPS” de “la caché da FPS pero se ve mal”.

O a mano:

```bat
set VACA_VIEW_CACHE=1
GALIFORNIA.exe
```

## Qué mirar en el log

Archivo `logs\galifornia-<fecha>.log` (se puede abrir con un editor de texto):

- `global view cache (VACA_VIEW_CACHE=1)` — `hit_rate` y `inserts`. Si el hit rate es bajo, la
  caché no sirve para esa escena; no hay que forzarla.
- `descriptor tables per frame ...` — las vistas nuevas y “taken from an earlier list”; el
  contador de hits de la caché global es el que manda.
- `draws and dispatches whose binding failed` — `no free table slots`; la caché **no** reduce el
  número de ranuras dinámicas, solo evita reconstruir la vista.
- Línea de fotograma (`fps`, `ms/frame`, `preparing`, `copies`) y la auditoría
  `shader cache and pipeline audit` (`dropped_per_frame`).
- En la ventana, la fase del A/B se ve en el título/FPS si `fps_vista` está activo.

## Qué mirar con los ojos

Sobre todo en movimiento: **pelo**, **texturas del asfalto/edificios**, **coches**, **árboles**,
**sombras de las ruedas**. Si algo parpadea, se queda viejo o desaparece, cierra y arranca sin
`VACA_VIEW_CACHE`; el informe debe decir en qué fase pasó.

## Volver atrás

- Binario: `herramientas\volver-antes-cache-vistas.cmd` restaura el motor anterior.
- En ejecución: no pongas `VACA_VIEW_CACHE` (o pon `VACA_VIEW_CACHE=0`) y arranca normal. La
  caché está apagada por defecto.
- En código: los cambios están localizados en `descriptor/host.rs` (bloque “Caché global de
  vistas” + dos puntos de integración en `make_listed_in`) y en una línea de log en `host.rs`.
  Hay una copia del archivo modificado en `herramientas\_claude\view-cache-prototype\` para
  comparar; el camino sin `VACA_VIEW_CACHE=1` es el de R39d.

## Límites de esta prueba

- No es una caché de objetos ni de visibilidad: el HLE no tiene el árbol ni la cámara. Si el
  árbol desaparece porque el juego no lo manda, esta caché no lo dibuja.
- La cámara real no está disponible en el camino DLSS: por eso el ajuste fino usa **estabilidad
  temporal + tamaño de textura (texels)** como proxy de proximidad, no una distancia real por
  objeto. La estabilidad de admisión es la que más se acerca a “lo que se queda”: lo que no
  repite entre fotogramas no entra. `VACA_VIEW_CACHE_MAX_TEXELS=0` quita el tope; un valor menor (p. ej. 1.048.576) cachea
  solo texturas más pequeñas/lejanas.
- No arregla por sí sola los “no free table slots”: la ranura dinámica de la tabla se sigue
  pidiendo; solo se evita volver a construir la vista.
- El descriptor de origen se guarda en un heap que se filtra a propósito hasta cerrar el proceso
  (una sola vez, unos MiB); no es una fuga por frame.
- Si el juego se ve mal con la caché, el resultado es un no-go; no se queda encendida.
