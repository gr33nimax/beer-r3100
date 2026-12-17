//! Opt-in retail 1.0.2.1 title hooks discovered via headless Ghidra RE on `exp/potato-hooks`.
//!
//! Every hook in this module is **disabled by default** and enabled explicitly via
//! `LARP_BEER_*` environment variables so baseline `opt/cpu-zen2` behavior remains intact
//! until live A/B verification confirms gains and visual stability.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

/// Retail 1.0.2.1 `game_scarlett_master.exe` BLAKE3 digest.
const BUILD_RETAIL_1021: &str =
    "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// Warmup frame/invocation budget before cadence throttling engages.
const CADENCE_WARMUP: u64 = 16;

// --- RVA & retail byte constants verified directly against game_scarlett_master.exe (1.0.2.1) ---

/// `pid=78` RT BVH inner wrapper (`0x0093_CD30`) call site to `rt_bvh_core` (`0x016E_F290`).
const SITE_RT_BVH_CALL_RVA: usize = 0x0093_CD9C;
const SITE_RT_BVH_CALL_TARGET_RVA: usize = 0x016E_F290;
const SITE_RT_BVH_CALL_OLD: [u8; 5] = [0xE8, 0xEF, 0x24, 0xDB, 0x00];

/// `rt_bvh_core` (`0x016E_F290`) dynamic skin/bone update cap constants at `+0x016F_1774`.
const PATCH_RT_BVH_SKIN_CAP_RVA: usize = 0x016F_1774;
const OLD_SKIN_CAPS: [u8; 10] = [0xB9, 0x7F, 0x01, 0x00, 0x00, 0xBA, 0xFF, 0x03, 0x00, 0x00];

/// `pid=23..26` Cascade Shadows inner body (`0x0111_C550`), exact 19-byte RIP-free prologue.
const DETOUR_CASCADE_SHADOWS_RVA: usize = 0x0111_C550;
const CASCADE_ENTRY: [u8; 19] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC,
    0x18, 0x01, 0x00, 0x00,
];
const CASCADE_PHASE_BEGIN_RVA: usize = 0x0036_9A80;
const CASCADE_SCOPE_ENTER_RVA: usize = 0x0036_9E10;
const CASCADE_PREP_CONTEXT_RVA: usize = 0x0505_9A00;
const CASCADE_PHASE_END_TAIL_RVA: usize = 0x0500_4160;
const CASCADE_PARAM_OFF_A: usize = 0x49F4;
const CASCADE_PARAM_OFF_B: usize = 0x49F8;
const CASCADE_PARAM_OFF_C: usize = 0x49FC;

/// `pid=18` reflection/sky update skip check call site inside `inner_reflection_map` (`0x0107_CBC0`).
const SITE_REFL_SKIP_RVA: usize = 0x0107_CDAF;
const SITE_REFL_SKIP_TARGET_RVA: usize = 0x032B_1130;
const SITE_REFL_SKIP_OLD: [u8; 5] = [0xE8, 0x7C, 0x43, 0x23, 0x02];

static IMAGE_BASE: AtomicUsize = AtomicUsize::new(0);
static CASCADE_ORIG: AtomicUsize = AtomicUsize::new(0);

static RT_BVH_CADENCE_CFG: AtomicU32 = AtomicU32::new(1);
static RT_BVH_CALLS: AtomicU64 = AtomicU64::new(0);
static RT_BVH_FULL_CALLS: AtomicU64 = AtomicU64::new(0);
static RT_BVH_SKIPPED_CALLS: AtomicU64 = AtomicU64::new(0);

static CASCADE_SKIP_MASK_CFG: AtomicU32 = AtomicU32::new(0);
static CASCADE_SKIPPED_CALLS: AtomicU64 = AtomicU64::new(0);

static REFL_SKY_CADENCE_CFG: AtomicU32 = AtomicU32::new(1);
static REFL_CALLS: AtomicU64 = AtomicU64::new(0);
static REFL_SKIPPED_CALLS: AtomicU64 = AtomicU64::new(0);

