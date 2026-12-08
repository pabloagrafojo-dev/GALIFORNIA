# Diagnóstico del cuelgue del 6-dic-2026 (09:30)

## Actualización 09:54 — driver 621.40

Se ha instalado **621.40** (`oem6.inf`, `32.0.16.2140`, 21/11/2026) a las
**09:46:13**. No es la rama 617.42: sigue siendo 621, la misma rama que los
reportes de pantallas negras. No hay TDR nuevo desde la instalación, pero
tampoco se ha jugado una partida completa.

La instalación invalida otra vez la librería de pipelines D3D12
(`0x887E0002`): antes de jugar hay que reconstruirla con **Ajustes →
Actualizar caché de shaders** o dejar que la primera partida compile los
1.600+ pipelines. Si se va a bajar a 617.42, hacerlo **antes** de recompilar.

## Síntoma

No es el `0x80070057` del motor. Esta vez el sistema se colgó:

- `logs\galifornia-20261206-093027.log`: **0 bytes**.
- `logs\lanzador-20261206-092959.log`: **0 bytes**.
- El equipo dejó de responder y se reinició a las **09:34:42**.
- `Kernel-Power` **41**: cierre inesperado, `BugcheckCode=0`, sin minidump nuevo.
- `LiveKernelEvent` **117** a las 09:33, con `WATCHDOG-20261206-0933.dmp`.
- `nvlddmkm` **153** el 5-dic: `Error occurred`, `Resetting TDR`, `Reset TDR`,
  `Restarting TDR`, todo en `\Device\Video3`, `GPUID:100`.

## Cronología del 6-dic

| Hora | Hecho |
|---|---|
| 08:36:51 | Se crea en Descargas `621.47-desktop-win10-win11-64bit-international-dch-whql.exe` (987,6 MB). |
| 08:40:54 | `setupapi` intenta desinstalar `oem6.inf`; falla con `0xE000023D` porque el INF sigue en uso. |
| 08:41:02 | Se importan `nvmdi.inf` y `nvppc.inf`. |
| 08:41:12 | `UserPnp` añade el servicio `nvlddmkm` para la RTX 4090. |
| 09:29:59 / 09:30:27 | El lanzador y el motor crean sus logs; ambos quedan en 0 bytes. |
| 09:33 | Windows escribe el volcado de vigilancia `WATCHDOG-20261206-0933.dmp`. |
| 09:34:04 | Último apagado registrado: inesperado. |
| 09:34:42 | Arranque. |
| 09:35:16 | WER registra `LiveKernelEvent 117`. |

El driver instalado es **621.47** (`oem6.inf`, `32.0.16.2147`, fecha 28/11/2026),
el mismo que se descargó y se reinstaló esa mañana. La reinstalación **no fue
limpia**: el desinstalador de `oem6.inf` falló antes de importar el paquete.

## Qué dicen los contadores

- `nvidia-smi`: RTX 4090, driver **621.47**, 44 °C en reposo, 52 W, P0.
- ECC y páginas retiradas: **N/A** en una 4090 de consumo; no sirven para
  descartar VRAM.
- WHEA: solo eventos informativos antiguos (IDs 3), ningún error sin corregir
  de la GPU.
- PCIe: enlace actual **x8**, máximo **x16**. Si la tarjeta está en el slot
  x16, conviene revisar el riser/contacto; un x8 no debería provocar TDR, pero
  es un dato de hardware a comprobar.
- No hay minidump nuevo ni bugcheck: fue un cuelgue duro, no un BSOD.

## Veredicto

**La hipótesis principal es el driver 621.47, no la tarjeta.**

- El patrón `LiveKernelEvent 117` + `nvlddmkm 153` es un **TDR**: el driver no
  responde y Windows intenta recuperar la GPU.
- El cuelgue ocurrió **49 minutos después** de reinstalar 621.47, y esa
  instalación no fue limpia.
- 621.47 tiene reportes públicos de pantallas negras y reinicios duros en
  RTX 4090, sin volcado y con audio vivo; encaja con lo ocurrido.
- No hay señal de fallo de VRAM/térmico en los contadores, aunque en una 4090
  de consumo no hay ECC útil.

**No se puede descartar la tarjeta al 100%** con estos datos. Un problema de
alimentación, VRM, PCIe o VRAM también puede colgar sin bugcheck. La prueba
que separa una cosa de la otra es un driver limpio anterior.

## Prueba para separar driver y tarjeta

1. **DDU en modo seguro** (o el instalador de NVIDIA con opción de instalación
   limpia) y quitar 621.47.
2. Instalar un driver anterior estable, p. ej. **617.42** (el que los reportes
   de 621.47 señalan como bueno) o el último que funcionara en este equipo.
3. No instalar GeForce Experience ni superponer 621.47 encima.
4. Repetir la misma partida 20–30 minutos, con `Mejor` y sin RT.
5. Si no vuelve a colgarse: era el driver 621.47.
6. Si vuelve a colgarse: probar `GALIFORNIA.exe --fg0`, DLSS off y límite de
   potencia al 80 %. Si sigue, revisar riser/PCIe, cable 12VHPWR y fuente; si
   persiste, probar la tarjeta en otro equipo o RMA.

## Relación con la app

El fallo de las tablas dinámicas (`0x80070057`) está corregido y **no aparece**
en este cuelgue. Aquí el motor no llegó a escribir una línea porque el sistema
se congeló antes. No es el mismo fallo y no invalida la corrección anterior.

## Referencias

- Microsoft Q&A: `LiveKernelEvent 117` es un TDR del watchdog de gráficos.
- Reportes de 621.47 con pantallas negras/reinicios duros en RTX 4090:
  - <https://shiftdelete.net/en/nvidia-geforce-621-47-black-screens-ue5-crashes>
  - <https://www.techpowerup.com/355522/geforce-621-47-users-report-black-screens-and-unreal-engine-5-crashes>
  - <https://wccftech.com/nvidia-geforce-driver-621-47-bugs-ssd-writes-crashes-screen-flicker/>
