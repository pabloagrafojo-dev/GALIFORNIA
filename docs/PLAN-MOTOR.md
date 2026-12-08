# Plan para rehacer el motor — 2026-12-07

Estrategia, no código. Parte de lo medido en `docs/ESTADO-2026-12-07.md`. Las ganancias son
hipótesis hasta que la fase 0 las confirme; ninguna se da por buena sin su medida.

## Objetivo y cómo se mide

- **Meta:** 33,3 ms por fotograma a 8.000 draws (hoy 39 ms), con menos de 0,5 tirones >100 ms por
  minuto y 30 minutos sin perder la tarjeta. Hay que quitar unos 6 ms.
- **Medida única:** misma ruta, 4 minutos, y se compara el ajuste `fijo + ms por 1.000 draws`
  (hoy 26 + 1,6), no la mediana, que depende de la escena.
- **No es meta:** los vatios. Subirán si la tarjeta deja de esperar, pero se persiguen milisegundos.

## Principio: no reescribir, reordenar

Se conserva lo que funciona y costó meses: traducción de shaders, módulos del juego, cachés.
Lo que se rehace es el camino del fotograma: hoy cada orden del juego se traduce y se envía casi
una a una; el motor nuevo graba el fotograma, lo analiza y envía una versión compactada.
Cada pieza entra con interruptor, se mide sola y se puede apagar. Sin eso no se puede saber qué
ayudó ni qué rompió (el lote sin interruptores del 7-dic perdió la tarjeta y hubo que retirarlo entero).

## Lo que se sabe del coste (7-dic)

- Tarjeta: 26,5 ms en 1.033 cambios de pipeline por fotograma; 48 pases suman 11,6 ms y los otros
  ~1.000 unos 15 ms (15 us cada uno). Además 2,5-4,5 ms en listas propias de sincronía y comparación.
- CPU: un hilo prepara los envíos durante 17-22 ms; el present con Frame Generation espera a la tarjeta.
- Por fotograma: ~55.000 órdenes, ~6.400 ejecuciones indirectas, ~1.600 dispatch, ~206 listas en 19 envíos.
- Descartado como causa principal: la memoria del juego en RAM (prueba 21).
- **No se sabe** por qué cada cambio de pipeline cuesta 15 us en una 4090. Es la pregunta de la fase 0.

## Fase 0 — Banco de pruebas y modelo de coste (primero, sin esto no se toca nada)

1. **Bucle de trabajo en Windows.** Un solo editor con consola en el PC: compilar, `verificar.cmd
   --engine`, lanzar y leer el log sin pasos manuales. Hoy cada ciclo depende de que el jugador compile y juegue.
2. **Fotograma repetible.** Grabar la corriente de órdenes ya traducidas de unos fotogramas y poder
   reproducirla sin el juego (el motor tiene piezas de repetición: `VACA_REPLAY_KEEP`, la corrida
   `VACA_GPU_TIMING`; hay que ver cuánto sirve). Da dos cosas: medir un cambio en segundos y comparar
   la imagen resultante con una de referencia, píxel a píxel.
3. **Modelo de coste.** Con una captura de PIX o Nsight sobre ese fotograma, repartir los 15 us por
   cambio entre: barreras de estado, cambio de firma raíz y tablas de descriptores, ejecución indirecta
   con su pase de recorte, dispatch pequeños con barrera, lecturas por PCIe y nuestras marcas de tiempo.
- **Puerta de salida:** una tabla que explique al menos el 90 % del fotograma de tarjeta. Decide el
  orden de las fases 2 y 3.

## Fase 1 — Lo barato y medible (días)

- Dejar fuera pases que solo alimentan el trazado de rayos, que está apagado. Candidato:
  `CS_ShadowTileBalanceRTCost` (1,5 ms). A/B con vigilancia de sombras.
- Quitar del fotograma el trabajo de diagnóstico que no haga falta en juego.
- Decidir con `prueba-20` si el parpadeo de árboles es la máscara en los pases de profundidad.
- **Puerta:** cada cambio, -0,5 ms o más a igual escena, o se retira.

