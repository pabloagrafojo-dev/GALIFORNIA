# herramientas

Scripts de compilación, medición y pruebas. No son necesarios para jugar; sí
para desarrollar.

## Compilar

```bat
compilar.cmd
```

Compila motor y lanzador, y copia los binarios a `GALIFORNIA.exe` y
`runtime\neon-engine.exe`. El resultado se lee en `compilar.done` (`0 0` =
bien). Cierra el juego antes.

## Medir

```bat
medir.cmd
```

Necesita **NVIDIA Nsight Systems** instalado y la partida abierta. Mide 120 s
sin inyectar nada en el motor. Deja el resultado en `mediciones\`.

`medir-libro.cmd`, `medir-prueba.cmd` y los `analizar_*.py` son analizadores
auxiliares.

## Capturar un fogonazo

```bat
CAPTURAR-FOGONAZOS.cmd 120
```

Lee la pantalla y guarda `brillo.csv` y PNG solo cuando detecta un salto de
brillo. Debe lanzarse **con el juego delante**, no desde el escritorio.

## Pruebas A/B

Los `prueba-*.cmd` activan variantes experimentales con variables de entorno.
Están pensados para comparar en la misma escena. No todos son recomendables:
consulta el encabezado de cada BAT y [../RENDIMIENTO.md](../RENDIMIENTO.md).

## Seguridad

- No subas `_claude/`, `__pycache__/`, logs ni `compilar.done`.
- No subas capturas con datos personales.
