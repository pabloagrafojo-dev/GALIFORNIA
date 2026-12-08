//! Thread-local values found with one `TlsGetValue` on the threads of ours
//! that live as long as the program (ronda GALIFORNIA R36, `fast_local!`).
//!
//! Why: on `x86_64-pc-windows-gnu` there is no native thread-local storage,
//! so every `thread_local!` goes through the standard library's keys. From
//! Rust 1.98 each access of one also registers the thread for the values'
//! destructors again (`std::sys::thread_local::guard::windows::enable`: an
//! add and a subtract on a counter every thread shares, a full fence and an
//! `FlsSetValue`), every time, even for a `Cell<bool>`. The profile of run
//! 220457 found the eight threads that translate lists with 67 % of their
//! samples there (the line of that shared counter going from core to core),
//! and the thread that lands submissions with 46 %: the values the tables
//! of a draw read slot by slot (`crate::draw`, `crate::descriptor::host`,
//! `crate::shadow`, `crate::residency`) were the most of it.
//!
//! Here such a value, on a thread that said it lives as long as the program
//! ([`adopt`]: the threads that translate lists, the relay), is made at its
//! first use and found again with one `TlsGetValue`; it is never dropped (the
//! thread never ends; the system takes it back with the process). On any
//! other thread (the title's, short-lived ones) the value is the standard
//! library's, as before: made, used and dropped as before.
//! `VACA_FAST_LOCAL=0`: the standard library's everywhere.

/// The value was used during or after the end of its thread (only the
/// standard library's values end, see the module's note).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gone;

/// A thread-local value: the standard library's ([`std::thread::LocalKey`])
/// and, on the threads of ours that [`adopt`], one found with a single
/// `TlsGetValue`. Declared with [`crate::fast_local!`].
pub(crate) struct FastLocal<T: 'static> {
    std: &'static std::thread::LocalKey<T>,
    #[cfg_attr(not(windows), allow(dead_code))]
    init: fn() -> T,
    /// This value's thread-local index plus one (0: not asked for yet;
    /// `u32::MAX`: none, the standard library's everywhere).
    #[cfg_attr(not(windows), allow(dead_code))]
    index: std::sync::atomic::AtomicU32,
}

impl<T: 'static> FastLocal<T> {
    #[doc(hidden)]
    pub(crate) const fn new(std: &'static std::thread::LocalKey<T>, init: fn() -> T) -> Self {
        FastLocal { std, init, index: std::sync::atomic::AtomicU32::new(0) }
    }

    /// As [`std::thread::LocalKey::with`].
    #[inline]
    pub(crate) fn with<R>(&'static self, f: impl FnOnce(&T) -> R) -> R {
        match self.try_with(f) {
            Ok(r) => r,
            Err(Gone) => panic!("a thread-local value was used during or after the end of its thread"),
        }
    }

    /// As [`std::thread::LocalKey::try_with`].
    #[inline]
    pub(crate) fn try_with<R>(&'static self, f: impl FnOnce(&T) -> R) -> Result<R, Gone> {
        #[cfg(windows)]
        if let Some(value) = self.here() {
            // SAFETY: made for this thread, which never ends, and only ever
            // handed out by reference ([`FastLocal::make`]).
            return Ok(f(unsafe { &*value }));
        }
        self.std.try_with(f).map_err(|_| Gone)
    }

    /// This thread's value if it is one of ours ([`adopt`]).
    #[cfg(windows)]
    #[inline]
    fn here(&'static self) -> Option<*const T> {
        let index = self.index.load(std::sync::atomic::Ordering::Relaxed);
        if index == 0 {
            return self.first();
        }
        if index == u32::MAX {
            return None;
        }
        // SAFETY: an index this value holds for good.
        let value = unsafe { windows_sys::Win32::System::Threading::TlsGetValue(index - 1) } as *const T;
        match value as usize {
            0 => self.make(index - 1),
            NOT_OURS => None,
            _ => Some(value),
        }
    }

    /// The first ask, on any thread: the index (or none).
    #[cfg(windows)]
    #[cold]
    #[inline(never)]
    fn first(&'static self) -> Option<*const T> {
        use std::sync::atomic::Ordering::Relaxed;
        let made = if on() {
            // SAFETY: a plain allocation.
            match unsafe { windows_sys::Win32::System::Threading::TlsAlloc() } {
                windows_sys::Win32::System::Threading::TLS_OUT_OF_INDEXES => u32::MAX,
                index => index + 1,
            }
        } else {
            u32::MAX
        };
        match self.index.compare_exchange(0, made, Relaxed, Relaxed) {
            Ok(_) if made != u32::MAX => reserved(made - 1),
            Ok(_) => {}
            Err(_) if made != u32::MAX => {
                // Another thread asked first: its index stands, this one goes.
                // SAFETY: an index allocated just now, holding nothing.
                unsafe { windows_sys::Win32::System::Threading::TlsFree(made - 1) };
            }
            Err(_) => {}
        }
        self.here()
    }

    /// No value of this thread's yet: made and kept for good if the thread
    /// is one of ours; else noted so, and the standard library's.
    #[cfg(windows)]
    #[cold]
    #[inline(never)]
    fn make(&'static self, index: u32) -> Option<*const T> {
        use windows_sys::Win32::System::Threading::TlsSetValue;
        if !adopted() {
            // SAFETY: an index this value holds; the mark is not a pointer
            // anything reads through.
            unsafe { TlsSetValue(index, NOT_OURS as *const core::ffi::c_void) };
            return None;
        }
        // Never dropped: the thread lives as long as the program.
        let value: *const T = Box::into_raw(Box::new((self.init)()));
        // SAFETY: an index this value holds, set on this thread.
        unsafe { TlsSetValue(index, value.cast()) };
        Some(value)
    }
}

