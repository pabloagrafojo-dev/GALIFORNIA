# Contribuir

Gracias por querer mejorar GALIFORNIA.

## Antes de abrir un PR

1. Lee [RENDIMIENTO.md](RENDIMIENTO.md) y [TERCEROS.md](TERCEROS.md).
2. Comprueba que no estás subiendo:
   - `game/` ni archivos del juego;
   - `cache/`, `data/`, `logs/`, `mediciones/`;
   - DLL/EXE de Microsoft, NVIDIA o AMD;
   - tu `galifornia-ajustes.txt` si contiene rutas o datos personales.
3. Ejecuta las comprobaciones:

```bat
cd engine
cargo test --locked

cd ..\exo
cargo test
```

4. Si tocas rendimiento, adjunta una medida A/B con la misma escena y duración.

## Estilo de código

- Rust formateado con `cargo fmt` y sin warnings nuevos.
- Cambios pequeños y con una justificación medible.
- No mezclar en un PR: caché, ajustes de imagen, RT y documentación.
- Los A/B de diagnóstico van en `herramientas/`, documentados y con su
  medición; no se dejan BATs de prueba en la raíz.

## Reportar un problema

Abre una incidencia con:

- GPU, driver, Windows y versión de GALIFORNIA.
- Los logs: `logs\lanzador-*.log` y `logs\galifornia-*.log` del mismo run.
- Si es visual: captura y en qué BAT ocurrió.
- Si es de rendimiento: escena, duración y BAT.

No adjuntes el juego ni capturas con datos personales.
