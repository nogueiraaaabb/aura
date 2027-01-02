//! Two places where the engine's threads take a line of memory from each other for nothing.
//!
//! The ring its workers take their jobs from: a worker that lost the race for a job, or came before the job was written down, tries again at once, and
//! each try takes the line away from the one who would finish. Now it waits for a moment first.
//!
//! The marks of what is in use among the streamed things: each is set with a locked instruction although nearly all are set already. Now it looks first,
//! and only sets one that is not.
//!
//! From **PengVIn** (`crates/pengvin-game/src/{spin_fixes,tupdate}.rs`, GPL-3.0-or-later; the first is from larp-more-better's `spin_fixes`).

const POP_AT: usize = 0x04D9_DA60;
/// The whole function and what is empty behind it.
#[rustfmt::skip]
const POP: [u8; 80] = [
    0x8B, 0x41, 0x04, 0x41, 0x89, 0xC0, 0x89, 0xC2, 0x41, 0x81, 0xE0, 0xFF, 0x07, 0x00, 0x00, 0x8D,
    0x42, 0x01, 0x46, 0x8B, 0x4C, 0x81, 0x08, 0x41, 0x39, 0xC1, 0x75, 0x20, 0x89, 0xD0, 0xF0, 0x44,
    0x0F, 0xB1, 0x49, 0x04, 0x39, 0xC2, 0x75, 0xDB, 0x4A, 0x8B, 0x84, 0xC1, 0x08, 0x20, 0x00, 0x00,
    0x81, 0xC2, 0x00, 0x08, 0x00, 0x00, 0x42, 0x89, 0x54, 0x81, 0x08, 0xC3, 0x79, 0xC2, 0x31, 0xC0,
    0xC3, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC,
];
/// Both ways back go through a `pause`.
#[rustfmt::skip]
const POP_WAITS: [u8; 80] = [
    0x8B, 0x41, 0x04, 0x41, 0x89, 0xC0, 0x89, 0xC2, 0x41, 0x81, 0xE0, 0xFF, 0x07, 0x00, 0x00, 0x8D,
    0x42, 0x01, 0x46, 0x8B, 0x4C, 0x81, 0x08, 0x41, 0x39, 0xC1, 0x75, 0x20, 0x89, 0xD0, 0xF0, 0x44,
    0x0F, 0xB1, 0x49, 0x04, 0x39, 0xC2, 0x75, 0x1A, 0x4A, 0x8B, 0x84, 0xC1, 0x08, 0x20, 0x00, 0x00,
    0x81, 0xC2, 0x00, 0x08, 0x00, 0x00, 0x42, 0x89, 0x54, 0x81, 0x08, 0xC3, 0x78, 0x08, 0xF3, 0x90,
    0xEB, 0xBE, 0xF3, 0x90, 0xEB, 0xBD, 0x31, 0xC0, 0xC3, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC,
];

const MARK_AT: usize = 0x04D9_EDF0;
#[rustfmt::skip]
const MARK: [u8; 96] = [
    0x81, 0xE2, 0xFF, 0xFF, 0xFF, 0x0F, 0x81, 0xFA, 0xFF, 0xFF, 0xFF, 0x0F, 0x74, 0x3C, 0x89, 0xD0,
    0x48, 0x69, 0xC0, 0xCD, 0x49, 0x49, 0x10, 0x49, 0x89, 0xC0, 0x48, 0xC1, 0xE8, 0x2A, 0x49, 0xC1,
    0xE8, 0x25, 0x45, 0x69, 0xC8, 0xF7, 0x01, 0x00, 0x00, 0x44, 0x29, 0xCA, 0x41, 0xB9, 0x01, 0x00,
    0x00, 0x00, 0x48, 0x8D, 0x14, 0x92, 0xC4, 0x42, 0x39, 0xF7, 0xC1, 0x48, 0xC1, 0xE2, 0x05, 0x48,
    0x8B, 0x4C, 0x11, 0x58, 0xF0, 0x44, 0x09, 0x04, 0x81, 0xC3, 0x48, 0x8B, 0x81, 0x78, 0x76, 0x00,
    0x00, 0xF0, 0x81, 0x88, 0x48, 0x49, 0x10, 0x00, 0x00, 0x40, 0x00, 0x00, 0xC3, 0xCC, 0xCC, 0xCC,
];
/// `xor r9d, r9d; bts r9d, r8d` makes the mark, and `test [rcx+rax*4], r9d; jne` leaves one that is set alone.
#[rustfmt::skip]
const MARK_LOOKS: [u8; 96] = [
    0x81, 0xE2, 0xFF, 0xFF, 0xFF, 0x0F, 0x81, 0xFA, 0xFF, 0xFF, 0xFF, 0x0F, 0x74, 0x3E, 0x89, 0xD0,
    0x48, 0x69, 0xC0, 0xCD, 0x49, 0x49, 0x10, 0x49, 0x89, 0xC0, 0x48, 0xC1, 0xE8, 0x2A, 0x49, 0xC1,
    0xE8, 0x25, 0x45, 0x69, 0xC8, 0xF7, 0x01, 0x00, 0x00, 0x44, 0x29, 0xCA, 0x45, 0x31, 0xC9, 0x45,
    0x0F, 0xAB, 0xC1, 0x48, 0x8D, 0x14, 0x92, 0x48, 0xC1, 0xE2, 0x05, 0x48, 0x8B, 0x4C, 0x11, 0x58,
    0x44, 0x85, 0x0C, 0x81, 0x75, 0x05, 0xF0, 0x44, 0x09, 0x0C, 0x81, 0xC3, 0x48, 0x8B, 0x81, 0x78,
    0x76, 0x00, 0x00, 0xF0, 0x81, 0x88, 0x48, 0x49, 0x10, 0x00, 0x00, 0x40, 0x00, 0x00, 0xC3, 0xCC,
];