/// Parsed opt-in configuration for Beer title-level RE hooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeerHooksConfig {
    /// `LARP_BEER_RT_BVH_CADENCE`: `1` = off, `2..=8` = full `rt_bvh_core` build every N invocations.
    pub rt_bvh_cadence: u32,
    /// `LARP_BEER_RT_BVH_SKIN_CAP`: `0` = off, `1..=1023` = cap dynamic skin bone updates per BVH pass.
    pub rt_bvh_skin_cap: u32,
    /// `LARP_BEER_SHADOW_CASCADE_MASK`: bitmask `& 0x0E` for cascades `1..=3` (`pid=24..26`); bit 0 never skipped.
    pub shadow_cascade_mask: u32,
    /// `LARP_BEER_REFL_SKY_CADENCE`: `1` = off, `2..=8` = skip cubemap/sky reflection prep on off-cadence frames.
    pub refl_sky_cadence: u32,
}

impl Default for BeerHooksConfig {
    fn default() -> Self {
        Self {
            rt_bvh_cadence: 1,
            rt_bvh_skin_cap: 0,
            shadow_cascade_mask: 0,
            refl_sky_cadence: 1,
        }
    }
}

impl BeerHooksConfig {
    /// Reads configuration from process environment variables.
    pub fn from_env() -> Self {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Parses configuration using an injected lookup function (unit-testable).
    pub fn from_lookup<F>(mut lookup: F) -> Self
    where
        F: FnMut(&str) -> Option<String>,
    {
        let rt_bvh_cadence = lookup("LARP_BEER_RT_BVH_CADENCE")
            .and_then(|v| parse_u32_auto(v.trim()))
            .unwrap_or(1)
            .clamp(1, 8);
        let rt_bvh_skin_cap = lookup("LARP_BEER_RT_BVH_SKIN_CAP")
            .and_then(|v| parse_u32_auto(v.trim()))
            .map(|v| if v == 0 { 0 } else { v.clamp(1, 1023) })
            .unwrap_or(0);
        let shadow_cascade_mask = lookup("LARP_BEER_SHADOW_CASCADE_MASK")
            .and_then(|v| parse_u32_auto(v.trim()))
            .map(sanitize_cascade_mask)
            .unwrap_or(0);
        let refl_sky_cadence = lookup("LARP_BEER_REFL_SKY_CADENCE")
            .and_then(|v| parse_u32_auto(v.trim()))
            .unwrap_or(1)
            .clamp(1, 8);
        Self {
            rt_bvh_cadence,
            rt_bvh_skin_cap,
            shadow_cascade_mask,
            refl_sky_cadence,
        }
    }

    /// Returns `true` when at least one opt-in hook is enabled.
    pub fn any_enabled(&self) -> bool {
        self.rt_bvh_cadence >= 2
            || self.rt_bvh_skin_cap >= 1
            || self.shadow_cascade_mask != 0
            || self.refl_sky_cadence >= 2
    }
}

fn parse_u32_auto(s: &str) -> Option<u32> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u32>().ok()
    }
}

/// Masks cascade skip bits so cascade `0` (`pid=23`) and bits `>= 4` can never be disabled.
#[inline]
pub const fn sanitize_cascade_mask(raw: u32) -> u32 {
    raw & 0x0E
}

/// Encodes the 10-byte `mov ecx, cap; mov edx, cap` patch over `OLD_SKIN_CAPS`.
#[inline]
pub const fn encode_skin_caps(cap: u32) -> [u8; 10] {
    let clamped = if cap < 1 {
        1
    } else if cap > 1023 {
        1023
    } else {
        cap
    };
    let [b0, b1, b2, b3] = clamped.to_le_bytes();
    [0xB9, b0, b1, b2, b3, 0xBA, b0, b1, b2, b3]
}

/// Returns `true` when an invocation after `warmup` falls off the `1/cadence` active beat.
#[inline]
pub const fn should_skip_cadence(call_idx: u64, warmup: u64, cadence: u32) -> bool {
    if cadence <= 1 || call_idx < warmup {
        return false;
    }
    ((call_idx - warmup) % (cadence as u64)) != 0
}

/// Verifies `call + 5 + disp32 == target` (all RVAs relative to module base).
#[inline]
pub const fn call_site_target(call_rva: usize, insn: &[u8; 5]) -> Option<usize> {
    if insn[0] != 0xE8 {
        return None;
    }
    let rel = i32::from_le_bytes([insn[1], insn[2], insn[3], insn[4]]);
    Some(call_rva.wrapping_add(5).wrapping_add_signed(rel as isize))
}

