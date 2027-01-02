//! The game's clock on a PC with few frames a second.
//!
//! The engine counts no more than 1/15 s for a frame. The console never gets there; a PC that needs longer sees its world slowed down: at 10 frames a
//! second cars, people and shots go at two thirds of their speed. Here a frame counts for up to 1/10 s. One of 1/15 s or less is counted as before.
//!
//! Two functions of the engine's have that limit, from a number that 60 other places use for something else. So the number stays, and the two read
//! another one that is in the program already.
use darner_loader::callhook::patch_bytes;

/// The instructions that fetch the limit (`vmovss xmm3/xmm0, [rip + ...]`): the one for every clock, and the one for the clock without pauses.
const FETCHED: [(usize, [u8; 8]); 2] =
    [(0x0222_6045, [0xc5, 0xfa, 0x10, 0x1d, 0x73, 0x3e, 0xf3, 0x03]), (0x0222_6833, [0xc5, 0xfa, 0x10, 0x05, 0x85, 0x36, 0xf3, 0x03])];
/// Where the engine keeps 0.1.
const TENTH: usize = 0x05fc_7020;

/// The same instruction, with the other number.
fn fetches(at: usize, mut code: [u8; 8], number: usize) -> [u8; 8] {
    code[4..].copy_from_slice(&((number as i64 - (at + 8) as i64) as i32).to_le_bytes());
    code
}

/// Leaves the engine as it is where something is not as expected.
///
/// # Safety
/// The program of this build is mapped at `base` and nothing of it runs yet.
pub(super) unsafe fn install(base: usize) {
    // SAFETY: by contract; a number in the program's constants.
    let there = unsafe { ((base + TENTH) as *const f32).read() };
    if there != 0.1 {
        tracing::warn!("the game's clock: there is {there} where 0.1 should be; frames count for 1/15 s at the most");
        return;
    }
    for (at, code) in FETCHED {
        // SAFETY: by contract.
        if let Err(why) = unsafe { patch_bytes(base + at, &code, &fetches(at, code, TENTH)) } {
            tracing::warn!("the game's clock: {why:#}");
            return;
        }
    }
    tracing::info!("the game's clock: a frame counts for up to 1/10 s, for the engine's 1/15");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_fetch_the_engines_limit_now_and_the_tenth_afterwards() {
        let number = |at: usize, code: [u8; 8]| (at + 8).wrapping_add_signed(i32::from_le_bytes(code[4..].try_into().unwrap()) as isize);
        for (at, code) in FETCHED {
            assert_eq!(number(at, code), 0x0615_9ec0);
            let new = fetches(at, code, TENTH);
            assert_eq!((number(at, new), &new[..4]), (TENTH, &code[..4]));
        }
    }
}
