# Versión portátil

Esta carpeta está pensada para funcionar **sin instalador** y sin escribir en
el registro. Puedes moverla o copiarla a otro equipo Windows siempre que
lleves también `game\` y las dependencias de `runtime\`.

## Estructura

```text
GALIFORNIA\
  GALIFORNIA.exe                 lanzador
  GALIFORNIA.exe                 lanzador único (presets en Ajustes)
  galifornia-ajustes.txt         ajustes de imagen
  runtime\
    neon-engine.exe              motor Vaca
    D3D12\                       D3D12Core de Microsoft
    nvidia-sdk\                  Streamline/DLSS de NVIDIA
    fidelityfx\                  FidelityFX de AMD
    bindings.ini
  game\                          juego (lo pone el usuario)
  engine\                        fuente del motor
  exo\                           fuente del lanzador
  herramientas\                  compilar, medir, pruebas
  docs\                          documentación
  cache\                         se crea al arrancar
  data\                          se crea al arrancar
  logs\                          se crea al arrancar
```

## Qué se puede copiar

- **Sí**: todo, incluida `game\` si el juego ya está colocado.
- **No hace falta** copiar `cache\`, `data\` ni `logs\` para que funcione;
  se recrean. Si quieres conservar partidas, copia `data\`.
- La caché de shaders es específica del adaptador y del driver. Si cambias de
  GPU, bórrala o deja que se reconstruya; no la copies esperando que sirva.

## Qué no se sube al repositorio

GitHub **no** debe recibir:

- `game\`: juego propietario, ~208 GB.
- `cache\`, `data\`, `logs\`, `mediciones\`: estado y datos personales.
- `runtime\D3D12\`, `runtime\nvidia-sdk\`, `runtime\fidelityfx\`: binarios de
  terceros (Microsoft/NVIDIA/AMD), con sus propias licencias.
- `GALIFORNIA.exe`, `runtime\neon-engine.exe` y `*.exe`/`*.dll`: se publican
  como **Release** o se compilan desde fuente.

El `.gitignore` de la raíz ya lo excluye. Para GitHub, sube el código y la
documentación; adjunta el ZIP portátil en **Releases** si quieres distribución
binaria.

## Otro equipo Windows

1. Copia la carpeta completa (o descarga el Release y añade `game\`).
2. Instala el driver NVIDIA actualizado.
3. Comprueba que `game\game_scarlett_master.exe` está directamente dentro.
4. Ejecuta `GALIFORNIA.exe` y elige el preset en Ajustes.

No requiere .NET, Python ni Visual C++ aparte para ejecutar la versión
compilada. Para **compilar** sí hacen falta Rust y Visual Studio Build Tools.

## Rutas

Todas las rutas del lanzador son relativas a `GALIFORNIA.exe`. Por eso puede
estar en `Desktop`, en `D:\Juegos\GALIFORNIA` o en un disco externo. No
renombres `runtime\neon-engine.exe` ni muevas `GALIFORNIA.exe` fuera de la
carpeta si quieres conservar la estructura.