impl<T: Copy + 'static> FastLocal<std::cell::Cell<T>> {
    /// As [`std::thread::LocalKey::get`].
    #[inline]
    pub(crate) fn get(&'static self) -> T {
        self.with(std::cell::Cell::get)
    }
}

impl<T: 'static> FastLocal<std::cell::Cell<T>> {
    /// As [`std::thread::LocalKey::set`].
    #[inline]
    pub(crate) fn set(&'static self, value: T) {
        self.with(|cell| cell.set(value));
    }

    /// As [`std::thread::LocalKey::replace`].
    #[inline]
    pub(crate) fn replace(&'static self, value: T) -> T {
        self.with(|cell| cell.replace(value))
    }

    /// As [`std::thread::LocalKey::take`].
    #[inline]
    pub(crate) fn take(&'static self) -> T
    where
        T: Default,
    {
        self.with(std::cell::Cell::take)
    }
}

impl<T: 'static> FastLocal<std::cell::RefCell<T>> {
    /// As [`std::thread::LocalKey::with_borrow`].
    #[inline]
    pub(crate) fn with_borrow<R>(&'static self, f: impl FnOnce(&T) -> R) -> R {
        self.with(|cell| f(&cell.borrow()))
    }

    /// As [`std::thread::LocalKey::with_borrow_mut`].
    #[inline]
    pub(crate) fn with_borrow_mut<R>(&'static self, f: impl FnOnce(&mut T) -> R) -> R {
        self.with(|cell| f(&mut cell.borrow_mut()))
    }
}

/// What a value's slot holds on a thread that is not one of ours.
#[cfg(windows)]
const NOT_OURS: usize = 1;

/// Whether this is on (`VACA_FAST_LOCAL=0`: off), read once.
pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VACA_FAST_LOCAL").is_none_or(|v| v != "0"))
}

/// The thread-local index of the mark of the threads of ours ([`adopt`]),
/// plus one (`u32::MAX`: none).
#[cfg(windows)]
static OURS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(windows)]
fn ours_index() -> Option<u32> {
    use std::sync::atomic::Ordering::Relaxed;
    let index = match OURS.load(Relaxed) {
        0 => {
            // SAFETY: a plain allocation.
            let made = match unsafe { windows_sys::Win32::System::Threading::TlsAlloc() } {
                windows_sys::Win32::System::Threading::TLS_OUT_OF_INDEXES => u32::MAX,
                index => index + 1,
            };
            match OURS.compare_exchange(0, made, Relaxed, Relaxed) {
                Ok(_) => {
                    if made != u32::MAX {
                        reserved(made - 1);
                    }
                    made
                }
                Err(first) => {
                    if made != u32::MAX {
                        // SAFETY: an index allocated just now, holding nothing.
                        unsafe { windows_sys::Win32::System::Threading::TlsFree(made - 1) };
                    }
                    first
                }
            }
        }
        index => index,
    };
    (index != u32::MAX).then(|| index - 1)
}

/// Whether this thread is one of ours ([`adopt`]).
#[cfg(windows)]
fn adopted() -> bool {
    // SAFETY: an index the mark holds for good.
    ours_index().is_some_and(|index| !unsafe { windows_sys::Win32::System::Threading::TlsGetValue(index) }.is_null())
}

/// Marks this thread as one of ours that lives as long as the program: its
/// [`FastLocal`] values are found with one `TlsGetValue` and never dropped.
/// Call it first thing on the thread, before it reads any such value (one
/// read before stays the standard library's on this thread).
pub(crate) fn adopt() {
    #[cfg(windows)]
    if on()
        && let Some(index) = ours_index()
    {
        // SAFETY: an index the mark holds, set on this thread.
        unsafe { windows_sys::Win32::System::Threading::TlsSetValue(index, NOT_OURS as *const core::ffi::c_void) };
        let name = std::thread::current().name().unwrap_or("?").to_owned();
        ADOPTED.lock().unwrap_or_else(|e| e.into_inner()).push(name);
    }
}

/// The TLS indices this module holds (the values' and the mark's) and the
/// highest of them, for the log ([`line`]).
#[cfg(windows)]
static RESERVED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(windows)]
static HIGHEST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A TLS index kept for good by this module.
#[cfg(windows)]
fn reserved(index: u32) {
    use std::sync::atomic::Ordering::Relaxed;
    RESERVED.fetch_add(1, Relaxed);
    HIGHEST.fetch_max(index, Relaxed);
}

