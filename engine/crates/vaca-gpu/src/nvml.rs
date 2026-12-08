//! The card's power, how busy NVIDIA's driver says it is, its clocks and its
//! PCIe traffic (NVML, `nvml.dll`, which the driver installs), in the log
//! every five seconds, in every build. A thread of ours asks once a second
//! (`VACA_NVML=0`: not).
//!
//! Why: the card meter and the card's clock say for how long the card had
//! work of ours, not how hard it worked at it. A card busy the whole frame
//! that draws a third of its power is waiting (on the PCIe bus, on memory),
//! not computing: Nsight saw the graphics engine active 83 % of the time and
//! the SMs issuing in 9 % of their cycles (2 Dec 2026). The watts tell it in
//! every run, without Nsight.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

type Device = *mut c_void;
type Ret = i32;
const SUCCESS: Ret = 0;
const CLOCK_SM: u32 = 1;
const CLOCK_MEM: u32 = 2;
const PCIE_TX: u32 = 0;
const PCIE_RX: u32 = 1;
const TEMPERATURE_GPU: u32 = 0;
/// Why the clocks are held back (`nvmlClocksEventReasons`).
const REASON_IDLE: u64 = 0x1;
const REASON_POWER_CAP: u64 = 0x4;
const REASON_SLOWDOWN: u64 = 0x8 | 0x80;
const REASON_THERMAL: u64 = 0x20 | 0x40;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Utilization {
    gpu: u32,
    memory: u32,
}

type Init = unsafe extern "C" fn() -> Ret;
type ByIndex = unsafe extern "C" fn(u32, *mut Device) -> Ret;
type GetU32 = unsafe extern "C" fn(Device, *mut u32) -> Ret;
type GetKindU32 = unsafe extern "C" fn(Device, u32, *mut u32) -> Ret;
type GetUse = unsafe extern "C" fn(Device, *mut Utilization) -> Ret;
type GetU64 = unsafe extern "C" fn(Device, *mut u64) -> Ret;

/// NVML's calls, for the first card.
struct Api {
    device: Device,
    power: GetU32,
    limit: GetU32,
    utilization: GetUse,
    clock: GetKindU32,
    pcie: GetKindU32,
    reasons: Option<GetU64>,
    pstate: GetU32,
    temperature: GetKindU32,
}

/// What was asked since the last line.
struct Sums {
    samples: u32,
    power_mw: u64,
    power_top_mw: u32,
    limit_mw: u32,
    gpu: u64,
    memory: u64,
    sm_mhz: u64,
    memory_mhz: u64,
    pcie: u32,
    rx_kbs: u64,
    tx_kbs: u64,
    reasons: u32,
    idle: u32,
    power_cap: u32,
    thermal: u32,
    slowdown: u32,
    pstate_low: u32,
    pstate_high: u32,
    temperature_top: u32,
}

impl Sums {
    const NEW: Sums = Sums {
        samples: 0,
        power_mw: 0,
        power_top_mw: 0,
        limit_mw: 0,
        gpu: 0,
        memory: 0,
        sm_mhz: 0,
        memory_mhz: 0,
        pcie: 0,
        rx_kbs: 0,
        tx_kbs: 0,
        reasons: 0,
        idle: 0,
        power_cap: 0,
        thermal: 0,
        slowdown: 0,
        pstate_low: u32::MAX,
        pstate_high: 0,
        temperature_top: 0,
    };
}

