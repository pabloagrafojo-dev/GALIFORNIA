# Arquitectura

```text
GALIFORNIA.exe (Rust, exo/)
  ├─ menús, ajustes, mando, precompilación
  ├─ toma game_dir(): game/ al lado, o galifornia-rutas.txt
  └─ arranca runtime/neon-engine.exe con:
       VACA_GAME_DIR, VACA_CACHE_DIR, VACA_DATA_DIR
       VACA_STREAMLINE_DIR, VACA_FIDELITYFX_DIR
       los VACA_* de ajustes y de la BAT

runtime/neon-engine.exe (Rust, engine/)
  ├─ vaca-hle: módulos del título, memoria, XboxBvhBuilder
  ├─ vaca-gpu: D3D12.X → D3D12 del PC
  │    ├─ descriptor/: heap, vistas, caché global de texturas
  │    ├─ draw.rs: estado, draws, barreras, ray-miss
  │    ├─ host.rs: envíos, relay, refrescos, copias
  │    ├─ texture.rs: subida de mips y capas
  │    ├─ pipeline/: shaders, PSOs, caché en disco
  │    ├─ streamline/: DLSS y Frame Generation
  │    └─ hwrt.rs: DXR 1.1 (experimental)
  └─ vaca-shader: traducción de shaders de consola a DXIL
```

## Flujo de un frame

1. El título graba listas D3D12.X.
2. `vaca-gpu` las traduce: recursos, vistas, pipelines, draws.
3. Los buffers de título se refrescan desde memoria de consola solo si
   cambiaron; el envío puede ocurrir en un hilo aparte
   (`VACA_SUBMIT_SPLIT`).
4. El motor envía a la cola directa, copia de vuelta lo que los shaders
   escribieron y presenta.
5. Con DLSS/FG, Streamline se coloca en el present; el frame generado se
   muestra sin volver a simular la escena.

## Cachés

- **Shaders**: por clave de traducción; el botón debe construir la misma
  clave que la partida (`VACA_HW_RT` incluido).
- **Pipelines**: PSOs conocidos y early pipelines; se guardan por adaptador.
- **Vistas**: la caché global solo admite texturas title-written; las
  GPU-written (sombras, luces, render targets) se excluyen para no congelar
  iluminación.
- **Refrescos**: memo por copia de rangos ya comprobados; se invalida con
  escrituras del título.

## Límites de hardware

- Heap de descriptores: 1.000.000 de vistas en NVIDIA.
- El título pide 1.245.184; el reparto estable deja 606.783 vistas de título y
  393.216 slots dinámicos. Bajar los dinámicos a 262.144 agota las tablas y el
  motor falla al cerrar la lista (`0x80070057`).
- RT hardware: DXR 1.1, inestable en este port; los reflejos baratos son
  screen-space.
