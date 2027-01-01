//! Which library an address of the program is in. Asked of the system in quiet times and written down: in a
//! crash the system may wait for a lock that nobody gives back any more.

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::time::Duration;

use aim_rt::thread::{Role, prioritize};

use super::line::Line;

pub struct Library {
    from: usize,
    to: usize,
    /// Without its folder.
    name: String,
}

static LIST: AtomicPtr<Vec<Library>> = AtomicPtr::new(std::ptr::null_mut());
static LISTS: AtomicU32 = AtomicU32::new(0);
/// A list that is replaced is never given back: some ten thousand bytes each.
const MOST: u32 = 50;
/// A graphics driver loads more when it first needs them, and what lies over other games comes by itself.
const AGAIN: Duration = Duration::from_secs(20);

/// Call when there may be new ones.
pub fn look() {
    let now = all();
    let same = |old: &[Library]| old.len() == now.len() && old.iter().zip(&now).all(|(a, b)| a.from == b.from);
    if !same(list()) && LISTS.fetch_add(1, Ordering::Relaxed) < MOST {
        // The one before stays where it is, for a crash may be reading it.
        LIST.store(Box::into_raw(Box::new(now)), Ordering::Release);
    }
}

/// Now, and from time to time.
pub fn watch() {
    look();
    let thread = std::thread::Builder::new().name("libraries".into());
    let _ = thread.spawn(|| {
        prioritize(Role::Aside);
        loop {
            std::thread::sleep(AGAIN);
            look();
        }
    });
}

fn list() -> &'static [Library] {
    // SAFETY: null, or a list that was leaked and changes no more.
    unsafe { LIST.load(Ordering::Acquire).as_ref() }.map_or(&[], Vec::as_slice)
}

fn library(at: *mut c_void) -> Option<&'static Library> {
    list().iter().find(|l| (l.from..l.to).contains(&(at as usize)))
}

#[cfg(unix)]
pub fn name(at: *mut c_void) -> &'static [u8] {
    library(at).map_or(b"", |library| library.name.as_bytes())
}

/// `libvulkan_radeon.so+0x1a2b`: the same for everybody with the same version of it.
pub fn place(line: &mut Line, at: *mut c_void) -> &mut Line {
    match library(at) {
        Some(library) => {
            line.put(library.name.as_bytes()).put(b"+0x").number((at as usize - library.from) as u64, 16, 1)
        }
        None => line.put(b"0x").number(at as u64, 16, 1),
    }
}

fn library_of(path: &str, from: usize, to: usize) -> Library {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    Library { from, to, name: name.into() }
}

#[cfg(target_os = "linux")]
fn all() -> Vec<Library> {
    unsafe extern "C" fn each(info: *mut libc::dl_phdr_info, _: usize, all: *mut c_void) -> libc::c_int {
        // SAFETY: the system's record, valid during the call, and the list that was given along.
        let (info, all) = unsafe { (&*info, &mut *all.cast::<Vec<Library>>()) };
        if info.dlpi_phdr.is_null() {
            return 0;
        }
        // SAFETY: as many parts as it says.
        let parts = unsafe { std::slice::from_raw_parts(info.dlpi_phdr, info.dlpi_phnum.into()) };
        let loaded = || parts.iter().filter(|part| part.p_type == libc::PT_LOAD);
        let from = loaded().map(|part| part.p_vaddr as usize).min().unwrap_or_default();
        let to = loaded().map(|part| (part.p_vaddr + part.p_memsz) as usize).max().unwrap_or_default();
        // SAFETY: null, or a text that ends in a zero.
        let path = (!info.dlpi_name.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(info.dlpi_name) });
        let path = path.unwrap_or_default().to_string_lossy();
        // The program itself is the one without a name, and comes first.
        let own = || std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
        let path = if path.is_empty() && all.is_empty() { own() } else { path.into_owned() };
        let base = info.dlpi_addr as usize;
        all.push(library_of(&path, base + (from & !0xfff), base + to));
        0
    }
    let mut all: Vec<Library> = Vec::new();
    // SAFETY: the function has the right type, and the list outlives the call.
    unsafe { libc::dl_iterate_phdr(Some(each), (&raw mut all).cast()) };
    all
}

