# Informe de la fábrica — 2026-12-07 (cierre del bucle)

Lo que queda hecho, que está demostrado y que necesita una partida tuya para
saber si funciona. Misma regla que el 06: nada del núcleo se decide en
silencio; lo que no se puede probar aquí se registra y se expone.

## 1. El diagnóstico (esto si está demostrado)

Tres corridas tuya (06-dic 21:56 y 07-dic 10:32, y las anteriores) con
`pov=1` y `camara_primera=3` terminaban todas igual:

```
GALIFORNIA camera: gave up, View taps did not bring the first-person camera taps=0 seen=1
```

y **ni una línea de diagnóstico del pool de cámaras en 37 partidas**. La causa
no era un ajuste: era el orden de la cadena.

1. El redirect del pool (`redirect_third_camera`) solo se lanzaba desde
   `first_person_made`, o sea cuando el título *crea* una cámara en primera
   persona.
2. El título solo crea esa cámara cuando el jugador cambia a ella.
3. Este título no tiene botón para cambiar a primera persona
   (`camFirstPersonOrFreeCam` existe pero nada lo pulsa).

Ovulo-gallina: nunca se crea, nunca se mira el pool, la cámara 3 sigue en
tercera persona y el log no dice nada. Por eso llevaba 37 corridas sin
diagnóstico.

## 2. Lo que cambié (código, con su prueba)

`engine/crates/vaca-hle/src/camview.rs`. Con `pov=1` (el lanzador escribe
`VACA_GALIFORNIA_CAM_POOL=1`) hay ahora **tres entradas** en vez de una:

| Entrada | Qué hace | Riesgo |
|---|---|---|
| `watch_pool` | Vigila el pool desde el arranque (cada 2 s, 5 min). Escribe en el log qué contiene (`objects=… fp=… thirds=…`) y copia en cuanto aparezca una cámara en primera persona y la elegida por ti. **Solo de lectura hasta que hay algo que copiar.** | Bajo: lectura + una copia ya probada |
| `third_person_made` / `third_person_after` | Usa el creador de la cámara en tercera persona (`0x143236290`) para crear una cámara en primera persona nuestra, con los argumentos que el título le dio. Máximo 3 intentos (`INJECT_MOST`). | **Medio-alto**: llama a una función del título |
| `copy_fp_over` | Copia el objeto de primera persona sobre la cámara que diga `camara_primera`. Ahora **comprueba que el destino es escribible** antes de copiar (antes no). | Bajo |

Además:

- **El barrido del pool estaba duplicado** (dos copias casi idénticas del mismo
  bucle, una en `redirect_third_camera` y otra en `patch_third_camera_once`).
  Ahora es `scan_pool` + `choose_target` + `pool_state` + `copy_fp_over`.
- **El destino ya no es "la tercera siempre"**: usa `VACA_GALIFORNIA_POV_SLOT`
  (`camara_primera` de los ajustes). Con tu `3` el resultado es el mismo que
  antes; con `4` (default) cae en la última que haya, y con `1`/`2` en esa.
- **Se quitó la condición "exactamente 3 cámaras en tercera"**: si el pool
  tiene 2, se usa la que haya y se dice en el log.
- **Diagnóstico en cada llamada** al creador de la cámara en tercera persona
  (las 8 primeras y luego cada 16), con `pool` y `wanted`.

## 3. Evidencia (lo que se puede comprobar sin ejecutar el juego)

```
herramientas\verificar.cmd --engine
  [1] lint codificación: 541 archivos leídos, 0 con problemas
  [2] cargo test exo                    : 26 passed; 0 failed
  [3] cargo test engine --lib           : 1602 passed; 0 failed
  VERIFICACIÓN: TODO VERDE
```

Tests nuevos (pasan):

- `the_slot_chooses_which_camera_becomes_first_person` — el ajuste elige qué
  cámara pasa a ser la de primera persona, y un pool más pequeño no da destino.
