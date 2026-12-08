#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Detecta fogonazos/deslumbramientos mientras juegas y guarda las capturas.

Uso:  python capturar-fogonazos.py <segundos> [fps] [carpeta]
Por defecto: 120 s, 8 fps, C:\GTA6\GALIFORNIA\mediciones\fogonazos-<fecha>

No toca el juego: solo lee la pantalla. Deja un CSV con brillo/percentil y
guarda PNG solo en los fotogramas que dan un salto de brillo.
"""
import csv
import statistics as st
import sys
import time
from datetime import datetime
from pathlib import Path

try:
    from PIL import ImageGrab
except Exception as exc:
    print("Falta Pillow/ImageGrab:", exc)
    sys.exit(2)

args = sys.argv[1:]
duration = float(args[0]) if args and args[0].replace(".", "", 1).isdigit() else 120.0
fps = float(args[1]) if len(args) > 1 and args[1].replace(".", "", 1).isdigit() else 8.0
folder = Path(args[2]) if len(args) > 2 else Path(r"C:\GTA6\GALIFORNIA\mediciones") / f"fogonazos-{datetime.now():%Y%m%d-%H%M%S}"
folder.mkdir(parents=True, exist_ok=True)
csv_path = folder / "brillo.csv"
readme = folder / "LEEME.txt"
readme.write_text(
    "Captura de pantalla para localizar fogonazos.\n"
    "brillo.csv: hora, brillo medio, p99, fraccion de pixeles blancos, fogonazo.\n"
    "fogonazo-*.png: fotograma del pico, guardado solo cuando salta el umbral.\n"
    "No modifica el juego ni escribe en su carpeta.\n",
    encoding="utf-8",
)

W, H = 320, 180
window = []
last = 0.0
period = 1.0 / max(fps, 2.0)
frames = 0
spikes = 0
print(f"Capturando {duration:.0f}s a {fps:.0f} fps en {folder}")
print("Reproduce el fogonazo cuando quieras. Ctrl+C para terminar antes.")

with open(csv_path, "w", newline="", encoding="utf-8") as fh:
    writer = csv.writer(fh)
    writer.writerow(["hora", "brillo", "p99", "blancos", "fogonazo"])
    started = time.monotonic()
    try:
        while time.monotonic() - started < duration:
            now = time.monotonic()
            if now - last >= period:
                last = now
                img = ImageGrab.grab()
                small = img.resize((W, H)).convert("L")
                px = list(small.getdata())
                mean = sum(px) / len(px)
                p99 = sorted(px)[max(0, int(len(px) * 0.99) - 1)]
                white = sum(1 for p in px if p >= 235) / len(px)
                window.append((mean, p99, white))
                if len(window) > 24:
                    window.pop(0)
                base_mean = st.median(x[0] for x in window[:-1]) if len(window) > 4 else mean
                base_white = st.median(x[2] for x in window[:-1]) if len(window) > 4 else white
                spike = len(window) > 8 and (mean > base_mean + 8.0 or white > base_white + 0.012)
                if spike:
                    spikes += 1
                    name = folder / f"fogonazo-{datetime.now():%H%M%S}-{spikes:03d}.png"
                    img.save(name)
                    print(f"  fogonazo {spikes}: brillo {mean:.1f} (base {base_mean:.1f}) blancos {white*100:.1f}% -> {name.name}")
                writer.writerow([datetime.now().strftime("%H:%M:%S.%f")[:-3],
                                 f"{mean:.2f}", f"{p99}", f"{white:.5f}", int(spike)])
                fh.flush()
                frames += 1
            time.sleep(0.005)
    except KeyboardInterrupt:
        pass

print(f"Fin: {frames} muestras, {spikes} fogonazos. Carpeta: {folder}")