/// # Safety
/// The program of this build is mapped at `base` and nothing of it runs yet.
pub(super) unsafe fn install(base: usize) -> Result<(), String> {
    // SAFETY: by contract; the bytes are compared.
    unsafe {
        super::mend(base, POP_AT, &POP, &POP_WAITS, "the ring the workers take jobs from")?;
        super::mend(base, MARK_AT, &MARK, &MARK_LOOKS, "the marks of what is in use")
    }
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_READWRITE, VirtualAlloc, VirtualFree, VirtualProtect};

    /// Runs `with` on the function of these bytes.
    fn runs<T>(code: &[u8], with: impl FnOnce(unsafe extern "system" fn(*mut u32, u32) -> u64) -> T) -> T {
        // SAFETY: a page of our own, written before it can be run; both functions take a place and a number and keep to the registers they may use.
        unsafe {
            let page = VirtualAlloc(std::ptr::null(), 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
            assert!(!page.is_null());
            std::ptr::copy_nonoverlapping(code.as_ptr(), page.cast::<u8>(), code.len());
            let mut old = 0;
            assert_ne!(VirtualProtect(page, 0x1000, PAGE_EXECUTE_READ, &mut old), 0);
            let done = with(std::mem::transmute::<*mut std::ffi::c_void, unsafe extern "system" fn(*mut u32, u32) -> u64>(page));
            VirtualFree(page, 0, MEM_RELEASE);
            done
        }
    }

    #[test]
    fn a_ring_gives_each_job_once() {
        /// As the engine has it: two counts, a number for each place, the jobs.
        fn ring(jobs: u32) -> Vec<u64> {
            let mut ring = vec![0u64; 0x6008 / 8];
            let words = ring.as_mut_ptr().cast::<u32>();
            for place in 0..2048u32 {
                // SAFETY: inside the ring.
                unsafe { words.add(2 + place as usize).write(if place < jobs { place + 1 } else { place }) };
            }
            (0..jobs as usize).for_each(|job| ring[0x2008 / 8 + job] = 100 + job as u64);
            ring
        }
        for code in [&super::POP, &super::POP_WAITS] {
            runs(code, |pop| {
                let mut one = ring(3);
                // SAFETY: a ring as the function wants it.
                let got: Vec<u64> = (0..5).map(|_| unsafe { pop(one.as_mut_ptr().cast(), 0) }).collect();
                assert_eq!(got, [100, 101, 102, 0, 0]);
                // Four at once get all of them, each once.
                let mut many = ring(2048);
                let at = many.as_mut_ptr() as usize;
                let mut all: Vec<u64> = std::thread::scope(|s| {
                    // SAFETY: as above, and the function is made for several threads.
                    let each: Vec<_> = (0..4).map(|_| s.spawn(move || std::iter::from_fn(|| Some(unsafe { pop(at as *mut u32, 0) }).filter(|&job| job != 0)).collect::<Vec<_>>())).collect();
                    each.into_iter().flat_map(|one| one.join().unwrap()).collect()
                });
                all.sort_unstable();
                assert_eq!(all, (100..2148).collect::<Vec<u64>>());
            });
        }
    }

    #[test]
    fn a_mark_is_set_as_before() {
        /// Number n is mark n / 503 of place n % 503, each place 160 bytes long with its marks behind an address at +0x58; the last number of all is
        /// a mark of its own behind the address of place 189.
        fn marked(code: &[u8], numbers: &[u32]) -> (Vec<Vec<u32>>, u32) {
            let mut marks = vec![vec![0u32; 4]; 503];
            marks[189] = vec![0; 0x10_4948 / 4 + 1];
            let mut places = vec![0u64; 503 * 160 / 8];
            for (i, marks) in marks.iter_mut().enumerate() {
                places[(i * 160 + 0x58) / 8] = marks.as_mut_ptr() as u64;
            }
            // SAFETY: places as the function wants them, and numbers it has marks for.
            runs(code, |mark| numbers.iter().for_each(|&n| unsafe { _ = mark(places.as_mut_ptr().cast(), n) }));
            let all = marks[189].pop().unwrap();
            (marks, all)
        }
        let numbers = [0, 1, 502, 503, 503, 1006, 503 * 31 + 7, 503 * 32 + 7, 503 * 100 + 502, 0xF000_0021, 0x0FFF_FFFF];
        let was = marked(&super::MARK, &numbers);
        assert_eq!(was, marked(&super::MARK_LOOKS, &numbers));
        assert_eq!((&was.0[0][..2], &was.0[7][..2], was.0[502][3], was.1), (&[0b111, 0][..], &[1 << 31, 1][..], 1 << 4, 0x4000));
    }
}
