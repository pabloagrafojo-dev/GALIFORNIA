//! The PC as GALIFORNIA sees it, for the automatic mode: the graphics card (its
//! name, its own memory, and whether it is an RTX of the 40 series or later,
//! which DLSS Frame Generation needs) and the processor (its name and
//! threads). Looked at once.

use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Equipo {
    pub gpu: String,
    /// The card's own memory, in GB.
    pub vram_gb: u32,
    pub nvidia: bool,
    /// The RTX generation: 20, 30, 40, 50; 0 not an RTX.
    pub rtx: u32,
    pub cpu: String,
    pub hilos: u32,
}

/// The three modes, and the one the automatic mode picks for a PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Modo {
    Fps,
    Equilibrado,
    Calidad,
}

impl Modo {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Modo::Fps => "Máximo de FPS",
            Modo::Equilibrado => "Equilibrado",
            Modo::Calidad => "Calidad",
        }
    }
}

impl Equipo {
    /// What the automatic mode chooses. This engine is held back by the
    /// processor (the thread that sends the frame's work), not the card: a
    /// strong processor with an RTX 40 or later goes balanced, a weaker one
    /// or an older card the fastest.
    pub(crate) fn modo(&self) -> Modo {
        if self.rtx >= 40 && self.vram_gb >= 12 && self.hilos >= 16 {
            Modo::Equilibrado
        } else {
            Modo::Fps
        }
    }

    /// Whether DLSS can run (an RTX card).
    pub(crate) fn dlss(&self) -> bool {
        self.rtx >= 20
    }

    /// Whether DLSS Frame Generation can run (RTX 40 and later).
    pub(crate) fn framegen(&self) -> bool {
        self.rtx >= 40
    }

    /// Whether NVIDIA's own driver answers for more than 2x (RTX 50 and
    /// later). An RTX 40 can only use 3x with the MFG Unlocker mod; the menu
    /// does not ask for it on its own.
    pub(crate) fn framegen_multi(&self) -> bool {
        self.rtx >= 50
    }

    /// One line for the settings screen.
    pub(crate) fn line(&self) -> String {
        format!("{} ({} GB) · {} ({} hilos)", self.gpu, self.vram_gb, self.cpu, self.hilos)
    }
}

/// The RTX generation in a card's name ("NVIDIA GeForce RTX 4090": 40).
pub(crate) fn rtx_generation(name: &str) -> u32 {
    let upper = name.to_ascii_uppercase();
    let Some(at) = upper.find("RTX") else { return 0 };
    let digits: String = upper[at + 3..].trim_start().chars().take_while(char::is_ascii_digit).collect();
    match digits.len() {
        4 => digits[..2].parse().unwrap_or(0),
        _ => 0,
    }
}

pub(crate) fn detectado() -> &'static Equipo {
    static ONCE: OnceLock<Equipo> = OnceLock::new();
    ONCE.get_or_init(|| {
        let (gpu, vram_gb) = card();
        let hilos = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
        Equipo { nvidia: gpu.to_ascii_uppercase().contains("NVIDIA"), rtx: rtx_generation(&gpu), gpu, vram_gb, cpu: processor(), hilos }
    })
}

/// The card with the most memory of its own (no software adapters).
#[cfg(windows)]
fn card() -> (String, u32) {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
    let mut best = (String::from("tarjeta desconocida"), 0u64);
    // SAFETY: a factory of our own; adapters only described.
    unsafe {
        if let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() {
            for i in 0..16 {
                let Ok(adapter) = factory.EnumAdapters1(i) else { break };
                let Ok(desc) = adapter.GetDesc1() else { continue };
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                let memory = desc.DedicatedVideoMemory as u64;
                if memory > best.1 {
                    let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
                    best = (String::from_utf16_lossy(&desc.Description[..len]).trim().to_string(), memory);
                }
            }
        }
    }
    (best.0, ((best.1 + (512 << 20)) >> 30) as u32)
}

#[cfg(not(windows))]
fn card() -> (String, u32) {
    (String::from("tarjeta desconocida"), 0)
}

/// The processor's name, as it gives it.
fn processor() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        #[allow(unused_unsafe)]
        // SAFETY: CPUID is present on every x86-64 processor.
        let name = unsafe {
            use std::arch::x86_64::__cpuid;
            if __cpuid(0x8000_0000).eax >= 0x8000_0004 {
                let mut bytes = Vec::with_capacity(48);
                for leaf in 0x8000_0002u32..=0x8000_0004 {
                    let r = __cpuid(leaf);
                    for v in [r.eax, r.ebx, r.ecx, r.edx] {
                        bytes.extend_from_slice(&v.to_le_bytes());
                    }
                }
                String::from_utf8_lossy(&bytes).trim_matches(char::from(0)).split_whitespace().collect::<Vec<_>>().join(" ")
            } else {
                String::new()
            }
        };
        if !name.is_empty() {
            return name;
        }
    }
    String::from("procesador desconocido")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtx_generations_are_read_from_names() {
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 4090"), 40);
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 5070 Ti"), 50);
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 3080"), 30);
        assert_eq!(rtx_generation("NVIDIA GeForce GTX 1080"), 0);
        assert_eq!(rtx_generation("AMD Radeon RX 7900 XTX"), 0);
    }

    #[test]
    fn the_automatic_mode_follows_the_pc() {
        let rig = Equipo { gpu: "NVIDIA GeForce RTX 4090".into(), vram_gb: 24, nvidia: true, rtx: 40, cpu: "13th Gen Intel(R) Core(TM) i9-13900K".into(), hilos: 32 };
        assert_eq!(rig.modo(), Modo::Equilibrado);
        assert!(rig.framegen());
        let older = Equipo { rtx: 30, vram_gb: 10, ..rig.clone() };
        assert_eq!(older.modo(), Modo::Fps);
        assert!(!older.framegen() && older.dlss());
    }
}
