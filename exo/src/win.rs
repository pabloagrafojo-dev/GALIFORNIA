//! The few Windows calls GALIFORNIA's front end needs (user32 and kernel32, no
//! crates): whether Esc is down, whose window is in front, the game's windows
//! (to know when it shows one, to close them, to bring them back to the front),
//! a console for the command-line ways in, and a box for errors.
//!
//! Elsewhere than on Windows they answer as if there were no windows at all,
//! so that the rest builds and its tests run.

/// A window handle, as the calls take it.
pub type Hwnd = isize;

/// The Esc key.
pub const VK_ESCAPE: i32 = 0x1B;
/// F1: with GALIFORNIA, the pause menu too (the engine's own F1 menu stays shut).
pub const VK_F1: i32 = 0x70;

#[cfg(windows)]
mod ffi {
    use super::Hwnd;

    pub type EnumProc = unsafe extern "system" fn(Hwnd, isize) -> i32;

    #[link(name = "user32")]
    extern "system" {
        pub fn GetAsyncKeyState(vkey: i32) -> i16;
        pub fn GetForegroundWindow() -> Hwnd;
        pub fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
        pub fn EnumWindows(callback: Option<EnumProc>, lparam: isize) -> i32;
        pub fn IsWindowVisible(hwnd: Hwnd) -> i32;
        pub fn IsIconic(hwnd: Hwnd) -> i32;
        pub fn GetWindow(hwnd: Hwnd, cmd: u32) -> Hwnd;
        pub fn PostMessageW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> i32;
        pub fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
        pub fn SetForegroundWindow(hwnd: Hwnd) -> i32;
        pub fn BringWindowToTop(hwnd: Hwnd) -> i32;
        pub fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
        pub fn MessageBoxW(hwnd: Hwnd, text: *const u16, caption: *const u16, kind: u32) -> i32;
        pub fn GetClassNameW(hwnd: Hwnd, class: *mut u16, len: i32) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetConsoleWindow() -> Hwnd;
        pub fn AttachConsole(pid: u32) -> i32;
        pub fn AllocConsole() -> i32;
        pub fn CreateJobObjectW(attributes: *const core::ffi::c_void, name: *const u16) -> isize;
        pub fn SetInformationJobObject(job: isize, class: i32, info: *const core::ffi::c_void, len: u32) -> i32;
        pub fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
        pub fn TerminateJobObject(job: isize, exit_code: u32) -> i32;
        pub fn CreateEventW(attributes: *const core::ffi::c_void, manual_reset: i32, initial: i32, name: *const u16) -> isize;
        pub fn SetEvent(event: isize) -> i32;
        pub fn ResetEvent(event: isize) -> i32;
        pub fn WaitForSingleObject(handle: isize, milliseconds: u32) -> u32;
        pub fn GetLastError() -> u32;
        pub fn CreateMutexW(attributes: *const core::ffi::c_void, initial_owner: i32, name: *const u16) -> isize;
        pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        pub fn QueryFullProcessImageNameW(process: isize, flags: u32, name: *mut u16, len: *mut u32) -> i32;
        pub fn CloseHandle(handle: isize) -> i32;
    }

    pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    /// `JOBOBJECT_BASIC_LIMIT_INFORMATION`, `IO_COUNTERS` and
    /// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` as winnt.h lays them out.
    #[repr(C)]
    #[derive(Default)]
    pub struct BasicLimits {
        pub per_process_user_time: i64,
        pub per_job_user_time: i64,
        pub limit_flags: u32,
        pub minimum_working_set: usize,
        pub maximum_working_set: usize,
        pub active_process_limit: u32,
        pub affinity: usize,
        pub priority_class: u32,
        pub scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct ExtendedLimits {
        pub basic: BasicLimits,
        pub io: [u64; 6],
        pub process_memory_limit: usize,
        pub job_memory_limit: usize,
        pub peak_process_memory: usize,
        pub peak_job_memory: usize,
    }

    pub const JOB_EXTENDED_LIMIT_INFORMATION: i32 = 9;
    pub const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;

