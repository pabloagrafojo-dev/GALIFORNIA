//! Pads that Windows does not give as XInput (a Switch Pro controller or a
//! generic pad over Bluetooth, such as the player's "Wireless Gamepad (057E:2009)"):
//! read through Windows' HID API and handed to the menus as the XInput buttons
//! they already understand (`App::pad`). Each handle gets its own copy of the
//! pad's reports, so the engine, which reads the same pad, is not disturbed.
//!
//! Since run 220457 ("the pad did nothing in GALIFORNIA's menu"):
//! - Every pad is read, each on a thread of its own, and the devices are
//!   looked at again every [`LOOK_EVERY`]. A pad that comes after GALIFORNIA
//!   started (switched on, woken, back in range) is read too. A device that
//!   never sends a report (another program's virtual pad, a joystick nobody
//!   touches) no longer keeps the real pad from being read, as it did when
//!   only the first device found was read.
//! - The reads are overlapped and waited for a slice at a time. When a pad's
//!   device goes (a Bluetooth pad switched off can leave a plain read waiting
//!   for ever), its reader cancels its read (`CancelIoEx`), waits for it to
//!   end, frees the device and ends: no thread or handle is left behind.
//! - XInput's own devices (`IG_` in their path) are XInput's, as in the engine.
//! - Home is not read here: the engine reads it and tells GALIFORNIA (its
//!   pause, `VACA_PAD_PAUSE`), so each press is taken once.
//! - The Switch Pro's reports are read as the engine reads them (`vaca-hle`
//!   `generic.rs`, `parse_switch_pro`): the simple mode (`0x3F`), and the full
//!   one (`0x30`) that another program may have put the pad in. The
//!   HID description does not lay out the full mode, so with that alone the
//!   menus saw no button at all in it. Its face buttons go by position, as in
//!   the game: the bottom one accepts.
//! - The log of the menus (`registro`) says which devices are read, which
//!   reports they send, and when a pad comes or goes.
//! - Nothing is ever written to a pad here: no output or feature report, no
//!   change of its report mode. The engine alone writes (the Switch Pro's
//!   rumble, `vaca-hle` `generic.rs`). The pad answers its order to switch the
//!   rumble on with a report `0x21`, which every open handle gets, this one
//!   too (runs 1429 and 1452, some 20 ms after the engine's order): a reply, not
//!   input and not another report mode, and it is left.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::{HRESULT, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::*;
use windows::Win32::UI::Input::XboxController::*;

use super::registro;

/// How often the devices present are looked at again.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// A pad's state older than this is taken as let go (its device may have gone
/// without a last report). Long enough for a held button: the simple mode
/// sends reports only when something changes.
const STALE: Duration = Duration::from_secs(30);

const A: u16 = XINPUT_GAMEPAD_A.0;
const B: u16 = XINPUT_GAMEPAD_B.0;
const LB: u16 = XINPUT_GAMEPAD_LEFT_SHOULDER.0;
const RB: u16 = XINPUT_GAMEPAD_RIGHT_SHOULDER.0;
const START: u16 = XINPUT_GAMEPAD_START.0;
const UP: u16 = XINPUT_GAMEPAD_DPAD_UP.0;
const DOWN: u16 = XINPUT_GAMEPAD_DPAD_DOWN.0;
const LEFT: u16 = XINPUT_GAMEPAD_DPAD_LEFT.0;
const RIGHT: u16 = XINPUT_GAMEPAD_DPAD_RIGHT.0;

/// One pad being read: its last state (XInput buttons, left stick as -1, 0 or
/// 1, up positive) and when it was read.
struct Seen {
    id: u64,
    buttons: u16,
    x: i8,
    y: i8,
    at: Instant,
}

/// A reader: its device's path, its id and the flag that tells it to stop
/// (its device is gone: it cancels its read, frees the device and ends).
struct Reading {
    path: Vec<u16>,
    id: u64,
    stop: Arc<AtomicBool>,
}

/// The pads being read, their readers, and the paths whose read failed at
/// once, not opened again until the time given.
#[derive(Default)]
struct Pads {
    seen: Vec<Seen>,
    reading: Vec<Reading>,
    resting: Vec<(Vec<u16>, Instant)>,
}

/// A reader waits for a report this long at a time, then looks at its stop flag.
const WAIT_SLICE_MS: u32 = 250;

