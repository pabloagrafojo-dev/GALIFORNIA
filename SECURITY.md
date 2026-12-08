# Seguridad y privacidad

## Qué hace la aplicación

- No incluye telemetría ni envía datos a ningún servidor.
- Todo el estado (ajustes, cachés, partidas y logs) se queda en esta carpeta.
- No escribe en el registro ni instala servicios.
- Solo accede al juego que el usuario pone en `game\`.

## Reportar una vulnerabilidad

Abre una incidencia **privada** en el repositorio (Security → Report a
vulnerability) o contacta con el mantenedor. No publiques datos personales,
rutas de usuario ni archivos del juego en una incidencia pública.

Incluye:

- versión de GALIFORNIA y del motor;
- versión de Windows y driver;
- pasos para reproducir;
- impacto esperado.

## Buenas prácticas

- Descarga el Release de la fuente oficial del repositorio.
- No ejecutes BAT de prueba sin leer su aviso; las de ciudad se retiraron.
- No compartas `logs/` sin revisar antes rutas y nombres de usuario.
- No subas `game/`, `cache/` ni DLL de terceros al repositorio.
