# GALIFORNIA

Play the Xbox Series X version of GTA VI on a Windows PC, with DLSS, Frame
Generation and a real first-person camera.

GALIFORNIA is a launcher built on top of **Vaca**, an open-source engine that
runs the console game as it is: no patched game files, no repacks. You bring
your own copy of the game; we handle the rest.

> **This repository does not contain the game** or any of its files. You need
> your own legal copy, placed in the `game\` folder. See the
> [legal notice](#legal-notice) below.

---

## How it works

The console game runs unmodified. Vaca loads it, answers the calls it makes
to the Xbox system, and translates its graphics and its AMD GPU shaders into
something an NVIDIA card on Windows understands, frame by frame. GALIFORNIA
sets everything up, starts the engine and adds its own menus on top.

```mermaid
flowchart LR
    G["Your copy of the game<br/>(Xbox Series X)"] --> H["Vaca<br/>console system calls"]
    H --> T["Vaca<br/>Xbox graphics → PC D3D12"]
    T --> D["DLSS + Frame Generation"]
    D --> P["Your screen"]
    L["GALIFORNIA<br/>menus and settings"] -.-> H
```

## Performance

Measured on our test machine (RTX 4090, i9-13900K, 64 GB of RAM, 1440p),
in real play sessions, not benchmarks.

The game currently runs at **about 31 FPS on average**, which Frame
Generation turns into roughly 60 on screen. How much the PC has to work
depends mostly on how busy the scene is: a quiet street is easy, downtown at
rush hour is not.

```mermaid
xychart-beta
    title "Native FPS by scene"
    x-axis ["Quiet street", "Average scene", "Busy downtown"]
    y-axis "FPS" 0 --> 80
    bar [36, 30, 24]
    line [71, 60, 48]
```

<sub>Bars: frames the game actually renders. Line: what reaches the screen
with Frame Generation 2× (approximate).</sub>

A few things we learned along the way:

- **DLSS Quality is the sweet spot.** Rendering at native 1440p (DLAA) costs
  the GPU about 10 ms more per frame. DLSS Quality looks very close and leaves
  room to breathe.
- **The GPU isn't the bottleneck.** The 4090 sits at around 40% of its power
  budget. What limits us is how fast the PC can prepare and send the game's
  work every frame, because a console shares its memory between CPU and GPU
  and a PC doesn't.
- **We skip what nobody sees.** With ray tracing off, the engine no longer
  runs the passes that only feed it.

## First-person camera

The game ships with three on-foot cameras. GALIFORNIA turns one of them
(the third, by default) into a true first-person view. You switch to it the
same way you always do in the game.

Every frame, the engine asks the game where the character's head is and
places the camera there, just above and in front of the eyes. So the view
moves with the body: it bobs a little when you walk, leans forward when you
run, and stays level with the horizon. Switch to another camera and the
game's own one comes back untouched. It costs no measurable performance.

You can fine-tune it while playing by editing `galifornia-ojos.txt`, next to
`GALIFORNIA.exe`. Changes apply within a second.

| Setting | Default | What it does |
|---|---:|---|
| `altura` | 0.09 m | Eye height above the head |
| `adelante` | 0.14 m | How far in front of the face |
| `movimiento` | 1.00 | How closely it follows the head (0 = the game's smoothed point) |
| `nivelar` | 1 | Keep the horizon level |

## Shader translation

Console shaders are written for AMD GPUs, which run threads in groups of 64.
NVIDIA cards use groups of 32. Vaca rewrites each shader so it gives the same
result on your card. Out of the 823 compute programs the game uses while
playing, all but 4 are translated exactly.

The translated shaders are cached on disk, so the first session takes a while
to warm up and the following ones don't. You can also fill the cache ahead of
time from the launcher's settings (**Actualizar caché de shaders**).

## The launcher

- Its own menus, usable with an Xbox, PlayStation or generic Bluetooth
  controller, or with keyboard and mouse, including from the pause screen.
- Tested presets, plus an automatic mode that picks settings for your GPU.
- **F12** saves a screenshot to `capturas\`.
- A log for every session, and a one-click tool
  (`herramientas\diagnostico-cuelgue.cmd`) that collects what Windows
  recorded after a crash.

## Getting started

1. Copy your game into `game\` (it should contain
   `game_scarlett_master.exe`).
2. You need Windows 10 or 11 (64-bit) and an NVIDIA RTX card with an
   up-to-date driver.
3. Run **`GALIFORNIA.exe`**.

The menus and most of the documentation are in Spanish for now.

### Building from source

You'll need Rust and the Visual Studio Build Tools with the Windows SDK.

```bat
cd engine
cargo build --release --locked -p vaca --features ab
copy /y target\release\vaca.exe ..\runtime\neon-engine.exe