static SUMS: Mutex<Sums> = Mutex::new(Sums::NEW);
static STARTED: AtomicBool = AtomicBool::new(false);
/// Why NVML is not asked (said once).
static FAILED: Mutex<Option<String>> = Mutex::new(None);
static SAID: AtomicBool = AtomicBool::new(false);

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Loads NVML and finds the first card.
fn load() -> Result<Api, String> {
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    // The driver puts it in System32; older drivers in NVSMI.
    let system = wide("nvml.dll");
    // SAFETY: a NUL-terminated name, looked for in System32 only.
    let mut module = unsafe { LoadLibraryExW(system.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if module.is_null() {
        let old = wide(r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll");
        // SAFETY: a NUL-terminated full path; its own folder and System32.
        module = unsafe {
            LoadLibraryExW(old.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32)
        };
    }
    if module.is_null() {
        return Err(format!("nvml.dll did not load ({})", std::io::Error::last_os_error()));
    }
    let find = |name: &[u8]| -> Option<*const c_void> {
        // SAFETY: a loaded module and a NUL-terminated name.
        unsafe { GetProcAddress(module, name.as_ptr()) }.map(|f| f as *const c_void)
    };
    macro_rules! get {
        ($name:literal, $t:ty) => {
            match find(concat!($name, "\0").as_bytes()) {
                // SAFETY: NVML's export of that name has the header's signature.
                Some(f) => unsafe { std::mem::transmute::<*const c_void, $t>(f) },
                None => return Err(format!("nvml.dll has no {}", $name)),
            }
        };
    }
    let init = get!("nvmlInit_v2", Init);
    let by_index = get!("nvmlDeviceGetHandleByIndex_v2", ByIndex);
    // SAFETY: NVML's own start, once.
    let started = unsafe { init() };
    if started != SUCCESS {
        return Err(format!("nvmlInit_v2 returned {started}"));
    }
    let mut device: Device = std::ptr::null_mut();
    // SAFETY: an out-pointer to a local.
    let found = unsafe { by_index(0, &mut device) };
    if found != SUCCESS || device.is_null() {
        return Err(format!("no card 0 ({found})"));
    }
    let reasons = find(b"nvmlDeviceGetCurrentClocksEventReasons\0")
        .or_else(|| find(b"nvmlDeviceGetCurrentClocksThrottleReasons\0"))
        // SAFETY: both exports have that signature (the second is the old name).
        .map(|f| unsafe { std::mem::transmute::<*const c_void, GetU64>(f) });
    Ok(Api {
        device,
        power: get!("nvmlDeviceGetPowerUsage", GetU32),
        limit: get!("nvmlDeviceGetEnforcedPowerLimit", GetU32),
        utilization: get!("nvmlDeviceGetUtilizationRates", GetUse),
        clock: get!("nvmlDeviceGetClockInfo", GetKindU32),
        pcie: get!("nvmlDeviceGetPcieThroughput", GetKindU32),
        reasons,
        pstate: get!("nvmlDeviceGetPerformanceState", GetU32),
        temperature: get!("nvmlDeviceGetTemperature", GetKindU32),
    })
}

/// One look at the card, into [`SUMS`].
fn sample(api: &Api, limit_mw: u32) {
    let (mut power, mut sm, mut memory_mhz) = (0u32, 0u32, 0u32);
    let mut busy = Utilization::default();
    // SAFETY: NVML's calls on its card, into locals.
    let basic = unsafe {
        (api.power)(api.device, &mut power) == SUCCESS
            && (api.utilization)(api.device, &mut busy) == SUCCESS
            && (api.clock)(api.device, CLOCK_SM, &mut sm) == SUCCESS
            && (api.clock)(api.device, CLOCK_MEM, &mut memory_mhz) == SUCCESS
    };
    if !basic {
        return;
    }
    let (mut rx, mut tx) = (0u32, 0u32);
    // SAFETY: as above (each of these counts takes some 20 ms).
    let pcie = unsafe {
        (api.pcie)(api.device, PCIE_RX, &mut rx) == SUCCESS && (api.pcie)(api.device, PCIE_TX, &mut tx) == SUCCESS
    };
    let mut reasons = 0u64;
    // SAFETY: as above.
    let reasons_known = api.reasons.is_some_and(|f| unsafe { f(api.device, &mut reasons) } == SUCCESS);
    let mut pstate = 0u32;
    // SAFETY: as above.
    let pstate_known = unsafe { (api.pstate)(api.device, &mut pstate) } == SUCCESS && pstate < 16;
    let mut temperature = 0u32;
    // SAFETY: as above.
    let temperature_known = unsafe { (api.temperature)(api.device, TEMPERATURE_GPU, &mut temperature) } == SUCCESS;
    let mut s = held(&SUMS);
    s.samples += 1;
    s.power_mw += u64::from(power);
    s.power_top_mw = s.power_top_mw.max(power);
    s.limit_mw = limit_mw;
    s.gpu += u64::from(busy.gpu);
    s.memory += u64::from(busy.memory);
    s.sm_mhz += u64::from(sm);
    s.memory_mhz += u64::from(memory_mhz);
    if pcie {
        s.pcie += 1;
        s.rx_kbs += u64::from(rx);
        s.tx_kbs += u64::from(tx);
    }
    if reasons_known {
        s.reasons += 1;
        s.idle += u32::from(reasons & REASON_IDLE != 0);
        s.power_cap += u32::from(reasons & REASON_POWER_CAP != 0);
        s.thermal += u32::from(reasons & REASON_THERMAL != 0);
        s.slowdown += u32::from(reasons & REASON_SLOWDOWN != 0);
    }
    if pstate_known {
        s.pstate_low = s.pstate_low.min(pstate);
        s.pstate_high = s.pstate_high.max(pstate);
    }
    if temperature_known {
        s.temperature_top = s.temperature_top.max(temperature);
    }
}

/// Starts the thread that asks, once.
fn start() {
    if STARTED.swap(true, Relaxed) {
        return;
    }
    if std::env::var_os("VACA_NVML").is_some_and(|v| v == "0") {
        *held(&FAILED) = Some("VACA_NVML=0".into());
        return;
    }
    let spawned = std::thread::Builder::new().name("vaca-nvml".into()).spawn(|| {
        let api = match load() {
            Ok(api) => api,
            Err(why) => {
                *held(&FAILED) = Some(why);
                return;
            }
        };
        let mut limit = 0u32;
        // SAFETY: NVML's call on its card, into a local.
        if unsafe { (api.limit)(api.device, &mut limit) } != SUCCESS {
            limit = 0;
        }
        loop {
            sample(&api, limit);
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
    if let Err(error) = spawned {
        *held(&FAILED) = Some(format!("no thread for it ({error})"));
    }
}

/// For the five-second lines: what the card did since the last one.
pub(crate) fn line() {
    start();
    if let Some(why) = held(&FAILED).clone() {
        if !SAID.swap(true, Relaxed) {
            tracing::info!("the card by NVML: not asked ({why})");
        }
        return;
    }
    let s = std::mem::replace(&mut *held(&SUMS), Sums::NEW);
    if s.samples == 0 {
        return;
    }
    let n = f64::from(s.samples);
    let watts = s.power_mw as f64 / n / 1000.0;
    let limit = f64::from(s.limit_mw) / 1000.0;
    let share = if limit > 0.0 { watts * 100.0 / limit } else { 0.0 };
    let pcie = if s.pcie > 0 {
        let k = 1024.0 / 1e9 / f64::from(s.pcie);
        format!("PCIe from the PC {:.2} GB/s, to the PC {:.2} GB/s", s.rx_kbs as f64 * k, s.tx_kbs as f64 * k)
    } else {
        "PCIe not told".to_string()
    };
    let pstates = if s.pstate_low <= s.pstate_high {
        format!("P{}..P{}", s.pstate_low, s.pstate_high)
    } else {
        "P-state not told".to_string()
    };
    tracing::info!(
        "the card by NVML over {} looks a second apart: {:.0} W on average, {:.0} W at most, of a limit of {:.0} W ({:.0} %); \
         a kernel running {:.0} % of the time, its memory read or written {:.0} %; clocks SM {:.0} MHz, memory {:.0} MHz; {}; \
         {}; clocks held back in {} of {} looks by the power cap, {} idle, {} by heat, {} slowed by the board; {} C at most \
         (VACA_NVML=0: not asked)",
        s.samples,
        watts,
        f64::from(s.power_top_mw) / 1000.0,
        limit,
        share,
        s.gpu as f64 / n,
        s.memory as f64 / n,
        s.sm_mhz as f64 / n,
        s.memory_mhz as f64 / n,
        pstates,
        pcie,
        s.power_cap,
        s.reasons,
        s.idle,
        s.thermal,
        s.slowdown,
        s.temperature_top,
    );
}
