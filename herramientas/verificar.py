#!/usr/bin/env python3
r"""LA FABRICA DE VERIFICACION DE GALIFORNIA: el bucle automatizado.

Uso:  python herramientas\verificar.py [--engine]

Comprueba, en orden, con codigo de salida 0/1:
  1. Lint de codificacion: ningun texto versionable del repo (fuera de
     game/, target/, runtime/, logs/, data/, cache/) puede contener
     mojibake: UTF-8 doblemente codificado ("est\u00c3\u00a1" en vez de
     "esta"). Firmas buscadas: los prefijos tipicos  Ã‚  Ã‚â‚¬.
  2. Tests del lanzador: cargo test en exo\ (contratos de ajustes,
     presets, limpieza de variables heredadas, carga de ficheros viejos).
  3. Con --engine, ademas: cargo test --lib de vaca-hle y vaca-gpu
     (lento: la primera vez compila todo el workspace).

Escribe herramientas\verificar.log y deja herramientas\verificar.done con
"<checks ok> <checks fallidos>" (0 fallos = bien), como compilar.cmd.
Cada check demuestra su propia evidencia; si algo falla, la salida
completa queda en herramientas\verificar-fallo.log.
"""
import os
import re
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SKIP_DIRS = {".git", "target", "game", "cache", "logs", "data", "runtime", "node_modules"}
EXTS = (".rs", ".txt", ".md", ".html", ".toml", ".cmd", ".ps1", ".py", ".ini", ".yml", ".yaml")
# Firmas de mojibake (UTF-8 leido como cp1252/latin-1 y re-codificado):
# los prefijos que deja ese salto en una tilde o un signo: C3 suivi de
# un byte de continuation, E2 82 ac (euro), C2 suivi de grado/signo.
MOJIBAKE = re.compile("\u00c3[\u0080-\u00bf\u00c2\u00c6\u00e2]|\u00e2\u0082\u00ac|\u00c2[\u00b0\u00a1\u00a8]|\u00e2\u0080")


def lint_codificacion():
    """Check 1: sin mojibake en ningun texto versionable."""
    malos = []
    leidos = 0
    for dirpath, dirnames, filenames in os.walk(ROOT):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in filenames:
            if not fn.endswith(EXTS):
                continue
            p = os.path.join(dirpath, fn)
            leidos += 1
            rel = os.path.relpath(p, ROOT)
            try:
                texto = open(p, "rb").read().decode("utf-8")
            except UnicodeDecodeError:
                malos.append((rel, "no es UTF-8 valido"))
                continue
            except OSError as e:
                malos.append((rel, f"no se pudo leer: {e}"))
                continue
            n = len(MOJIBAKE.findall(texto))
            if n:
                malos.append((rel, f"{n} firmas de mojibake"))
    print(f"[1] lint codificacion: {leidos} archivos leidos, {len(malos)} con problemas")
    for rel, por_que in malos:
        print(f"      FAIL {rel}: {por_que}")
    return len(malos) == 0


def cargo_test(carpeta, args, num):
    """Check 2/3: cargo test; muestra resumen y guarda evidencia si falla."""
    t0 = time.time()
    proc = subprocess.run(
        ["cargo", "test", *args],
        cwd=os.path.join(ROOT, carpeta),
        capture_output=True, text=True, errors="replace",
    )
    dt = time.time() - t0
    salida = (proc.stdout or "") + (proc.stderr or "")
    ok = proc.returncode == 0
    resumen = [l.strip() for l in salida.splitlines()
               if re.search(r"test result:|^error|FAILED|panicked", l)]
    print(f"[{num}] cargo test {carpeta} {' '.join(args)}: {'OK' if ok else 'FALLO'} en {dt:.0f}s")
    for l in resumen[-12:]:
        print("      " + l)
    if not ok:
        with open(os.path.join(ROOT, "herramientas", "verificar-fallo.log"), "w",
                  encoding="utf-8", errors="replace") as f:
            f.write(salida)
        print("      evidencia completa: herramientas\verificar-fallo.log")
    return ok


def main():
    con_engine = "--engine" in sys.argv
    resultados = [("lint codificacion", lint_codificacion())]
    resultados.append(("cargo test exo", cargo_test("exo", [], "2")))
    if con_engine:
        resultados.append(("cargo test engine",
                           cargo_test("engine", ["-p", "vaca-hle", "-p", "vaca-gpu", "--lib"], "3")))
    fallos = sum(1 for _, ok in resultados if not ok)
    print()
    for nombre, ok in resultados:
        print(f"  {'OK  ' if ok else 'FAIL'} {nombre}")
    print(f"\nVERIFICACION: {'TODO VERDE' if fallos == 0 else str(fallos) + ' FALLOS'}")
    with open(os.path.join(ROOT, "herramientas", "verificar.done"), "w") as f:
        f.write(f"{len(resultados) - fallos} {fallos}\n")
    return 1 if fallos else 0


if __name__ == "__main__":
    log_path = os.path.join(ROOT, "herramientas", "verificar.log")
    log = open(log_path, "w", encoding="utf-8")

    class Tee:
        def write(self, s):
            log.write(s)
            sys.__stdout__.write(s)

        def flush(self):
            log.flush()

    sys.stdout = Tee()
    code = main()
    sys.stdout = sys.__stdout__
    log.close()
    sys.exit(code)
