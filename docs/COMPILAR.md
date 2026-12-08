# Compilar GALIFORNIA

## Requisitos de compilación

- Windows 10/11 x64.
- **Rust** con el toolchain del repo (`engine\rust-toolchain.toml`,
  `exo\Cargo.toml`).
- **Visual Studio Build Tools** con la carga “Desktop development with C++” y
  el Windows SDK (enlazador y bibliotecas de Windows).
- Conexión a Internet para las dependencias de Cargo la primera vez.

## Motor

```bat
cd engine
cargo build --release --locked -p vaca --features ab
copy /y target\release\vaca.exe ..\runtime\neon-engine.exe
```

`--features ab` permite los A/B en caliente. El `compilar.cmd` de
`herramientas\` hace exactamente esto y además compila el lanzador.

## Lanzador

```bat
cd exo
cargo build --release
copy /y target\release\GALIFORNIA.exe ..\GALIFORNIA.exe
```

## Todo de una vez

```bat
herramientas\compilar.cmd
type herramientas\compilar.done
```

`compilar.done` debe contener:

```text
0 0
```

El primer `0` es el motor; el segundo, el lanzador. Si falla la copia porque
el juego está abierto, ciérralo y repite.

## Dependencias de ejecución

La compilación **no** genera `runtime\D3D12`, `runtime\nvidia-sdk` ni
`runtime\fidelityfx`: son binarios de Microsoft/NVIDIA/AMD. En la carpeta
portátil vienen incluidos; para un repo limpio:

- D3D12: `engine\Get-D3D12.cmd` (o `vaca.exe get-d3d12`).
- NVIDIA DLSS/Streamline: `engine\Get-NVIDIA-DLSS.cmd`.
- AMD FidelityFX/FSR: `engine\Get-AMD-FSR.cmd`.

Coloca el resultado en `runtime\D3D12`, `runtime\nvidia-sdk` y
`runtime\fidelityfx`, respectivamente. No los subas a Git.

## Pruebas

```bat
cd engine
cargo test --locked

cd ..\exo
cargo test
```

El CI de `.github\workflows\windows.yml` compila ambos proyectos en
`windows-latest`. No ejecuta el juego (haría falta una copia legal y una GPU).