    pub const WM_CLOSE: u32 = 0x0010;
    pub const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    pub const MB_ICONERROR: u32 = 0x10;
    pub const SW_RESTORE: i32 = 9;
    pub const GW_OWNER: u32 = 4;
    pub const VK_MENU: u8 = 0x12;
    pub const KEYEVENTF_KEYUP: u32 = 0x0002;
}

/// Whether the key is down now.
#[cfg(windows)]
pub fn key_down(vk: i32) -> bool {
    // SAFETY: a plain query.
    (unsafe { ffi::GetAsyncKeyState(vk) }) < 0
}

/// The process whose window is in front (0: none).
#[cfg(windows)]
pub fn foreground_pid() -> u32 {
    let mut pid = 0u32;
    // SAFETY: plain queries; a null window gives process 0.
    unsafe {
        let hwnd = ffi::GetForegroundWindow();
        if hwnd != 0 {
            ffi::GetWindowThreadProcessId(hwnd, &mut pid);
        }
    }
    pid
}

/// The visible top-level windows of process `pid` that no other window owns.
#[cfg(windows)]
pub fn windows_of(pid: u32) -> Vec<Hwnd> {
    struct Looking {
        pid: u32,
        found: Vec<Hwnd>,
    }
    unsafe extern "system" fn each(hwnd: Hwnd, lparam: isize) -> i32 {
        // SAFETY: `lparam` is the `Looking` below, alive for the whole call.
        let looking = unsafe { &mut *(lparam as *mut Looking) };
        let mut pid = 0u32;
        // SAFETY: plain queries of a window the system hands us.
        unsafe {
            ffi::GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == looking.pid && ffi::IsWindowVisible(hwnd) != 0 && ffi::GetWindow(hwnd, ffi::GW_OWNER) == 0 {
                looking.found.push(hwnd);
            }
        }
        1
    }
    let mut looking = Looking { pid, found: Vec::new() };
    // SAFETY: the callback only writes into `looking`, which outlives the call.
    unsafe { ffi::EnumWindows(Some(each), &mut looking as *mut Looking as isize) };
    looking.found
}

/// Asks every window of process `pid` to close, as the close button does.
/// Whether there was a window to ask.
#[cfg(windows)]
pub fn close_windows(pid: u32) -> bool {
    let windows = windows_of(pid);
    for &hwnd in &windows {
        // SAFETY: posting a message to a window; it may be gone meanwhile.
        unsafe { ffi::PostMessageW(hwnd, ffi::WM_CLOSE, 0, 0) };
    }
    !windows.is_empty()
}

/// The processes GALIFORNIA starts (the engine, the shader preload), as one job:
/// ended together ([`Job::kill`]: the engine and whatever it started), and
/// by Windows itself if GALIFORNIA ends first, however it ends, so that nothing
/// of the game is left running behind a GALIFORNIA that is gone.
#[cfg(windows)]
pub struct Job(isize);

#[cfg(windows)]
impl Job {
    pub fn new() -> Option<Job> {
        // SAFETY: a job of our own, with the one limit set from a structure
        // that outlives the call.
        unsafe {
            let job = ffi::CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job == 0 {
                return None;
            }
            let mut limits = ffi::ExtendedLimits::default();
            limits.basic.limit_flags = ffi::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            ffi::SetInformationJobObject(
                job,
                ffi::JOB_EXTENDED_LIMIT_INFORMATION,
                (&limits as *const ffi::ExtendedLimits).cast(),
                std::mem::size_of::<ffi::ExtendedLimits>() as u32,
            );
            Some(Job(job))
        }
    }

    /// Puts a process just started (its handle) into the job.
    pub fn take(&self, process: isize) -> bool {
        // SAFETY: our job and a live process handle.
        unsafe { ffi::AssignProcessToJobObject(self.0, process) != 0 }
    }

    /// Ends every process of the job now.
    pub fn kill(&self) {
        // SAFETY: our job.
        unsafe { ffi::TerminateJobObject(self.0, 1) };
    }
}

/// What asking for the foreground did ([`take_foreground`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Front {
    /// No window to give it to.
    NoWindow,
    /// Given at once.
    Took,
    /// Given after a tap of Alt.
    TookWithAlt,
    /// Not given: another window keeps it.
    Refused,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Front {
    /// For the log of the menus.
    pub fn said(self) -> &'static str {
        match self {
            Front::NoWindow => "sin ventana",
            Front::Took => "conseguido",
            Front::TookWithAlt => "conseguido con Alt",
            Front::Refused => "negado",
        }
    }

    pub fn took(self) -> bool {
        matches!(self, Front::Took | Front::TookWithAlt)
    }
}