/// A read that ends this soon after the pad was opened...
const FAILS_AT_ONCE: Duration = Duration::from_secs(5);
/// ...leaves the device alone this long (a pad Windows still lists but that
/// cannot be read would otherwise be opened again every [`LOOK_EVERY`]).
const REST: Duration = Duration::from_secs(30);

type Shared = Arc<Mutex<Pads>>;

fn lock(shared: &Shared) -> std::sync::MutexGuard<'_, Pads> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) struct HidPad {
    pads: Shared,
}

impl HidPad {
    pub(super) fn start() -> HidPad {
        let pads: Shared = Arc::new(Mutex::new(Pads::default()));
        let mine = pads.clone();
        let _ = std::thread::Builder::new().name("galifornia-hidpad".into()).spawn(move || watch(&mine));
        HidPad { pads }
    }

    /// The pads read as one: their buttons together and the stick of the one
    /// last moved, while any HID pad is read; `None` with none.
    pub(super) fn state(&self) -> Option<(u16, i8, i8)> {
        let pads = lock(&self.pads);
        if pads.reading.is_empty() {
            return None;
        }
        let live = pads.seen.iter().filter(|s| s.at.elapsed() < STALE);
        let buttons = live.clone().fold(0, |b, s| b | s.buttons);
        let (x, y) = live.filter(|s| s.x != 0 || s.y != 0).max_by_key(|s| s.at).map_or((0, 0), |s| (s.x, s.y));
        Some((buttons, x, y))
    }
}

