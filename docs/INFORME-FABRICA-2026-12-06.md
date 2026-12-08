# Informe de la fábrica — 2026-12-06 (noche)

Bucle: entender el contrato → cambiar poco y verificable → demostrar cada
cambio → dejar pendiente lo que no se puede probar aquí (metodología FTD/ASDD
del documento de referencia: nada de lo que afecta al núcleo se decide en
silencio; se registra y se expone).

## Hecho y demostrado

| Cambio | Evidencia |
|---|---|
| Mojibake corregido en `exo/src/ui/hidpad.rs` (8 cadenas con tildes/eñes dobles-codificadas) y en la cabecera de `galifornia-ajustes.txt` (430 firmas) | lint de `verificar.py`: 540 archivos, 0 problemas; `GALIFORNIA.exe` nuevo con las 3 cadenas corregidas presentes y 0 firmas de mojibake (verificado a bytes) |
| `GALIFORNIA.exe` recompilado (`cargo build --release`, 23 s) | strings limpios en el binario; viejo guardado en `runtime/GALIFORNIA.prev-mojibake.exe` |
| Presets dejan de pisar `VACA_AMBIENT_CHROMA_SCRUB` (la base lo fija a 1; solo `rt` lo apaga) | `cargo test`: 26/26 en `exo`, incluidos `the_safe_base_is_the_default`, `the_performance_preset_uses_balanced` y `real_rays_take_away_the_stand_in_light` (RT sigue en 0) |
| Test nuevo de fichero viejo con valor retirado | `a_legacy_file_with_a_retired_value_keeps_the_default` … ok |
| README sincronizado con `VACA_RECHECK_TAIL=32` | diff del README; RENDIMIENTO.md intacto (es historia medida) |
| Fábrica creada: `herramientas/verificar.cmd [--engine]` | ejecutado: lint OK + 26/26 tests OK; deja `verificar.log`/`verificar.done` como `compilar.cmd` |
| Toolchain Rust instalado (`stable-x86_64-pc-windows-gnu`, el del `rust-toolchain.toml`) | `cargo test` y `cargo build` funcionan en `exo/` |

## Decisiones que te tocan a ti (no las tomé sin más)

1. **Chroma scrub en presets: ahora ON (1).** Tu cambio de hoy en la base
   decía "the scrub stays on", pero el bloque de presets seguía forzando 0
   después y anulaba la corrección (las copas de los árboles volvían a
   parpadear en Mejor/Normal/Rendimiento/Reflejos/Caché). Completé tu
   intención. **Es un cambio visual en runtime que no puedo medir aquí**: si
   al jugar lo ves peor, revertir es borrar 4 líneas en `ajustes.rs` (el put
   del bloque de presets) y volver los 3 tests a "0".
2. **`pov=1` en tu `galifornia-ajustes.txt` vivo** activa el redirector de
   pool de cámaras experimental (`VACA_GALIFORNIA_CAM_POOL`/`CAM_TRY`, RVAs
   fijos del título). No lo toqué: está gateado, validado y documentado por
   ti; solo lo señalo porque es lo más frágil del árbol.
3. **Frente de rendimiento RAM/VRAM/CPU/GPU: no tocado.** No hay forma de
   medir FPS/VRAM aquí (hace falta el juego y la GPU en carga). Cualquier
   cambio en `vaca-gpu` sin medida sería justo lo que pediste no hacer.
   Cuando quieras, el bucle honesto sería: `herramientas/medir.cmd` antes y
   después de cada cambio de motor, comparando las medianas de `logs/bench-*`.

## Cómo se automatiza de aquí en adelante

```bat
herramientas\verificar.cmd            :: lint + tests del lanzador (~1 min)
herramientas\verificar.cmd --engine   :: además tests --lib de vaca-hle/vaca-gpu (lento)
herramientas\compilar.cmd             :: builds y copia a runtime/ (motor+lanzador emparejados)
```

Regla del bucle: ningún cambio se da por bueno sin `verificar.done` con
`0 fallos`. El lint de codificación existe porque este repo ya sufrió el
mojibake dos veces (fuentes y fichero de ajustes); ahora cualquier
e editor/herramienta que vuelva a corromper UTF-8 sale con FAIL en vez de
colarse en el exe.

## Estado del check del engine (a la hora del informe)

`cargo check -p vaca-hle -p vaca-gpu` sobre los cambios sin confirmar del
motor (camview, generic, draw, estilo): **0 errores**, solo warnings
(`unused_mut`, sugerencia `try_update`). El código del motor que tenías
local compila.