unsafe extern "system" fn rt_bvh_core_hook(full_update: u8) {
    let base = IMAGE_BASE.load(Ordering::Relaxed);
    // SAFETY: `base + SITE_RT_BVH_CALL_TARGET_RVA` is retail `rt_bvh_core(u8)`, mapped before title run.
    let orig: unsafe extern "system" fn(u8) =
        unsafe { std::mem::transmute(base + SITE_RT_BVH_CALL_TARGET_RVA) };

    if full_update == 0 {
        unsafe { orig(0) };
        return;
    }

    let idx = RT_BVH_CALLS.fetch_add(1, Ordering::Relaxed);
    let cadence = RT_BVH_CADENCE_CFG.load(Ordering::Relaxed);
    if should_skip_cadence(idx, CADENCE_WARMUP, cadence) {
        let skipped = RT_BVH_SKIPPED_CALLS.fetch_add(1, Ordering::Relaxed) + 1;
        if skipped == 1 || skipped % 600 == 0 {
            let full = RT_BVH_FULL_CALLS.load(Ordering::Relaxed);
            tracing::info!(
                cadence,
                full_calls = full,
                skipped_calls = skipped,
                "beer_hooks: pid=78 RT BVH cadence throttling active (invoking native full_update=0 path)"
            );
        }
        unsafe { orig(0) };
    } else {
        RT_BVH_FULL_CALLS.fetch_add(1, Ordering::Relaxed);
        unsafe { orig(full_update) };
    }
}

unsafe extern "system" fn cascade_shadows_hook(param_1: *const u8, cascade_idx: u32) {
    let mask = CASCADE_SKIP_MASK_CFG.load(Ordering::Relaxed);
    let should_skip = (1..=3).contains(&cascade_idx)
        && ((mask & (1u32 << cascade_idx)) != 0)
        && !param_1.is_null();

    if should_skip {
        let base = IMAGE_BASE.load(Ordering::Relaxed);
        // SAFETY: exact retail `1.0.2.1` helpers matching `inner_cascade_shadows` bit-0 unwind path
        // at `0x0111_C56C..0x0111_C5B9 -> 0x0111_C6B3 -> 0x0500_4160`.
        unsafe {
            let phase_begin: unsafe extern "system" fn(*const u8, u32, u8) =
                std::mem::transmute(base + CASCADE_PHASE_BEGIN_RVA);
            let scope_enter: unsafe extern "system" fn(u32) =
                std::mem::transmute(base + CASCADE_SCOPE_ENTER_RVA);
            let prep_ctx: unsafe extern "system" fn(u32, u32, u32) =
                std::mem::transmute(base + CASCADE_PREP_CONTEXT_RVA);
            let phase_end_tail: unsafe extern "system" fn() =
                std::mem::transmute(base + CASCADE_PHASE_END_TAIL_RVA);

            phase_begin(param_1, cascade_idx + 0x17, 0);
            scope_enter(0xB);
            let a = param_1.add(CASCADE_PARAM_OFF_A).cast::<u32>().read_unaligned();
            let b = param_1.add(CASCADE_PARAM_OFF_B).cast::<u32>().read_unaligned();
            let c = param_1.add(CASCADE_PARAM_OFF_C).cast::<u32>().read_unaligned();
            prep_ctx(a, b, c);
            phase_end_tail();
        }
        let skipped = CASCADE_SKIPPED_CALLS.fetch_add(1, Ordering::Relaxed) + 1;
        if skipped == 1 || skipped % 600 == 0 {
            tracing::info!(
                mask = format_args!("{mask:#x}"),
                cascade_idx,
                skipped_calls = skipped,
                "beer_hooks: shadow cascade mask skipped pid={}",
                cascade_idx + 0x17
            );
        }
        return;
    }

    let orig_addr = CASCADE_ORIG.load(Ordering::Relaxed);
    debug_assert_ne!(orig_addr, 0);
    // SAFETY: `CASCADE_ORIG` holds `larp_loader::detour` trampoline matching original signature.
    let orig: unsafe extern "system" fn(*const u8, u32) =
        unsafe { std::mem::transmute(orig_addr) };
    unsafe { orig(param_1, cascade_idx) };
}