## Fase 2 — Envío compactado (el grueso de la ganancia esperada)

- **Estado redundante:** no reenviar a la tarjeta lo que ya tiene (pipeline, firma, tablas, barreras).
  Hoy 4.465 de 6.400 indirectas llegan "tras un cambio de enlace"; hay que saber cuántos son reales.
- **Tablas de descriptores persistentes:** reutilizar entre fotogramas las tablas que no cambian
  (hoy se montan ~13.800 nuevas por fotograma; es el mayor coste de CPU de la traducción).
- **Listas propias dentro de las del juego:** fundir la sincronía y la comparación (2,5-4,5 ms) en
  los envíos existentes o sustituirlas por la fase 3.
- **Menos listas, más largas:** agrupar las 206 listas en los envíos mínimos que respeten el orden.
- No se reordenan draws del juego: el orden forma parte del resultado.
- **Puerta:** -3 ms de tarjeta y `preparing` por debajo de 12 ms, imagen idéntica en el fotograma repetible.

## Fase 3 — Modelo de memoria

La consola comparte memoria entre CPU y tarjeta; el PC no. Hoy el motor lo resuelve comparando
y copiando cada fotograma. El modelo nuevo clasifica cada bloque por cómo lo usa el juego:

- geometría y texturas que no cambian: una sola subida a la tarjeta, sin comparar más;
- datos que la CPU reescribe cada fotograma: anillo de subida;
- datos que escribe la tarjeta y lee la CPU: copia de vuelta solo de lo que se lee.

La clasificación sale de la vigilancia de escrituras que ya existe, no de comparar contenido.
- **Puerta:** PCIe por debajo de 2 GB/s y las listas de comparación fuera del fotograma.
- **Riesgo alto:** un bloque mal clasificado es imagen vieja o pérdida de tarjeta. Entra por clases,
  de la más segura a la menos, con el fotograma repetible como red.

## Fase 4 — Pipelines sin tirones

- Compilar al crear el pipeline, no al primer uso, con cola por prioridad y sin bloquear el fotograma.
- Variantes de máscara creadas con su pipeline base.
- Estudiar si el juego trae su lista completa de pipelines para compilarla entera fuera de la partida.
- **Puerta:** cero fotogramas >100 ms por compilación en zona ya visitada, y menos de 5 en zona nueva.

## Fase 5 — Deudas de corrección (van en paralelo, no dan FPS)

- **Magenta:** el juego usa 1.245.184 vistas y el host da 1.000.000; hace falta remapear índices en
  los shaders traducidos. Obliga a rehacer la caché de shaders una vez.
- **Árboles:** máscara en pases de profundidad, con un shader validado y detrás de interruptor.
- **Sombras que desaparecen:** sin causa; candidato, las teselas que el juego asigna a rayos.
- **Cámara en primera persona:** línea aparte (registro del nodo de órbita).

## Fase 6 — Presentación

Sacar el present con Frame Generation del hilo que prepara envíos, para que no se esperen entre sí.
Solo después de la fase 2: hoy la espera es a la tarjeta y moverlo no ganaría nada.

## Reglas de trabajo

- Un cambio por compilación, con interruptor y con su medida antes/después en la misma ruta.
- Cada motor que se prueba se guarda con nombre; volver atrás es copiar un archivo.
- Puerta de estabilidad antes de aceptar nada: 10 minutos sin `device removed`.
- Riesgo alto (fases 2 y 3): diseño escrito y decisión registrada antes de programar.
- `docs/ESTADO-*.md` se actualiza al cerrar cada sesión con lo medido, no con lo esperado.

## Lo que este plan no promete

- Que la fase 0 confirme las hipótesis: si los 15 us por cambio son coste del driver que no se puede
  evitar, el techo estará por debajo de la meta y habrá que completar con resolución interna.
- Plazos: fase 0, una o dos semanas con el bucle en Windows; fases 2 y 3, semanas cada una.