#[cfg(target_os = "macos")]
#[allow(deprecated)] // libc would rather have another crate do it.
fn all() -> Vec<Library> {
    // SAFETY: one that goes while we count leaves null, or a header that is still there: the system keeps them.
    let image = |i| unsafe {
        let (header, path) = (libc::_dyld_get_image_header(i), libc::_dyld_get_image_name(i));
        if header.is_null() || path.is_null() {
            return None;
        }
        let mut at = header.cast::<u8>().add(size_of::<libc::mach_header_64>());
        for _ in 0..(*header).ncmds {
            let command = at.cast::<libc::load_command>().read_unaligned();
            if command.cmd == libc::LC_SEGMENT_64 {
                let segment = at.cast::<libc::segment_command_64>().read_unaligned();
                if segment.segname.iter().take(7).map(|letter| *letter as u8).eq(*b"__TEXT\0") {
                    let path = std::ffi::CStr::from_ptr(path).to_string_lossy();
                    return Some(library_of(&path, header as usize, header as usize + segment.vmsize as usize));
                }
            }
            at = at.add(command.cmdsize as usize);
        }
        None
    };
    // SAFETY: a plain call.
    (0..unsafe { libc::_dyld_image_count() }).filter_map(image).collect()
}

#[cfg(windows)]
fn all() -> Vec<Library> {
    use windows_sys::Win32::Foundation::{HANDLE, HMODULE};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    #[repr(C)]
    struct About {
        base: *mut c_void,
        size: u32,
        entry: *mut c_void,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn K32EnumProcessModules(process: HANDLE, all: *mut HMODULE, room: u32, needs: *mut u32) -> i32;
        fn K32GetModuleInformation(process: HANDLE, module: HMODULE, about: *mut About, size: u32) -> i32;
        fn K32GetModuleBaseNameW(process: HANDLE, module: HMODULE, name: *mut u16, room: u32) -> u32;
    }
    let mut modules = vec![std::ptr::null_mut(); 1024];
    let mut needs = 0;
    // SAFETY: the number of ourselves, and buffers as long as said.
    let (process, done) = unsafe {
        let (process, room) = (GetCurrentProcess(), size_of_val(&modules[..]) as u32);
        (process, K32EnumProcessModules(process, modules.as_mut_ptr(), room, &mut needs))
    };
    modules.truncate(if done == 0 { 0 } else { needs as usize / size_of::<HMODULE>() });
    let each = |module: HMODULE| {
        let mut about = About { base: std::ptr::null_mut(), size: 0, entry: std::ptr::null_mut() };
        let mut name = [0u16; 256];
        // SAFETY: as above. One that has gone meanwhile is refused.
        let long = unsafe {
            if K32GetModuleInformation(process, module, &mut about, size_of::<About>() as u32) == 0 {
                return None;
            }
            K32GetModuleBaseNameW(process, module, name.as_mut_ptr(), name.len() as u32)
        };
        let (from, name) = (about.base as usize, String::from_utf16_lossy(&name[..long as usize]));
        Some(library_of(&name, from, from + about.size as usize))
    };
    modules.into_iter().filter_map(each).collect()
}

#[test]
fn a_place_is_named_by_its_library() {
    look();
    let at = |at: *mut c_void| String::from_utf8(place(&mut Line::new(), at).get().to_vec()).expect("text");
    let here = at(library_of as fn(&str, usize, usize) -> Library as *mut c_void);
    let own = std::env::current_exe().expect("a program").file_name().expect("with a name").to_owned();
    assert!(here.starts_with(&format!("{}+0x", own.display())), "{here}");
    assert_eq!(at(16 as *mut c_void), "0x10");
    // Nothing new, so nothing is kept a second time. Other tests may bring in something new meanwhile.
    let stays = |_| {
        let before = list().as_ptr();
        look();
        list().as_ptr() == before
    };
    assert!((0..20).any(stays));
}
