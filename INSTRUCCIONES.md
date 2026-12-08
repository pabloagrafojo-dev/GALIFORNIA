# Instrucciones de instalación

## Requisitos

- **Windows 10 22H2 o Windows 11**, 64 bits.
- GPU **NVIDIA RTX** con driver reciente. DLSS y Frame Generation 2X necesitan
  RTX 40 o posterior; en RTX 20/30 funciona el escalado DLSS y, si se elige,
  FSR 3 (las DLL de AMD no van en el repositorio: ver el README).
- **32 GB de RAM** recomendados; 24 GB de VRAM o más para 1440p.
- Una copia legal del juego de Xbox Series X, con todos sus datos.
- Espacio: el juego ocupa unos **208 GB**; la aplicación y sus dependencias,
  unos **330 MB**; la caché de shaders crece aparte.

## Mover el juego a `game\`

La aplicación busca el juego en `game\`, al lado de `GALIFORNIA.exe`:

```text
C:\Users\<usuario>\Desktop\GALIFORNIA\
  GALIFORNIA.exe
  game\
    game_scarlett_master.exe   <-- directamente aquí
    ...
```

Si el juego se queda en otra carpeta, no lo muevas: crea `galifornia-rutas.txt`
al lado de `GALIFORNIA.exe` con una línea:

```text
juego=D:\Juegos\GTA VI\game
```

### Opción A: mover la carpeta entera (recomendada, misma unidad)

Si el juego está en `C:\Ruta\donde\este\game` y el destino está en `C:`, el
movimiento es instantáneo:

1. Comprueba que `C:\Ruta\donde\este\game\game_scarlett_master.exe` existe.
2. **Quita la carpeta vacía** `Desktop\GALIFORNIA\game` (solo contiene
   instrucciones; puedes leerlas antes).
3. Mueve `C:\Ruta\donde\este\game` a `Desktop\GALIFORNIA\game`.

Resultado correcto:

```text
Desktop\GALIFORNIA\game\game_scarlett_master.exe
```

### Opción B: copiar el contenido

Si no quieres mover la carpeta original:

1. Abre `C:\Ruta\donde\este\game`.
2. Selecciona **todo** (`Ctrl+E`, `Ctrl+A`).
3. Cópialo dentro de `Desktop\GALIFORNIA\game`.
4. Comprueba que `game_scarlett_master.exe` está directamente dentro, no en
   `game\game_scarlett_master.exe`.

## Primera ejecución

1. Cierra otros lanzadores del juego.
2. Doble clic en `GALIFORNIA.exe`.
3. La primera vez se construye la caché de shaders: puede tardar varios
   minutos y el disco trabajará. No cierres a mitad. Si acabas de actualizar
   el driver de NVIDIA, la librería de pipelines anterior se rechaza
   (`0x887E0002`) y se recompilan más de 1.600 pipelines: la pantalla puede
   quedarse negra o marcar “no responde”. Espera, o usa **Ajustes →
   Actualizar caché de shaders** con el juego cerrado.
4. Cuando estés en la partida, el juego mostrará el estado de DLSS/FG en la
   parte superior durante los primeros segundos.

## Actualizar la caché de shaders

1. Cierra la partida.
2. Abre `GALIFORNIA.exe`.
3. **Ajustes → Actualizar caché de shaders**.
4. Espera a que diga “Caché de shaders al día” y arranca de nuevo.

El botón construye la caché con el mismo modo (`VACA_HW_RT`) que usará la
partida: sin RT en la versión normal, con RT solo si `trazado_rayos=1`. Así no
se generan dos cachés distintas para el mismo shader.

## Presets

En **Ajustes → Preset de rendimiento**:

| Preset | Cuándo usarlo |
|---|---|
| **Mejor** (default) | Quality, FG2 y envío separado, sin stand-in (28,9 FPS) |
| **Normal** | Igual que Mejor; se conserva el nombre |
| **Rendimiento** | Igual, con DLSS Balanced y sin FG; más FPS, menos definición |
| **Reflejos** | Añade el stand-in de reflejos (puede dejar sombras raras) |
| **Caché** | Caché de vistas (A/B) |
| **RT** | Solo diagnóstico; no estable |
| **Personal** | Ajustes individuales, como antes |

El antiguo **Texturas** se retiró: bajaba las tablas dinámicas a 262.144 y el
juego fallaba al cerrar la lista de comandos (`0x80070057`).

La selección se guarda en `galifornia-ajustes.txt`. No necesitas BATs para
jugar; el ejecutable es `GALIFORNIA.exe`.

## Problemas frecuentes

| Síntoma | Qué probar |
|---|---|
| “No encuentro el juego” | Que exista `game\game_scarlett_master.exe` o que `galifornia-rutas.txt` apunte a su carpeta |
| Tirones al principio | Dejar terminar la caché y reiniciar |
| Personaje blanco o material ausente | Volver a **Mejor** y reiniciar; si sigue, adjuntar el log |
| Primer vídeo negro | Poner **Pausar Frame Generation en los vídeos = No** (`fg_pausa_videos=0`), probar **Normal** o `GALIFORNIA.exe --fg0` |
| La primera partida se queda negra o “no responde” | Está compilando shaders y pipelines; esperar varios minutos sin cerrar |
| Colores/luces raras | Volver a **Mejor**; `GALIFORNIA.exe` limpia `VACA_RAYMISS_KEEP`, `VACA_HW_RT` y el filtro verde heredados |
| Device removed con RT | No usar RT hardware; volver a **Mejor** |
| Cierre con `0x80070057` | Es el fallo de tablas dinámicas corregido el 6-dic-2026: usa el `GALIFORNIA.exe` nuevo y el preset **Mejor** |
| El juego no arranca | Revisar `logs\lanzador-*.log` y `logs\galifornia-*.log` |
| Falta DLSS/FSR | Faltan las DLL de NVIDIA o AMD en `runtime\`: se descargan aparte (ver el README) |

## Desinstalar

Borra la carpeta `Desktop\GALIFORNIA`. No se instala nada en el registro ni en
`Archivos de programa`. Si quieres conservar partidas, guarda `data\` antes.

## Registro y soporte

- `logs\lanzador-*.log`: arranque del lanzador.
- `logs\galifornia-*.log`: motor y rendimiento.
- `logs\bench-galifornia-*.csv`: contadores por frame.
- `logs\preload-*.log`: construcción de la caché de shaders.

Adjunta esos archivos al abrir una incidencia.