- `the_pool_says_what_it_holds` — el texto del log es estable.

Binarios (`herramientas\compilar.cmd`, `compilar.done` = `0 0`):

- `runtime\neon-engine.exe` — 14:11, 88 MB. Las cinco cadenas nuevas están
  dentro (comprobado a bytes: "the pool as it stands",
  "galifornia-camera-watch", "the watch gave up after five minutes",
  "the title called the third-person camera's creator",
  "now IS the first-person camera").
- `GALIFORNIA.exe` — sin cambios de código del lanzador en esta ronda, sigue
  emparejado (mismo md5 que `exo\target\release`).

## 4. Lo que NO puedo probar aquí (necesita tu partida)

**Si la cámara cambia de verdad.** No hay forma de ejecutar el título desde
aquí. Lo que sí puede hacer es que **la próxima corrida diga la verdad**:

Abre `GALIFORNIA.exe`, entra en una partida y mira `logs\galifornia-*.log`:

| Qué ves en el log | Qué significa |
|---|---|
| `the title called the third-person camera's creator made=N` | El hook dispara: el creador existe en esta build |
| `the pool as it stands objects=… fp=true thirds=…` | El pool está arriba y hay cámara en primera persona |
| `the camera the player chose now IS the first-person camera` | **Funcionó**: la cámara 3 es la de primera persona |
| `fp=false` todo el rato | El título no creó la cámara en primera persona: la inyección tampoco bastó |
| `the watch gave up after five minutes` | Se acabó la vigilancia; el pool nunca mostró nada |
| Ninguna línea del pool | El hook no se instaló: mira las líneas de `install` de arriba |

Pega el trozo del log y sigo desde ahí: con una sola corrida ya se sabe si el
problema es el hook, el pool o la copia.

(Ese es el único paso que falta: una partida y el log.)

## 5. Decisiones que te tocan a ti (no las tomé en silencio)

1. **La inyección llama a una función del título.** `third_person_after`
   hace `transmute` de `0x143236360` (el creador de la cámara en primera
   persona) y la llama con los cuatro argumentos que el título pasó al
   creador de la tercera. El informe 5.4 dice que tienen la misma ABI y el
   mismo prólogo, pero **eso no está verificado en runtime**. Si el título
   revienta al entrar en una zona, lo primero que hay que probar es quitar la
   inyección y dejar solo la vigilancia: en `third_person_made`, cambiar la
   condición `if !pool_on() || PATCHED…` por `if true || …` (una línea) desactiva
   las tres inyecciones y deja solo el `watch_pool`.
2. **`VACA_GALIFORNIA_CAM_TRY=1` sigue activo con `pov=1`** (lo escribe el
   lanzador). Es la ruta de "escribir bytes a ciegas" que la corrida 185447
   descartó: encontró el byte pero ni 3 ni 4 traían la primera persona. Con la
   vigilancia del pool ya no hace falta. **No lo quite sin decirmelo**:
   es de tus ajustes, no míos. Si quieres, lo dejo solo detrás de una variable.
3. **El rendimiento RAM/VRAM/CPU/GPU sigue sin tocarse.** No hay forma de
   medir FPS/VRAM desde aquí. Cuando quieras, el bucle honesto es
   `herramientas\medir.cmd` antes y después de cada cambio de motor, comparando
   las medianas de `logs\bench-*`.

## 6. Cómo se automatiza de aquí en adelante

```bat
herramientas\verificar.cmd            :: lint + tests del lanzador (~1 min)
herramientas\verificar.cmd --engine   :: además tests --lib de vaca-hle/vaca-gpu (~4 min)
herramientas\compilar.cmd             :: builds y copia a runtime/ (motor+lanzador emparejados)
```

Regla del bucle: ningún cambio se da por bueno sin `verificar.done` con
`0 fallos`, y cada tarea lleva su evidencia (test, log o salida real).