/// The paths of the HID devices present.
unsafe fn paths() -> Vec<Vec<u16>> {
    let mut out = Vec::new();
    let guid = HidD_GetHidGuid();
    let Ok(set) = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else {
        return out;
    };
    for i in 0..256 {
        let mut data = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        if SetupDiEnumDeviceInterfaces(set, None, &guid, i, &mut data).is_err() {
            break;
        }
        let mut need = 0u32;
        let _ = SetupDiGetDeviceInterfaceDetailW(set, &data, None, 0, Some(&mut need), None);
        if need < 8 {
            continue;
        }
        let mut buf = vec![0u64; (need as usize).div_ceil(8)];
        let detail = buf.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
        (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        if SetupDiGetDeviceInterfaceDetailW(set, &data, Some(detail), need, None, None).is_ok() {
            let p = (&raw const (*detail).DevicePath).cast::<u16>();
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            let mut path: Vec<u16> = std::slice::from_raw_parts(p, n).to_vec();
            path.push(0);
            out.push(path);
        }
    }
    let _ = SetupDiDestroyDeviceInfoList(set);
    out
}

/// The devices, looked at every [`LOOK_EVERY`]: each pad not read yet gets a
/// reader. A pad whose device is gone is forgotten at once (it holds nothing
/// down) and its reader is told to stop: a Bluetooth pad switched off can
/// leave a read waiting for ever, so the reads are overlapped and the reader
/// cancels its own (`CancelIoEx`) within [`WAIT_SLICE_MS`], frees the device
/// and ends. No thread or handle is left behind.
fn watch(pads: &Shared) {
    // Devices that are not pads (keyboards, mice, XInput's own), not looked at again while present.
    let mut others: Vec<Vec<u16>> = Vec::new();
    let mut said_count = None;
    let mut next_id = 0u64;
    loop {
        // SAFETY: Windows' setup calls into buffers of our own.
        let present = unsafe { paths() };
        // An empty list is a failed look, not every device gone: the keyboard is one.
        if !present.is_empty() {
            others.retain(|p| present.contains(p));
            {
                let mut guard = lock(pads);
                let Pads { seen, reading, resting } = &mut *guard;
                resting.retain(|(path, until)| present.contains(path) && Instant::now() < *until);
                reading.retain(|r| {
                    let here = present.contains(&r.path);
                    if !here {
                        r.stop.store(true, Ordering::Relaxed);
                        seen.retain(|s| s.id != r.id);
                        registro::line(format!("HID: el mando {} ya no está (se deja de leer)", short(&r.path)));
                    }
                    here
                });
            }
            for path in &present {
                let busy = {
                    let guard = lock(pads);
                    guard.reading.iter().any(|r| &r.path == path) || guard.resting.iter().any(|(p, _)| p == path)
                };
                if busy || others.contains(path) {
                    continue;
                }
                if String::from_utf16_lossy(path).to_ascii_lowercase().contains("ig_") {
                    others.push(path.clone());
                    continue;
                }
                // SAFETY: Windows' HID calls on handles of our own.
                match unsafe { look(path) } {
                    Look::Other => others.push(path.clone()),
                    // Looked at again next time (busy, or going away).
                    Look::Unknown => {}
                    Look::Pad(device) => {
                        next_id += 1;
                        let id = next_id;
                        registro::line(format!(
                            "HID: mando encontrado {} ({:04X}:{:04X}, {}), informes de {} bytes: se lee",
                            short(path),
                            device.vendor,
                            device.product,
                            if device.switch_pro { "Switch Pro, los dos modos" } else { "genérico" },
                            device.caps.InputReportByteLength
                        ));
                        let stop = Arc::new(AtomicBool::new(false));
                        {
                            let mut guard = lock(pads);
                            guard.reading.push(Reading { path: path.clone(), id, stop: stop.clone() });
                            guard.seen.push(Seen { id, buttons: 0, x: 0, y: 0, at: Instant::now() });
                        }
                        let (mine, label, path) = (pads.clone(), short(path), path.clone());
                        let started = std::thread::Builder::new()
                            .name("galifornia-hidpad-reader".into())
                            // SAFETY: the device's handle and data, moved to the reader that alone uses them.
                            .spawn(move || unsafe { read(device, id, &path, &stop, &mine) });
                        if let Err(error) = started {
                            // The closure was dropped, and the device with it (closed, [`Device`]'s drop).
                            registro::line(format!("HID: no se pudo leer {label} ({error})"));
                            let mut guard = lock(pads);
                            guard.reading.retain(|r| r.id != id);
                            guard.seen.retain(|s| s.id != id);
                        }
                    }
                }
            }
            let count = lock(pads).reading.len();
            if said_count != Some(count) {
                said_count = Some(count);
                registro::line(format!("HID: {} dispositivos presentes, {count} mandos leídos", present.len()));
            }
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

/// A pad's handle and what reading its reports needs; moved to its reader.
struct Device {
    handle: HANDLE,
    pp: PHIDP_PREPARSED_DATA,
    caps: HIDP_CAPS,
    ranges: [(i32, i32); 3],
    vendor: u16,
    product: u16,
    /// A Switch Pro controller: its reports are read as the engine reads them.
    switch_pro: bool,
    /// Another Nintendo pad over USB: A is the right button and accepts.
    nintendo: bool,
}

// SAFETY: a device handle and its parser data, used by one thread at a time
// (the reader it is moved to).
unsafe impl Send for Device {}

impl Drop for Device {
    /// Its parser data freed and its handle closed, once no read is pending
    /// ([`read`] ends only after its last read is over).
    fn drop(&mut self) {
        // SAFETY: the device's own data and handle, freed once.
        unsafe {
            let _ = HidD_FreePreparsedData(self.pp);
            let _ = CloseHandle(self.handle);
        }
    }
}

enum Look {
    Pad(Device),
    Other,
    Unknown,
}

/// What the device is: a pad, opened to be read; something else; or not known
/// now (it would not open).
unsafe fn look(path: &[u16]) -> Look {
    // Without access: enough to ask what it is, and allowed for keyboards and mice too.
    let Ok(query) = CreateFileW(PCWSTR(path.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else {
        return Look::Unknown;
    };
    let mut attributes = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
    let attributes_known = HidD_GetAttributes(query, &mut attributes).as_bool();
    let mut pp = PHIDP_PREPARSED_DATA::default();
    if !HidD_GetPreparsedData(query, &mut pp).as_bool() {
        let _ = CloseHandle(query);
        return Look::Unknown;
    }
    let _ = CloseHandle(query);
    let mut caps = HIDP_CAPS::default();
    let pad = HidP_GetCaps(pp, &mut caps) == HIDP_STATUS_SUCCESS
        && caps.UsagePage == 0x01
        && (caps.Usage == 0x05 || caps.Usage == 0x04)
        && caps.InputReportByteLength > 0;
    if !pad {
        let _ = HidD_FreePreparsedData(pp);
        return Look::Other;
    }
    // Overlapped: a read can be waited for a while at a time and cancelled ([`read`]).
    let Ok(handle) = CreateFileW(PCWSTR(path.as_ptr()), GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None)
    else {
        let _ = HidD_FreePreparsedData(pp);
        return Look::Unknown;
    };
    let (vendor, product) = if attributes_known { (attributes.VendorID, attributes.ProductID) } else { (0, 0) };
    let name = String::from_utf16_lossy(path).to_ascii_lowercase();
    Look::Pad(Device {
        handle,
        pp,
        caps,
        ranges: value_ranges(pp, &caps),
        vendor,
        product,
        switch_pro: vendor == 0x057E && matches!(product, 0x2009 | 0x200E),
        nintendo: name.contains("vid_057e"),
    })
}

/// One overlapped read of the device into `report`, waited for
/// [`WAIT_SLICE_MS`] at a time. With `stop` set meanwhile, the read is
/// cancelled (`CancelIoEx`) and waited for to the end, so that neither the
/// buffer nor the `OVERLAPPED` is left to a read still pending. The bytes
/// read; `Err` with why it ended.
unsafe fn read_once(device: &Device, event: isize, report: &mut [u8], stop: &AtomicBool) -> Result<usize, String> {
    const WAIT_TIMEOUT_HR: HRESULT = HRESULT::from_win32(WAIT_TIMEOUT.0);
    const IO_PENDING_HR: HRESULT = HRESULT::from_win32(ERROR_IO_PENDING.0);
    let mut overlapped = OVERLAPPED { hEvent: HANDLE(event as *mut core::ffi::c_void), ..Default::default() };
    if let Err(error) = ReadFile(device.handle, Some(report), None, Some(&mut overlapped)) {
        if error.code() != IO_PENDING_HR {
            return Err(format!("{error}"));
        }
    }
    let mut got = 0u32;
    loop {
        match GetOverlappedResultEx(device.handle, &overlapped, &mut got, WAIT_SLICE_MS, false) {
            Ok(()) => return Ok(got as usize),
            Err(error) if error.code() == WAIT_TIMEOUT_HR => {
                if stop.load(Ordering::Relaxed) {
                    let _ = CancelIoEx(device.handle, Some(&overlapped));
                    // Waited to the end: the read cancelled (or done meanwhile).
                    let _ = GetOverlappedResult(device.handle, &overlapped, &mut got, true);
                    return Err("el dispositivo ya no está: lectura cancelada".to_string());
                }
            }
            Err(error) => return Err(format!("{error}")),
        }
    }
}

/// Reads the pad until it fails or is told to stop, then forgets it (it is
/// looked for again) and frees the device ([`Device`]'s drop).
unsafe fn read(device: Device, id: u64, path: &[u16], stop: &AtomicBool, pads: &Shared) {
    let name = short(path);
    let opened = Instant::now();
    let event = crate::win::new_event();
    let mut report = vec![0u8; usize::from(device.caps.InputReportByteLength)];
    let mut kind_said: Option<u8> = None;
    let mut unread_said = false;
    let why = loop {
        if event == 0 {
            break "no se pudo crear el evento de lectura".to_string();
        }
        if stop.load(Ordering::Relaxed) {
            break "el dispositivo ya no está".to_string();
        }
        let got = match read_once(&device, event, &mut report, stop) {
            Ok(0) => break "0 bytes".to_string(),
            Ok(got) => got.min(report.len()),
            Err(why) => break why,
        };
        let r = &mut report[..got];
        let kind = r[0];
        if kind_said != Some(kind) {
            kind_said = Some(kind);
            registro::line(format!("HID: {name} manda informes 0x{kind:02X}"));
        }
        let state = if device.switch_pro { parse_switch(r) } else { Some(parse(device.pp, r, &device.ranges, device.nintendo)) };
        match state {
            Some((buttons, x, y)) => {
                if let Some(s) = lock(pads).seen.iter_mut().find(|s| s.id == id) {
                    (s.buttons, s.x, s.y, s.at) = (buttons, x, y, Instant::now());
                }
            }
            None if !unread_said => {
                unread_said = true;
                registro::line(if device.switch_pro && kind == 0x21 {
                    format!("HID: {name}: informe 0x21 ({got} bytes): respuesta del mando a una orden del motor (activar la vibración), sin pulsaciones para los menús")
                } else {
                    format!("HID: {name}: informe 0x{kind:02X} que los menús no saben leer ({got} bytes)")
                });
            }
            None => {}
        }
    };
    crate::win::close(event);
    let stopped = stop.load(Ordering::Relaxed);
    let at_once = !stopped && opened.elapsed() < FAILS_AT_ONCE;
    {
        let mut guard = lock(pads);
        guard.reading.retain(|r| r.id != id);
        guard.seen.retain(|s| s.id != id);
        if at_once {
            guard.resting.push((path.to_vec(), Instant::now() + REST));
        }
    }
    registro::line(format!(
        "HID: {name}: lectura terminada ({why}){}",
        if stopped {
            String::new()
        } else if at_once {
            format!("; se buscará otra vez dentro de {} s", REST.as_secs())
        } else {
            "; se buscará otra vez".to_string()
        }
    ));
    drop(device);
}

/// The device's path, short (its bus, vendor and product part), for the log.
fn short(path: &[u16]) -> String {
    let text = String::from_utf16_lossy(path).trim_end_matches('\0').to_ascii_lowercase();
    let mut parts = text.trim_start_matches("\\\\?\\").split('#');
    let bus = parts.next().unwrap_or("");
    let ids = parts.next().unwrap_or("");
    format!("{bus}#{ids}")
}

/// The logical range of the hat (0x39) and of the X and Y axes (0x30, 0x31).
unsafe fn value_ranges(pp: PHIDP_PREPARSED_DATA, caps: &HIDP_CAPS) -> [(i32, i32); 3] {
    let mut out = [(0, 7), (0, 65535), (0, 65535)];
    let mut n = caps.NumberInputValueCaps;
    if n == 0 {
        return out;
    }
    let mut values = vec![HIDP_VALUE_CAPS::default(); n as usize];
    if HidP_GetValueCaps(HidP_Input, values.as_mut_ptr(), &mut n, pp) != HIDP_STATUS_SUCCESS {
        return out;
    }
    for v in &values[..n as usize] {
        if v.UsagePage != 0x01 {
            continue;
        }
        let usage = if v.IsRange.as_bool() { v.Anonymous.Range.UsageMin } else { v.Anonymous.NotRange.Usage };
        let range = (v.LogicalMin, v.LogicalMax);
        match usage {
            0x39 => out[0] = range,
            0x30 => out[1] = range,
            0x31 => out[2] = range,
            _ => {}
        }
    }
    out
}

/// A generic pad's report, as its HID description lays it out: XInput buttons
/// and the left stick.
unsafe fn parse(pp: PHIDP_PREPARSED_DATA, report: &mut [u8], ranges: &[(i32, i32); 3], nintendo: bool) -> (u16, i8, i8) {
    let mut buttons = 0u16;
    let mut usages = [0u16; 32];
    let mut n = usages.len() as u32;
    if HidP_GetUsages(HidP_Input, 0x09, 0, usages.as_mut_ptr(), &mut n, pp, &mut *report) == HIDP_STATUS_SUCCESS {
        let (accept, back) = if nintendo { (2, 1) } else { (1, 2) };
        for &u in &usages[..n as usize] {
            buttons |= match u {
                u if u == accept => A,
                u if u == back => B,
                5 => LB,
                6 => RB,
                10 => START,
                _ => 0,
            };
        }
    }
    let report: &[u8] = report;
    let value = |usage: u16| {
        let mut v = 0u32;
        (HidP_GetUsageValue(HidP_Input, 0x01, 0, usage, &mut v, pp, report) == HIDP_STATUS_SUCCESS).then_some(v as i32)
    };
    if let Some(hat) = value(0x39) {
        buttons |= hat_buttons(hat - ranges[0].0);
    }
    let axis = |v: Option<i32>, (lo, hi): (i32, i32)| -> i8 {
        let Some(v) = v else { return 0 };
        if hi <= lo {
            return 0;
        }
        let k = (v - lo) as f32 / (hi - lo) as f32 * 2.0 - 1.0;
        if k > 0.6 { 1 } else if k < -0.6 { -1 } else { 0 }
    };
    // HID's Y grows downwards; the menus' up is positive.
    (buttons, axis(value(0x30), ranges[1]), -axis(value(0x31), ranges[2]))
}

/// A hat's direction (0 up, clockwise to 7; anything else: none) as d-pad buttons.
fn hat_buttons(direction: i32) -> u16 {
    match direction {
        0 => UP,
        1 => UP | RIGHT,
        2 => RIGHT,
        3 => RIGHT | DOWN,
        4 => DOWN,
        5 => DOWN | LEFT,
        6 => LEFT,
        7 => LEFT | UP,
        _ => 0,
    }
}

/// A Switch Pro report, as the engine reads it (`vaca-hle` `generic.rs`,
/// `parse_switch_pro`): face buttons by position (the bottom one accepts, as
/// the game's A; the right one goes back), L and R, + and the d-pad, and the
/// left stick. `None`: a report that carries no input (a reply, say).
fn parse_switch(report: &[u8]) -> Option<(u16, i8, i8)> {
    match *report.first()? {
        // Full mode: 12-bit sticks, centred near 2048, up positive.
        0x30 if report.len() >= 12 => {
            let (right, shared, left) = (report[3], report[4], report[5]);
            let mut buttons = 0u16;
            for (down, mask) in [
                (right & 0x04 != 0, A),
                (right & 0x08 != 0, B),
                (right & 0x40 != 0, RB),
                (left & 0x40 != 0, LB),
                (shared & 0x02 != 0, START),
                (left & 0x02 != 0, UP),
                (left & 0x01 != 0, DOWN),
                (left & 0x08 != 0, LEFT),
                (left & 0x04 != 0, RIGHT),
            ] {
                if down {
                    buttons |= mask;
                }
            }
            let lx = i32::from(report[6]) | (i32::from(report[7] & 0x0F) << 8);
            let ly = i32::from(report[7] >> 4) | (i32::from(report[8]) << 4);
            let axis = |v: i32| if v > 2048 + 700 { 1 } else if v < 2048 - 700 { -1 } else { 0 };
            Some((buttons, axis(lx), axis(ly)))
        }
        // Simple mode: a hat, 16-bit sticks centred at 32768, down positive.
        0x3F if report.len() >= 12 => {
            let (b1, b2) = (report[1], report[2]);
            let mut buttons = hat_buttons(i32::from(report[3]));
            for (down, mask) in [(b1 & 0x01 != 0, A), (b1 & 0x02 != 0, B), (b1 & 0x10 != 0, LB), (b1 & 0x20 != 0, RB), (b2 & 0x02 != 0, START)] {
                if down {
                    buttons |= mask;
                }
            }
            let axis = |lo: u8, hi: u8| {
                let v = i32::from(u16::from_le_bytes([lo, hi])) - 32768;
                if v > 19_660 { 1 } else if v < -19_660 { -1 } else { 0 }
            };
            Some((buttons, axis(report[4], report[5]), -axis(report[6], report[7])))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_full_mode_is_read_by_position() {
        // 0x30: timer, battery, right buttons (B = bottom = 0x04), shared (+ = 0x02), left (up = 0x02).
        let mut report = [0u8; 49];
        report[0] = 0x30;
        report[3] = 0x04;
        report[4] = 0x02;
        report[5] = 0x02;
        // Left stick centred: 2048, 2048 (12-bit, packed).
        report[6] = 0x00;
        report[7] = 0x08;
        report[8] = 0x80;
        assert_eq!(parse_switch(&report), Some((A | START | UP, 0, 0)));
        // The right one (Switch A, 0x08) goes back; the stick pushed right and up.
        report[3] = 0x08;
        report[4] = 0;
        report[5] = 0;
        let (x, y) = (3500u16, 3500u16);
        report[6] = (x & 0xFF) as u8;
        report[7] = ((x >> 8) as u8 & 0x0F) | (((y & 0x0F) as u8) << 4);
        report[8] = (y >> 4) as u8;
        assert_eq!(parse_switch(&report), Some((B, 1, 1)));
    }

    #[test]
    fn switch_simple_mode_is_read_by_position() {
        // 0x3F: buttons (B = bottom = 0x01, L = 0x10), (+ = 0x02), hat 8 (none), sticks centred.
        let mut report = [0u8; 12];
        report[0] = 0x3F;
        report[1] = 0x01 | 0x10;
        report[2] = 0x02;
        report[3] = 8;
        for at in [4, 6, 8, 10] {
            report[at] = 0x00;
            report[at + 1] = 0x80;
        }
        assert_eq!(parse_switch(&report), Some((A | LB | START, 0, 0)));
        // Hat down-left; the stick pushed down (Y grows downwards in this mode).
        report[1] = 0;
        report[2] = 0;
        report[3] = 5;
        report[6] = 0xFF;
        report[7] = 0xFF;
        assert_eq!(parse_switch(&report), Some((DOWN | LEFT, 0, -1)));
    }

    #[test]
    fn replies_without_input_are_left() {
        assert_eq!(parse_switch(&[0x81, 0, 0]), None);
        assert_eq!(parse_switch(&[]), None);
        // The reply to the engine's order to switch the rumble on (0x48), as
        // long as the pad's reports over Bluetooth: no button of the menus'.
        let mut reply = [0xFFu8; 362];
        reply[0] = 0x21;
        assert_eq!(parse_switch(&reply), None);
    }
}