unsafe extern "system" fn refl_skip_check_hook(flags: u8) -> u8 {
    let base = IMAGE_BASE.load(Ordering::Relaxed);
    // SAFETY: `base + SITE_REFL_SKIP_TARGET_RVA` is retail `refl_skip_check(u8) -> u8`.
    let orig: unsafe extern "system" fn(u8) -> u8 =
        unsafe { std::mem::transmute(base + SITE_REFL_SKIP_TARGET_RVA) };

    let idx = REFL_CALLS.fetch_add(1, Ordering::Relaxed);
    let cadence = REFL_SKY_CADENCE_CFG.load(Ordering::Relaxed);
    if should_skip_cadence(idx, CADENCE_WARMUP, cadence) {
        let skipped = REFL_SKIPPED_CALLS.fetch_add(1, Ordering::Relaxed) + 1;
        if skipped == 1 || skipped % 600 == 0 {
            tracing::info!(
                cadence,
                skipped_calls = skipped,
                "beer_hooks: pid=18 reflection sky/cubemap cadence throttle active"
            );
        }
        1
    } else {
        unsafe { orig(flags) }
    }
}

/// Installs opt-in Beer RE hooks for retail `1.0.2.1` before the title begins execution.
///
/// All hooks are OFF by default unless configured via `LARP_BEER_*` env vars.
pub fn install(blake3_hex: &str, base: usize) {
    let cfg = BeerHooksConfig::from_env();
    if !cfg.any_enabled() {
        tracing::debug!("beer_hooks: all LARP_BEER_* hooks are disabled (default)");
        return;
    }
    if !BUILD_RETAIL_1021.eq_ignore_ascii_case(blake3_hex) {
        tracing::warn!(
            hash = blake3_hex,
            "beer_hooks: LARP_BEER_* requested, but hooks are verified only for retail 1.0.2.1; skipping"
        );
        return;
    }

    IMAGE_BASE.store(base, Ordering::Relaxed);

    if cfg.rt_bvh_cadence >= 2 {
        RT_BVH_CADENCE_CFG.store(cfg.rt_bvh_cadence, Ordering::Relaxed);
        // SAFETY: title is not running yet; exact retail call site `0x0093_CD9C` verified.
        match unsafe {
            larp_loader::call_site(
                base + SITE_RT_BVH_CALL_RVA,
                &SITE_RT_BVH_CALL_OLD,
                rt_bvh_core_hook as *const () as usize,
            )
        } {
            Ok(()) => tracing::info!(
                cadence = cfg.rt_bvh_cadence,
                "beer_hooks: installed LARP_BEER_RT_BVH_CADENCE (pid=78)"
            ),
            Err(error) => tracing::warn!(%error, "beer_hooks: failed to install RT_BVH_CADENCE"),
        }
    }

    if cfg.rt_bvh_skin_cap >= 1 {
        let new_bytes = encode_skin_caps(cfg.rt_bvh_skin_cap);
        // SAFETY: title is not running yet; exact 10-byte `mov ecx; mov edx` site at `0x016F_1774`.
        match unsafe {
            larp_loader::patch(base + PATCH_RT_BVH_SKIN_CAP_RVA, &OLD_SKIN_CAPS, &new_bytes)
        } {
            Ok(()) => tracing::info!(
                cap = cfg.rt_bvh_skin_cap,
                "beer_hooks: patched LARP_BEER_RT_BVH_SKIN_CAP (rt_bvh_core)"
            ),
            Err(error) => tracing::warn!(%error, "beer_hooks: failed to patch RT_BVH_SKIN_CAP"),
        }
    }

    if cfg.shadow_cascade_mask != 0 {
        CASCADE_SKIP_MASK_CFG.store(cfg.shadow_cascade_mask, Ordering::Relaxed);
        // SAFETY: title is not running yet; exact 19-byte RIP-free prologue at `0x0111_C550`.
        match unsafe {
            larp_loader::detour(
                base + DETOUR_CASCADE_SHADOWS_RVA,
                &CASCADE_ENTRY,
                &[],
                cascade_shadows_hook as *const () as usize,
                &CASCADE_ORIG,
            )
        } {
            Ok(()) => tracing::info!(
                mask = format_args!("{:#x}", cfg.shadow_cascade_mask),
                "beer_hooks: installed LARP_BEER_SHADOW_CASCADE_MASK (pid=24..26)"
            ),
            Err(error) => {
                tracing::warn!(%error, "beer_hooks: failed to install SHADOW_CASCADE_MASK")
            }
        }
    }

    if cfg.refl_sky_cadence >= 2 {
        REFL_SKY_CADENCE_CFG.store(cfg.refl_sky_cadence, Ordering::Relaxed);
        // SAFETY: title is not running yet; exact retail call site `0x0107_CDAF` verified.
        match unsafe {
            larp_loader::call_site(
                base + SITE_REFL_SKIP_RVA,
                &SITE_REFL_SKIP_OLD,
                refl_skip_check_hook as *const () as usize,
            )
        } {
            Ok(()) => tracing::info!(
                cadence = cfg.refl_sky_cadence,
                "beer_hooks: installed LARP_BEER_REFL_SKY_CADENCE (pid=18)"
            ),
            Err(error) => {
                tracing::warn!(%error, "beer_hooks: failed to install REFL_SKY_CADENCE")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn retail_call_site_displacements_resolve_exact_targets() {
        assert_eq!(
            call_site_target(SITE_RT_BVH_CALL_RVA, &SITE_RT_BVH_CALL_OLD),
            Some(SITE_RT_BVH_CALL_TARGET_RVA)
        );
        assert_eq!(
            call_site_target(SITE_REFL_SKIP_RVA, &SITE_REFL_SKIP_OLD),
            Some(SITE_REFL_SKIP_TARGET_RVA)
        );
    }

    #[test]
    fn skin_cap_patch_preserves_retail_opcodes_and_clamps() {
        assert_eq!(OLD_SKIN_CAPS[0], 0xB9);
        assert_eq!(OLD_SKIN_CAPS[5], 0xBA);
        assert_eq!(
            u32::from_le_bytes(OLD_SKIN_CAPS[1..5].try_into().unwrap()),
            0x17F
        );
        assert_eq!(
            u32::from_le_bytes(OLD_SKIN_CAPS[6..10].try_into().unwrap()),
            0x3FF
        );

        let p64 = encode_skin_caps(64);
        assert_eq!(p64, [0xB9, 64, 0, 0, 0, 0xBA, 64, 0, 0, 0]);

        let pmax = encode_skin_caps(5000);
        assert_eq!(
            u32::from_le_bytes(pmax[1..5].try_into().unwrap()),
            1023
        );
        assert_eq!(
            u32::from_le_bytes(pmax[6..10].try_into().unwrap()),
            1023
        );
    }

    #[test]
    fn cascade_mask_never_disables_cascade_zero_or_invalid_bits() {
        assert_eq!(sanitize_cascade_mask(0), 0);
        assert_eq!(sanitize_cascade_mask(1), 0);
        assert_eq!(sanitize_cascade_mask(0xFF), 0x0E);
        assert_eq!(sanitize_cascade_mask(0b1000), 0b1000);
        assert_eq!(sanitize_cascade_mask(0b1101), 0b1100);
    }

    #[test]
    fn cadence_respects_warmup_and_ratio() {
        // Off
        for i in 0..40 {
            assert!(!should_skip_cadence(i, CADENCE_WARMUP, 1));
        }
        // Warmup always active
        for i in 0..CADENCE_WARMUP {
            assert!(!should_skip_cadence(i, CADENCE_WARMUP, 4));
        }
        // Post-warmup cadence=3: active at 16, 19, 22; skipped at 17, 18, 20, 21
        assert!(!should_skip_cadence(16, CADENCE_WARMUP, 3));
        assert!(should_skip_cadence(17, CADENCE_WARMUP, 3));
        assert!(should_skip_cadence(18, CADENCE_WARMUP, 3));
        assert!(!should_skip_cadence(19, CADENCE_WARMUP, 3));
        assert!(should_skip_cadence(20, CADENCE_WARMUP, 3));
        assert!(should_skip_cadence(21, CADENCE_WARMUP, 3));
        assert!(!should_skip_cadence(22, CADENCE_WARMUP, 3));
    }

    #[test]
    fn config_defaults_are_all_off_and_parses_dec_and_hex() {
        let def = BeerHooksConfig::from_lookup(|_| None);
        assert_eq!(def, BeerHooksConfig::default());
        assert!(!def.any_enabled());

        let env = HashMap::from([
            ("LARP_BEER_RT_BVH_CADENCE", "2"),
            ("LARP_BEER_RT_BVH_SKIN_CAP", "96"),
            ("LARP_BEER_SHADOW_CASCADE_MASK", "0x0F"),
            ("LARP_BEER_REFL_SKY_CADENCE", "3"),
        ]);
        let parsed = BeerHooksConfig::from_lookup(|k| env.get(k).map(|s| (*s).to_string()));
        assert_eq!(
            parsed,
            BeerHooksConfig {
                rt_bvh_cadence: 2,
                rt_bvh_skin_cap: 96,
                shadow_cascade_mask: 0x0E,
                refl_sky_cadence: 3,
            }
        );
        assert!(parsed.any_enabled());
    }
}
