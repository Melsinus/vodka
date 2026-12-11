//! The game's longest step of game time (Melsinus fork). The title takes
//! `min(real time, 1/15 s)` as each frame's step (+0x2226040 loads the
//! 1/15 from +0x6159ec0 with `vmovss xmm3, [rip+disp32]` at +0x2226045),
//! so under 15 frames a second the game runs in slow motion. The load is
//! aimed at another constant of the same read-only data (1/12, 0.1, 0.125
//! or 0.2 s), so game time keeps to the wall clock down to that frame time.
//! `LARP_MAX_STEP_MS` = 83, 100 (default), 125 or 200; `off` or 0 leaves it.

const SITE: usize = 0x2226045;
const OLD: [u8; 8] = [0xc5, 0xfa, 0x10, 0x1d, 0x73, 0x3e, 0xf3, 0x03];
const STEPS: [(u32, usize, u32); 4] = [
    (83, 0x615a234, 0x3daa_aaab),
    (100, 0x6159dfc, 0x3dcc_cccd),
    (125, 0x615a6b8, 0x3e00_0000),
    (200, 0x6159f8c, 0x3e4c_cccd),
];

fn asked() -> Option<u32> {
    let spec = std::env::var("LARP_MAX_STEP_MS").unwrap_or_else(|_| "100".into());
    let spec = spec.trim();
    if matches!(spec, "off" | "0" | "") {
        return None;
    }
    let ms = spec.parse::<u32>().ok().filter(|ms| STEPS.iter().any(|s| s.0 == *ms));
    if ms.is_none() {
        tracing::warn!(spec, "game time: LARP_MAX_STEP_MS expects 83, 100, 125 or 200; left at 1/15 s");
    }
    ms
}

/// Aims the title's longest-step load at the asked constant, when the image
/// holds the expected bytes (game_scarlett_master.exe 1.0.2.1).
///
/// # Safety
/// The image is mapped at `base` and no title thread runs yet.
pub(crate) unsafe fn install(base: usize) {
    let Some(ms) = asked() else {
        tracing::info!("game time: the title's own longest step (1/15 s), LARP_MAX_STEP_MS off");
        return;
    };
    let Some(&(_, target, bits)) = STEPS.iter().find(|s| s.0 == ms) else { return };
    // SAFETY: inside the mapped image of this title build (its bytes are
    // compared before anything is written).
    let there = unsafe { std::slice::from_raw_parts((base + SITE) as *const u8, OLD.len()) };
    let value = unsafe { ((base + target) as *const u32).read_unaligned() };
    if there != OLD || value != bits {
        tracing::warn!(ms, "game time: not patched, the title's bytes are not the ones expected (another build?)");
        return;
    }
    let disp = (target as i64 - (SITE as i64 + 8)) as i32;
    let d = disp.to_le_bytes();
    let new = [0xc5, 0xfa, 0x10, 0x1d, d[0], d[1], d[2], d[3]];
    // SAFETY: whole instruction of the same length, before the title runs.
    match unsafe { larp_loader::patch(base + SITE, &OLD, &new) } {
        Ok(()) => tracing::info!(ms, "game time: full speed down to this frame time (the title's 1/15 s otherwise; LARP_MAX_STEP_MS)"),
        Err(e) => tracing::warn!(ms, error = ?e, "game time: not patched"),
    }
}