/// Asks Windows to put `hwnd` in front. Windows gives the foreground only to
/// the program that had the last input, or that one let have it: with the
/// game in front, Esc or F1 opening the pause, the engine lets GALIFORNIA
/// (`vaca-gpu` `host/menu.rs`). Refused, a tap of Alt (input of ours, as every
/// launcher does it) is the last resort.
#[cfg(windows)]
pub fn take_foreground(hwnd: Hwnd) -> Front {
    if hwnd == 0 {
        return Front::NoWindow;
    }
    // SAFETY: plain window calls on a window that may be gone meanwhile.
    unsafe {
        if ffi::IsIconic(hwnd) != 0 {
            ffi::ShowWindow(hwnd, ffi::SW_RESTORE);
        }
        ffi::BringWindowToTop(hwnd);
        if ffi::SetForegroundWindow(hwnd) != 0 && ffi::GetForegroundWindow() == hwnd {
            return Front::Took;
        }
        ffi::keybd_event(ffi::VK_MENU, 0, 0, 0);
        ffi::keybd_event(ffi::VK_MENU, 0, ffi::KEYEVENTF_KEYUP, 0);
        if ffi::SetForegroundWindow(hwnd) != 0 && ffi::GetForegroundWindow() == hwnd {
            Front::TookWithAlt
        } else {
            Front::Refused
        }
    }
}

/// Brings the first window of process `pid` to the front ([`take_foreground`]).
#[cfg(windows)]
pub fn bring_to_front(pid: u32) -> Front {
    match windows_of(pid).first() {
        Some(&hwnd) => take_foreground(hwnd),
        None => Front::NoWindow,
    }
}

/// The window in front, for the log: its program, process and class.
#[cfg(windows)]
pub fn foreground_owner() -> String {
    let mut class = [0u16; 128];
    let mut path = [0u16; 512];
    let mut path_len = path.len() as u32;
    let mut pid = 0u32;
    // SAFETY: plain queries into buffers that outlive the calls, with their
    // lengths given; the process handle opened here is closed here.
    let (class_len, named) = unsafe {
        let hwnd = ffi::GetForegroundWindow();
        if hwnd == 0 {
            return "ninguna ventana".into();
        }
        ffi::GetWindowThreadProcessId(hwnd, &mut pid);
        let process = ffi::OpenProcess(ffi::PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        let named = process != 0 && ffi::QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut path_len) != 0;
        if process != 0 {
            ffi::CloseHandle(process);
        }
        (ffi::GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32).max(0) as usize, named)
    };
    let path = if named { String::from_utf16_lossy(&path[..(path_len as usize).min(512)]) } else { String::new() };
    let program = path.rsplit(['\\', '/']).next().filter(|p| !p.is_empty()).unwrap_or("?");
    format!("{program} (proceso {pid}, clase {})", String::from_utf16_lossy(&class[..class_len.min(128)]))
}

/// The name of the event GALIFORNIA holds set while its menus are up; the
/// engine reads it (`vaca-hle` `gameinput.rs`, `menus_shown`).
/// One GALIFORNIA at a time (revision I1): a second one would read the pad
/// and the keys behind the game and share the engine's events. True if this
/// is the only one; the mutex is held for the life of the process.
#[cfg(windows)]
pub fn only_instance() -> bool {
    let name: Vec<u16> = "Local\\GALIFORNIA.instancia".encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: a named mutex of our own, never closed; the name outlives the call.
    unsafe {
        let m = ffi::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        !(m != 0 && ffi::GetLastError() == 183)
    }
}

#[cfg(not(windows))]
pub fn only_instance() -> bool {
    true
}

#[cfg(windows)]
pub const MENUS_EVENT: &str = "Local\\GALIFORNIA.menus";

/// GALIFORNIA's menus up or down, told to the engine through [`MENUS_EVENT`].
/// With them up the pad and the keys are the menus'; with them down, the
/// title's, whatever window is in front: one reader at a time, which does not
/// hang on Windows giving the foreground (run 220457).
#[cfg(windows)]
pub struct MenusEvent(isize);

#[cfg(windows)]
impl MenusEvent {
    /// Made down; the Windows error if it could not be.
    pub fn new() -> Result<MenusEvent, u32> {
        let name: Vec<u16> = MENUS_EVENT.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: a manual-reset event of our own; its name is NUL-terminated and outlives the call.
        let event = unsafe { ffi::CreateEventW(std::ptr::null(), 1, 0, name.as_ptr()) };
        if event == 0 {
            // SAFETY: a plain query.
            return Err(unsafe { ffi::GetLastError() });
        }
        Ok(MenusEvent(event))
    }