/// The names of the threads that said they are ours ([`adopt`]), for the log.
static ADOPTED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// For the line of the threads of ours (once a second, `crate::list::thin`):
/// the TLS indices held and the threads adopted, when either changed since it
/// was last said (so at the first second, and again when a pool's threads
/// begin later). Past index 63 a value is read from the thread's expansion
/// slots, one load more ([`tls_probe`] measures it at the start).
pub(crate) fn line() {
    use std::sync::atomic::Ordering::Relaxed;
    #[cfg(windows)]
    let (reserved, highest) = (RESERVED.load(Relaxed), HIGHEST.load(Relaxed));
    #[cfg(not(windows))]
    let (reserved, highest) = (0u32, 0u32);
    let adopted = ADOPTED.lock().unwrap_or_else(|e| e.into_inner());
    static SAID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);
    let now = (u64::from(reserved) << 32) | adopted.len() as u64;
    if SAID.swap(now, Relaxed) == now {
        return;
    }
    // "vaca-list x8, vaca-relay, ...": names by what they begin with.
    let mut kinds: Vec<(&str, usize)> = Vec::new();
    for name in adopted.iter() {
        let kind = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('-');
        match kinds.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += 1,
            None => kinds.push((kind, 1)),
        }
    }
    let threads: Vec<String> =
        kinds.iter().map(|&(k, n)| if n == 1 { k.to_owned() } else { format!("{k} x{n}") }).collect();
    tracing::info!(
        on = on(),
        indices = reserved,
        highest,
        adopted = adopted.len(),
        "thread-local values of the threads of ours found with one TlsGetValue (VACA_FAST_LOCAL): TLS indices held \
         (past 63, in the threads' expansion slots) and threads adopted: [{}]",
        threads.join(", ")
    );
}

/// What one `TlsGetValue` costs on this machine, measured once at the start
/// on the calling thread: at index 1 (in the TEB's 64 slots) and at the first
/// index free now, where the values' indices go (past 63: the thread's
/// expansion slots, one load more). That index and the nanoseconds of each;
/// `None` with no index free.
pub(crate) fn tls_probe() -> Option<(u32, f64, f64)> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{TLS_OUT_OF_INDEXES, TlsAlloc, TlsFree, TlsGetValue, TlsSetValue};
        let time = |index: u32| {
            const N: u32 = 1 << 18;
            let begun = std::time::Instant::now();
            let mut sum = 0usize;
            for _ in 0..N {
                // SAFETY: a read of this thread's slot `index`, nothing more.
                sum = sum.wrapping_add(unsafe { TlsGetValue(std::hint::black_box(index)) } as usize);
            }
            std::hint::black_box(sum);
            begun.elapsed().as_nanos() as f64 / f64::from(N)
        };
        // SAFETY: an index of our own for the time of this call; set on this
        // thread (so its expansion slots exist past 63) and freed after.
        unsafe {
            let probe = TlsAlloc();
            if probe == TLS_OUT_OF_INDEXES {
                return None;
            }
            TlsSetValue(probe, NOT_OURS as *const core::ffi::c_void);
            let low = time(1);
            let high = time(probe);
            TlsSetValue(probe, std::ptr::null());
            TlsFree(probe);
            Some((probe, low, high))
        }
    }
    #[cfg(not(windows))]
    None
}

/// `thread_local!` for values read very often on the threads of ours
/// ([`FastLocal`]): the same declarations, the same calls (`with`,
/// `try_with`; of a `Cell`, `get`, `set`, `replace`, `take`; of a `RefCell`,
/// `with_borrow`, `with_borrow_mut`).
#[macro_export]
#[doc(hidden)]
macro_rules! fast_local {
    () => {};
    ($(#[$attr:meta])* $vis:vis static $name:ident: $t:ty = const { $init:expr }; $($rest:tt)*) => {
        $(#[$attr])* $vis static $name: $crate::fast_local::FastLocal<$t> = {
            ::std::thread_local! { static STD: $t = const { $init }; }
            $crate::fast_local::FastLocal::new(&STD, || $init)
        };
        $crate::fast_local!($($rest)*);
    };
    ($(#[$attr:meta])* $vis:vis static $name:ident: $t:ty = const { $init:expr }) => {
        $crate::fast_local!($(#[$attr])* $vis static $name: $t = const { $init };);
    };
    ($(#[$attr:meta])* $vis:vis static $name:ident: $t:ty = $init:expr; $($rest:tt)*) => {
        $(#[$attr])* $vis static $name: $crate::fast_local::FastLocal<$t> = {
            ::std::thread_local! { static STD: $t = $init; }
            $crate::fast_local::FastLocal::new(&STD, || $init)
        };
        $crate::fast_local!($($rest)*);
    };
    ($(#[$attr:meta])* $vis:vis static $name:ident: $t:ty = $init:expr) => {
        $crate::fast_local!($(#[$attr])* $vis static $name: $t = $init;);
    };
}
