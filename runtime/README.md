# runtime — dependencias de ejecución

Esta carpeta contiene lo que el motor necesita para arrancar. En el
repositorio de GitHub **no se sube**: son binarios de terceros y el
`.gitignore` los excluye. En la carpeta portátil sí están para que funcione
sin descargas.

```text
runtime\
  neon-engine.exe     motor Vaca compilado (se genera con compilar.cmd)
  bindings.ini        nombres de módulos
  D3D12\              D3D12Core de Microsoft (Agility SDK)
  nvidia-sdk\         Streamline/DLSS de NVIDIA
  fidelityfx\         FidelityFX de AMD (FSR 3 opcional)
```

## Origen de cada cosa

- **neon-engine.exe**: compilado desde `engine\` (GPL). Ver
  [../README.md](../README.md#building-from-source).
- **D3D12**: Microsoft. Para Windows 10 hace falta el runtime Agility SDK
  6.6+. El motor incluye un descargador (`vaca get-d3d12`) y los scripts
  `engine\Get-D3D12.cmd` / `engine\scripts\get-d3d12.ps1`. En Windows 11
  puede que ya esté el runtime del sistema.
- **nvidia-sdk**: NVIDIA Streamline/DLSS. Se puede obtener con
  `engine\Get-NVIDIA-DLSS.cmd` o del Release de NVIDIA.
- **fidelityfx**: AMD FidelityFX SDK, para FSR 3. Se puede obtener con
  `engine\Get-AMD-FSR.cmd`. Es opcional si usas DLSS.

No copies estas DLL a otro sitio: el motor las busca por ruta relativa a
`runtime\`. No las subas a Git: no son tuyas y el repositorio no las
redistribuye.