    pub fn set(&self, up: bool) {
        // SAFETY: our event, held for the life of the menus.
        unsafe {
            if up {
                ffi::SetEvent(self.0);
            } else {
                ffi::ResetEvent(self.0);
            }
        }
    }
}

/// The name of the event the engine sets when the pad's Home is pressed
/// (`vaca-hle` `gameinput.rs`, `ask_galifornia_pause`; `VACA_PAD_PAUSE`).
#[cfg(windows)]
pub const PAUSE_EVENT: &str = "Local\\GALIFORNIA.pause";

/// The pad's Home, from the engine ([`PAUSE_EVENT`]): an event that resets
/// itself when taken, so each press is taken once.
#[cfg(windows)]
pub struct PauseEvent(isize);

#[cfg(windows)]
impl PauseEvent {
    /// Made unset; the Windows error if it could not be.
    pub fn new() -> Result<PauseEvent, u32> {
        let name: Vec<u16> = PAUSE_EVENT.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: an auto-reset event of our own; its name is NUL-terminated and outlives the call.
        let event = unsafe { ffi::CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        if event == 0 {
            // SAFETY: a plain query.
            return Err(unsafe { ffi::GetLastError() });
        }
        // A press left from an earlier GALIFORNIA whose event this still is: not ours.
        // SAFETY: our event; no wait.
        unsafe { ffi::WaitForSingleObject(event, 0) };
        Ok(PauseEvent(event))
    }

    /// Whether Home was pressed since the last look (the press is taken).
    pub fn taken(&self) -> bool {
        // SAFETY: our event; no wait.
        unsafe { ffi::WaitForSingleObject(self.0, 0) == 0 }
    }
}

/// An unnamed event that stays set until reset (for a device's overlapped
/// reads, `ui/hidpad.rs`); 0 if it could not be made. Closed with [`close`].
#[cfg(windows)]
pub fn new_event() -> isize {
    // SAFETY: an unnamed manual-reset event of our own.
    unsafe { ffi::CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) }
}

/// Closes a handle of ours.
#[cfg(windows)]
pub fn close(handle: isize) {
    if handle != 0 {
        // SAFETY: a handle of ours, closed once.
        unsafe { ffi::CloseHandle(handle) };
    }
}

/// A console for the command-line ways in (`--consola`, `--ayuda`): GALIFORNIA.exe
/// is a windowed program and has none of its own. The one it was typed in,
/// or a new one when it was started otherwise.
#[cfg(windows)]
pub fn attach_console() {
    // SAFETY: plain console calls; std reads the standard handles they set at each write.
    unsafe {
        if ffi::AttachConsole(ffi::ATTACH_PARENT_PROCESS) == 0 {
            ffi::AllocConsole();
        }
    }
}

/// Whether GALIFORNIA has a console to write to.
#[cfg(windows)]
pub fn has_console() -> bool {
    // SAFETY: a plain query.
    unsafe { ffi::GetConsoleWindow() != 0 }
}

/// An error the user must read: in a box, as the menus have no console.
#[cfg(windows)]
pub fn error_box(text: &str) {
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (text, caption) = (wide(text), wide("GALIFORNIA"));
    // SAFETY: two NUL-terminated strings that outlive the call.
    unsafe { ffi::MessageBoxW(0, text.as_ptr(), caption.as_ptr(), ffi::MB_ICONERROR) };
}

#[cfg(not(windows))]
pub fn key_down(_vk: i32) -> bool {
    false
}

#[cfg(not(windows))]
pub fn foreground_pid() -> u32 {
    0
}

#[cfg(not(windows))]
pub fn windows_of(_pid: u32) -> Vec<Hwnd> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn close_windows(_pid: u32) -> bool {
    false
}

#[cfg(not(windows))]
pub struct Job;

#[cfg(not(windows))]
impl Job {
    pub fn new() -> Option<Job> {
        None
    }

    pub fn take(&self, _process: isize) -> bool {
        false
    }

    pub fn kill(&self) {}
}

#[cfg(not(windows))]
pub fn bring_to_front(_pid: u32) -> Front {
    Front::NoWindow
}

#[cfg(not(windows))]
pub fn attach_console() {}

#[cfg(not(windows))]
pub fn has_console() -> bool {
    true
}

#[cfg(not(windows))]
pub fn error_box(text: &str) {
    eprintln!("{text}");
}
