# Terceros, licencias y atribución

## Código de este proyecto

- **GALIFORNIA** (lanzador `exo/` y cambios propios): **GPL-3.0-or-later**.
- **Motor Vaca** (`engine/`): fork de
  [VIctory-NVIDIA / Vaca](https://github.com/trustno1-coder/VIctory-NVIDIA),
  **GPL-3.0-or-later**. El texto completo está en `LICENSE` y en
  `engine/LICENSE`.
- El código se distribuye **sin garantía**, como indica la GPL.

## Juego

**GTA VI** y todos sus datos son propiedad de sus titulares. Este proyecto no
incluye, enlaza ni distribuye el juego. El usuario debe tener una copia legal
y colocarla en `game\`. La carpeta está ignorada por Git.

## Componentes de ejecución (no se suben al repositorio)

La versión portátil puede incluir, en `runtime\`, componentes de terceros con
sus propias licencias. **No se redistribuyen en el repositorio fuente**; se
obtienen del Release o con los scripts de `engine\`.

| Componente | Ruta local | Origen / licencia |
|---|---|---|
| Microsoft D3D12 Core | `runtime\D3D12\` | Microsoft Direct3D 12; ver los archivos de licencia incluidos |
| NVIDIA Streamline / DLSS | `runtime\nvidia-sdk\` | NVIDIA; SDK de Streamline/DLSS, ver licencia del paquete |
| AMD FidelityFX | `runtime\fidelityfx\` | AMD FidelityFX SDK (MIT), ver `LICENSE` del paquete |
| Rust y crates | build | Ver `Cargo.lock` y las licencias de cada crate |

Enlaces de referencia:

- [Vaca / VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)
- [NVIDIA DLSS](https://github.com/NVIDIA/DLSS)
- [AMD FidelityFX SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK)
- [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) — mod de terceros,
  **no incluido**; no lo usa la versión normal.

## Marcas

NVIDIA, GeForce, DLSS, Reflex y Streamline son marcas de NVIDIA Corporation.
AMD, Radeon y FidelityFX son marcas de Advanced Micro Devices. Microsoft,
Windows y Direct3D son marcas de Microsoft. GTA y GTA VI son marcas de sus
titulares. Este proyecto no está afiliado a ninguno de ellos.

## Contribuciones

Al enviar una contribución aceptas que se distribuya bajo GPL-3.0-or-later y
que tienes derecho a aportarla. No subas archivos del juego, DLL de terceros,
cachés, partidas ni datos personales.
