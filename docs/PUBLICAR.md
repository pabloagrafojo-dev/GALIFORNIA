# Publicar en GitHub

## Qué se sube

El repositorio contiene **código y documentación**:

- `engine/`, `exo/`, `herramientas/`, `docs/`, BATs de diagnóstico, configuración y textos.
- `LICENSE`, `README.md`, `.gitignore`, `.github/`.

No se sube:

- `game/` (juego propietario, ~208 GB);
- `cache/`, `data/`, `logs/`, `mediciones/`;
- `GALIFORNIA.exe`, `runtime/neon-engine.exe` ni DLL/EXE de
  Microsoft/NVIDIA/AMD;
- capturas o partidas personales.

El `.gitignore` ya los excluye. Comprueba antes de cada push:

```bat
git status
git ls-files | findstr /i "\.exe$ \.dll$"
```

No debe aparecer ningún `.exe` ni `.dll` versionado.

## Primer push

```bat
git remote add origin https://github.com/<usuario>/GALIFORNIA.git
git branch -M main
git push -u origin main
```

El commit inicial ya está hecho. Si quieres
otra rama, cámbiala antes del push.

## Release portátil

La carpeta local `Desktop\GALIFORNIA` es la **versión portátil**: incluye
`GALIFORNIA.exe`, `runtime\` con las dependencias de ejecución y las BATs. Para
publicarla como ZIP:

1. Copia la carpeta a un ZIP, excluyendo `game/`, `cache/`, `data/`, `logs/`
   y `engine/target`, `exo/target`.
2. Verifica que dentro va `game\COLOCA-AQUI-EL-JUEGO.md` (no el juego).
3. Súbela como **Release asset** (`GALIFORNIA-portable-2026-12-05.zip`).

> **Antes de redistribuir `runtime\D3D12`, `runtime\nvidia-sdk` y
> `runtime\fidelityfx`**, revisa las licencias de Microsoft, NVIDIA y AMD.
> Si no tienes permiso de redistribución, publica solo el código y deja que
> cada usuario ejecute `engine\Get-D3D12.cmd`,
> `engine\Get-NVIDIA-DLSS.cmd` y `engine\Get-AMD-FSR.cmd`. No subas el juego
> bajo ningún concepto.

## Etiqueta

```bat
git tag -a v2026.12.05 -m "GALIFORNIA 2026-12-05"
git push origin v2026.12.05
```

En GitHub: **Releases → Draft a new release**, elige la etiqueta, adjunta el
ZIP portátil si procede y publica las notas de `CHANGELOG.md`.

## CI

`.github/workflows/windows.yml` compila motor y lanzador en `windows-latest`
y ejecuta los tests del lanzador. No ejecuta el juego: haría falta una copia
legal y una GPU.