cd ..\exo
cargo build --release
copy /y target\release\GALIFORNIA.exe ..\GALIFORNIA.exe
```

Or just run `herramientas\compilar.cmd`, which does both. The runtime
libraries from Microsoft, NVIDIA and AMD aren't included in the repository;
`engine\Get-D3D12.cmd`, `engine\Get-NVIDIA-DLSS.cmd` and
`engine\Get-AMD-FSR.cmd` download them.

## Known issues

- **Hardware ray tracing** is experimental: around 10–12 FPS and it hangs
  after a minute or so. It's there for testing only.
- **Very busy areas** drop to around 21–24 native FPS.
- **Asphalt under direct light** can show pixelated bump details and car
  shadows. We're testing three possible causes.
- **Driver crashes:** we've seen the NVIDIA 621 driver branch stop
  responding during long sessions. Still under investigation.

---

## Acknowledgments

GALIFORNIA wouldn't exist without the people who opened the way. Thank you to
the authors and contributors of these projects, whose public code and notes
we read and learned from:

- [VIctory](https://github.com/Marvisak/VIctory) and
  [VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA), where
  the Vaca engine we build on comes from.
- [ReVIctory](https://github.com/ReTerryDavis/ReVIctory) and
  [ReVictory-RDNA3](https://github.com/VGLALALA/ReVictory-RDNA3).
- [CNF / larp](https://github.com/gamingwithhomie/larp) and
  [larp-amd](https://github.com/iceboerg00/larp-amd).
- [PortWatch VI](https://portwatch-vi.xyz/), for keeping track of everyone's
  progress.

## Legal notice

**Compliance statement — GALIFORNIA**
Developer: the GALIFORNIA contributors · Date: December 2026 · Scope: Spain and
the European Union

**1. Commitment to the law.** The developers of GALIFORNIA are committed to
complying with current legislation on intellectual property, copyright, the
protection of computer programs and any other applicable law in Spain and the
European Union. GALIFORNIA is independent software designed to provide
compatibility features for running video games on personal computers.

**2. Files and content.** The application only processes files that users
provide voluntarily from their own devices. It does not provide, host, sell or
distribute third-party video games, and it is not a service for downloading or
sharing protected content. Each user is responsible for where their files come
from, and must hold the rights and permissions needed to use them.

**3. Third-party rights.** The developers acknowledge and respect the
intellectual and industrial property rights of their respective owners.
GALIFORNIA is an independent project. It is not affiliated with, associated
with, sponsored by or endorsed by any console maker, game developer or other
rights holder. Trademarks and trade names are mentioned only to identify and
describe.

**4. Ongoing compliance.** The developers will keep the operation and
distribution of the application in line with applicable law, respecting
third-party rights and reviewing its features whenever necessary. They will
respond to well-founded notices of possible rights infringements and take the
measures the law requires.

**5. Final statement.** GALIFORNIA is developed and distributed as independent
software, under the principles of legality, respect for intellectual property
and responsible handling of the content its users provide.

## License

GALIFORNIA's own code is released under **GPL-3.0-or-later** (see `LICENSE`).
The Vaca engine is a GPL-3.0-or-later fork; credits and links to the original
project are in [TERCEROS.md](TERCEROS.md). The software comes with no warranty,
as the GPL states.
