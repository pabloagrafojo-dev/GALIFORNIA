# Coloca aquí el juego

Esta carpeta está **vacía a propósito**: el juego no se incluye en el
repositorio ni en el Release por derechos de autor.

## Estructura correcta

```text
GALIFORNIA\
  game\
    game_scarlett_master.exe
    ... (el resto de datos del juego)
```

El ejecutable debe estar **directamente** en `game\`, no en
`game\game\game_scarlett_master.exe`.

## Cómo moverlo

Si el juego está en otra carpeta (por ejemplo `C:\Ruta\donde\este\game`):

1. Cierra el juego y GALIFORNIA.
2. Mueve **el contenido** de esa carpeta dentro de esta `game\`, o mueve la
   carpeta entera sustituyendo esta.
3. Verifica que `game_scarlett_master.exe` está aquí.

Instrucciones detalladas: [../INSTRUCCIONES.md](../INSTRUCCIONES.md).

> Esta carpeta está ignorada por `.gitignore`; Git no subirá el juego.
