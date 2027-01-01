//! How well the system's own pointer follows the mouse, report by report: whether `GetCursorPos`, asked
//! as a raw report comes in, has that report in it already, and what asking costs. A 2D board is played
//! with that pointer.
//!
//!     cargo run --release -p aim-input --example pointer -- 20 mouse.txt
//!
//! Then move the mouse for so many seconds, in circles and quickly to and fro, away from the edges of
//! the screen. It takes nothing: every other program has the mouse as before. It keeps only what it
//! prints at the end, in the file too when one is named. `tools/trial/Measure mouse.cmd` is this
//! with a double click.

#[cfg(windows)]
fn main() {
    let mut said = std::env::args().skip(1);
    let seconds = said.next().and_then(|s| s.parse().ok()).unwrap_or(20);
    let found = windows::measure(seconds);
    println!("{found}");
    if let Some(file) = said.next() {
        match std::fs::write(&file, format!("{found}\n")) {
            Ok(()) => println!("Done. It is in {file}, and this window can be closed."),
            Err(e) => eprintln!("{file} could not be written: {e}"),
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("only Windows has this question");
}

/// One raw report and the pointer when it was read.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Seen {
    /// Nanoseconds.
    at: u64,
    moved: [i32; 2],
    pointer: [i32; 2],
    /// Nanoseconds it took to ask.
    cost: u64,
}

/// How like the movement of the reports is to that of the pointer `late` reports later, from -1 to 1.
/// Less than 0 is earlier: the pointer had it before the report was read, as when reports pile up.
#[cfg_attr(not(windows), allow(dead_code))]
fn likeness(all: &[Seen], late: isize) -> f64 {
    let (mut both, mut mouse, mut pointer) = (0.0, 0.0, 0.0);
    for (n, seen) in all.iter().enumerate() {
        let Some(to) = n
            .checked_add_signed(late)
            .filter(|to| (1..all.len()).contains(to))
        else {
            continue;
        };
        for axis in 0..2 {
            let moved = f64::from(seen.moved[axis]);
            let went = f64::from(all[to].pointer[axis] - all[to - 1].pointer[axis]);
            both += moved * went;
            mouse += moved * moved;
            pointer += went * went;
        }
    }
    if mouse * pointer > 0.0 {
        both / (mouse * pointer).sqrt()
    } else {
        0.0
    }
}

/// The value so far through the sorted list.
#[cfg_attr(not(windows), allow(dead_code))]
fn part(mut all: Vec<u64>, part: f64) -> u64 {
    all.sort_unstable();
    all.get(((all.len().max(1) - 1) as f64 * part) as usize)
        .copied()
        .unwrap_or(0)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn report(all: &[Seen], [speed, precise]: [i32; 2]) -> String {
    if all.len() < 1000 {
        return format!("only {} reports: the mouse has to move all the time", all.len());
    }
    let gaps: Vec<u64> = all.windows(2).map(|w| w[1].at - w[0].at).collect();
    // Of a hand that rests there are none for a while.
    let gap = part(
        gaps.iter()
            .copied()
            .filter(|gap| *gap < 20_000_000)
            .collect(),
        0.5,
    )
    .max(1);
    let mut said = vec![
        format!(
            "{} reports, one every {:.0} us ({:.0} Hz)",
            all.len(),
            gap as f64 / 1e3,
            1e9 / gap as f64
        ),
        format!(
            "pointer speed {speed} of 20 (10 is one for one), precision {}",
            if precise != 0 { "on" } else { "off" }
        ),
    ];
    let cost: Vec<u64> = all.iter().map(|s| s.cost).collect();
    let [half, most] = [0.5, 0.99].map(|p| part(cost.clone(), p) as f64 / 1e3);
    said.push(format!(
        "asking takes {half:.1} us, 1 in 100 more than {most:.1} us"
    ));
    said.extend((-4..=4).map(|late| {
        format!(
            "pointer {late:+} reports: {:.4}",
            likeness(all, late)
        )
    }));
    said.join("\n")
}

#[cfg(windows)]
mod windows {
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};

    use aim_rt::clock::now_ns;
    use aim_rt::thread::{Role, prioritize};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::{
        GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
        RIDEV_INPUTSINK, RIM_TYPEMOUSE, RegisterRawInputDevices,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW, HWND_MESSAGE,
        MSG, RegisterClassW, SPI_GETMOUSE, SPI_GETMOUSESPEED, SetTimer, SystemParametersInfoW,
        WM_INPUT, WNDCLASSW,
    };

    use super::{Seen, report};

    pub fn measure(seconds: u64) -> String {
        prioritize(Role::Input);
        println!("Move the mouse for {seconds} seconds: circles, and quickly to and fro.");
        println!("Stay away from the edges of the screen.");
        let end = now_ns() + seconds * 1_000_000_000;
        let mut all: Vec<Seen> = Vec::with_capacity(seconds as usize * 8_500);
        // SAFETY: every pointer is to a live local or null where that is allowed, and the window stays
        // until the program ends.
        unsafe {
            let class: Vec<u16> = "aimperion-pointer\0".encode_utf16().collect();
            let here = GetModuleHandleW(null());
            let of = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: here,
                lpszClassName: class.as_ptr(),
                ..zeroed()
            };
            RegisterClassW(&of);
            let window = CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                here,
                null(),
            );
            let mouse = RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: 2,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: window,
            };
            if RegisterRawInputDevices(&mouse, 1, size_of::<RAWINPUTDEVICE>() as u32) == 0 {
                return format!("no raw mouse: {}", std::io::Error::last_os_error());
            }
            // So that a mouse that rests ends it too.
            SetTimer(window, 1, 250, None);
            let mut message: MSG = zeroed();
            while now_ns() < end && GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                if message.message == WM_INPUT {
                    all.extend(read(message.lParam as HRAWINPUT));
                }
                DispatchMessageW(&message);
            }
        }
        report(&all, settings())
    }

    /// # Safety
    /// `input` came with a `WM_INPUT` that was not dispatched yet.
    unsafe fn read(input: HRAWINPUT) -> Option<Seen> {
        let (at, mut size) = (now_ns(), size_of::<RAWINPUT>() as u32);
        // SAFETY: the buffer is as large as `size` says; the caller has the rest.
        let (raw, there) = unsafe {
            let mut raw: RAWINPUT = zeroed();
            let head = size_of::<RAWINPUTHEADER>() as u32;
            let got = GetRawInputData(input, RID_INPUT, (&raw mut raw).cast(), &mut size, head);
            (raw, got != u32::MAX && raw.header.dwType == RIM_TYPEMOUSE)
        };
        // SAFETY: it is a mouse's.
        let mouse = unsafe { raw.data.mouse };
        let moved = [mouse.lLastX, mouse.lLastY];
        if !there || mouse.usFlags & 1 != 0 || moved == [0, 0] {
            return None;
        }
        let (before, mut to) = (now_ns(), unsafe { zeroed() });
        // SAFETY: a live local.
        unsafe { GetCursorPos(&mut to) };
        Some(Seen {
            at,
            moved,
            pointer: [to.x, to.y],
            cost: now_ns() - before,
        })
    }

    /// The pointer's speed, and whether it is quicker for a quick hand.
    fn settings() -> [i32; 2] {
        let (mut speed, mut mouse) = (0_i32, [0_i32; 3]);
        // SAFETY: each is as large as its question asks.
        unsafe {
            SystemParametersInfoW(SPI_GETMOUSESPEED, 0, (&raw mut speed).cast(), 0);
            SystemParametersInfoW(SPI_GETMOUSE, 0, mouse.as_mut_ptr().cast(), 0);
        }
        [speed, mouse[2]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mouse that goes to and fro, and a pointer that has each report `late` reports after it.
    fn hand(late: isize) -> Vec<Seen> {
        let step = |n: isize| [(n * 7919 % 23 - 11) as i32, (n * 104_729 % 19 - 9) as i32];
        let mut pointer = [0, 0];
        let seen = |n: isize| {
            let went = step((n - late).max(0));
            pointer = [pointer[0] + went[0], pointer[1] + went[1]];
            Seen {
                at: n as u64 * 125_000,
                moved: step(n),
                pointer,
                cost: 300,
            }
        };
        (0..4000).map(seen).collect()
    }

    #[test]
    fn the_delay_of_the_pointer_is_found() {
        for late in -4..=4 {
            let all = hand(late);
            let best = (-4..=4).max_by(|a, b| likeness(&all, *a).total_cmp(&likeness(&all, *b)));
            assert_eq!(best, Some(late));
            assert!(likeness(&all, late) > 0.99);
        }
        assert!(report(&hand(0), [10, 0]).contains("pointer +0 reports: 1.0000"));
        assert!(report(&hand(0)[..99], [10, 0]).starts_with("only 99"));
    }
}
