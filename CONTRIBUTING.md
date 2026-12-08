# Contributing

Thanks for wanting to improve GALIFORNIA.

## Before you open a pull request

1. Read [TERCEROS.md](TERCEROS.md) (licenses and credits).
2. Make sure you are not adding:
   - anything from the game: files, assets, executable bytes, shader dumps or
     screenshots;
   - `cache/`, `data/`, `logs/` or your personal `galifornia-*.txt` files;
   - DLLs or executables from Microsoft, NVIDIA or AMD.
3. Run the tests:

```bat
cd engine
cargo test --locked

cd ..\exo
cargo test
```

4. If your change is about performance, include a before/after measurement of
   the same scene and duration.

## Code style

- Keep changes small, each with a clear, measurable reason.
- Don't reformat files you didn't change (don't run `cargo fmt` on the engine).
- No new warnings.

## Reporting a problem

Open an issue with your GPU, driver, Windows version and the logs of the same
session (`logs\lanzador-*.log` and `logs\galifornia-*.log`). For visual
problems, a screenshot helps (F12 in game saves one to `capturas\`).

Never attach game files, and check logs for personal paths before sharing them.
