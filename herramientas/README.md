# herramientas

Helper scripts. You don't need them to play.

| Script | What it does |
|---|---|
| `compilar.cmd` | Builds the engine and the launcher and puts `GALIFORNIA.exe` and `runtime\neon-engine.exe` in place. `compilar.done` reads `0 0` when everything went well. Close the game first. |
| `verificar.cmd` | Runs the launcher's tests (and the engine's with `--engine`). Results in `verificar.log`. |
| `diagnostico-cuelgue.cmd` | After a system crash, collects what Windows recorded about it into `logs\diag-cuelgue-*.txt`. Read-only. |
