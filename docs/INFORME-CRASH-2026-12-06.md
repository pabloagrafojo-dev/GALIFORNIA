# Informe del cierre `0x80070057` — 6-dic-2026

## Qué pasó

El motor terminó tres veces con el mismo error:

```text
a host command list did not close (El parámetro no es correcto. (0x80070057)):
a command recorded into it was invalid
Vaca: host GPU failure: a host command list did not close
```

`data\7952987A\crashes.log` guardó tres entradas:

| Hora local | Corrida | `VACA_DYNAMIC_SLOTS` | Copy queue |
|---|---|---|---:|
| 07:33:58 | 07:18, `CIUDAD-COLA` | 393.216 | **8 MiB** |
| 08:15:42 | 08:00, preset de la mañana | **262.144** | no |
| 08:46:19 | 08:44, menús con preset `Mejor` | **262.144** | no |

La corrida de 07:48, con **393.216** y sin copy queue, terminó sin error. La
corrida A/B de 06:46, también con 393.216, aguantó 14 minutos.

## Causa

El 6-dic se cambiaron los presets para bajar las tablas dinámicas de
**393.216 a 262.144** y dejar más vistas al título (737.855 en vez de
606.783). Ese valor es el mínimo interno del motor:

- `engine/crates/vaca-gpu/src/descriptor/host.rs`: `DYNAMIC = 1 << 18`
  (262.144). El comentario del propio motor dice que se agotó al entrar una
  zona nueva y que se perdieron hasta 1.900 draws en cinco segundos.
- El valor estable es `PORTABLE_DYNAMIC_DEFAULT = 393.216`; con él no se
  perdió ningún draw en la misma vuelta.
- `docs/HISTORIAL-VERSION-2026-12-05.md` ya documentaba el aviso
  `no free dynamic descriptor slots: a table is not made` con 262.144 y su
  corrección a 393.216.

Cuando se agota el área dinámica, una tabla no se hace y la lista de comandos
del host queda con un comando inválido; D3D12 la rechaza al cerrar con
`E_INVALIDARG` (`0x80070057`). El juego se cierra.

La primera entrada (07:33) es otro camino: la **copy queue** de 8 MiB, que ya
se había retirado por el mismo error. El lanzador nunca la activa, pero una
BAT o una consola pueden dejarla en el entorno.

## Corrección aplicada

1. `VACA_DYNAMIC_SLOTS=393216` en `GALIFORNIA.exe` y en todos los presets
   (`exo/src/ajustes.rs`, constante `DYNAMIC_SLOTS_SEGUROS`).
2. Preset **Texturas** retirado: era el que ponía 262.144. Un
   `preset=texturas` viejo se ignora y queda `Mejor`.
3. `VACA_AMBIENT_CHROMA_SCRUB=0` explícito en los presets: el motor trata la
   variable **ausente** como filtro verde **encendido**. El valor vacío
   anterior no apagaba nada.
4. Los presets tienen la última palabra sobre `VACA_HW_RT`,
   `VACA_RAYMISS_KEEP`, `VACA_AMBIENT_SPECULAR`, `VACA_AMBIENT_ONCE`,
   `VACA_PAINTED_EVERY`, `VACA_AMBIENT_CHROMA_SCRUB`,
   `VACA_UPLOAD_QUEUE` y `VACA_PIPELINE_FAST_CORES`: se quitan del proceso
   hijo antes de arrancar y se aplica lo que diga el menú. Antes, una variable
   heredada del entorno ganaba y podía reactivar el modo RT o la copy queue.
5. El valor vacío de un preset ya no deja vivo el valor anterior de otra
   línea (`put` sustituye, no acumula).
6. El lanzador lee el final del log cuando el juego termina mal y nombra el
   fallo de la lista de comandos o el `device removed`.
7. El error de “no encuentro el juego” explica `galifornia-rutas.txt`.

No se ha reconstruido `runtime\neon-engine.exe`: el motor es el mismo del
5-dic; lo que estaba mal era el entorno que le mandaba el lanzador.

## Verificación

- `cargo test` en `exo`: **23 pruebas, 0 fallos** (incluye
  `the_safe_base_is_the_default`).
- `cargo build --release`: correcto; `GALIFORNIA.exe` nuevo (2.757.344 bytes,
  SHA-256 `E2BB730C…C98EAE`).
- `GALIFORNIA.exe --help`: responde y sale con 0.
- El binario nuevo ya no contiene la cadena `262144`; sí `393216`.
- No se arrancó el juego: la comprobación es de código y del entorno que
  genera el lanzador.

## Artefactos retirados

- `logs\*` (logs del motor, lanzador, preload y CSV de banco).
- `runtime\neon-engine.exe.crash-*` y `.old-*`.
- `GALIFORNIA.exe.old-*`.
- `cache\cpu-mirrors\.tmp*` (12,2 GB de espejos temporales de CPU).
- `data\7952987A\crashes.log`, `heap-writers.tsv` y el temporal de telemetría.
- BATs de prueba `CIUDAD-COLA.cmd`, `CIUDAD-LIMPIA.cmd`,
  `PRUEBA-20-CUATRO-CONFIGS.cmd` y la carpeta `experimental\`.

Se conservan las partidas (`data\7952987A\saves`), la caché de shaders
(`cache\shaders`, `cache\pipelines`) y las imágenes de caché.

## Si vuelve a pasar

1. Comprobar que el `GALIFORNIA.exe` es el del 6-dic (no un `.old`).
2. Usar **Mejor**, sin RT ni BATs viejas.
3. Adjuntar el `logs\galifornia-*.log` de la corrida; la última línea dirá si
   es `0x80070057`, `device removed` u otra cosa.
