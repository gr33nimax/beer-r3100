//! Opt-in retail 1.0.2.1 title hooks discovered via headless Ghidra RE on `exp/potato-hooks`.
//!
//! Every hook in this module is **disabled by default** and enabled explicitly via
//! `LARP_BEER_*` environment variables so baseline `opt/cpu-zen2` behavior remains intact
//! until live A/B verification confirms gains and visual stability.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn WaitForSingleObject(handle: *mut c_void, dw_milliseconds: u32) -> u32;
    fn GetCurrentProcess() -> *mut c_void;
    fn SetProcessPriorityBoost(h_process: *mut c_void, b_disable_priority_boost: i32) -> i32;
}

/// Retail 1.0.2.1 `game_scarlett_master.exe` BLAKE3 digest.
const BUILD_RETAIL_1021: &str =
    "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// Warmup frame/invocation budget before cadence throttling engages.
const CADENCE_WARMUP: u64 = 16;
/// Extended warmup for `pid=21` paraboloid lights so all visible initial light maps populate first.
const PARABOLOID_WARMUP: u64 = 128;
/// Tick warmup before adaptive CPU budget adjusts live population/cadences.
const ADAPTIVE_WARMUP_TICKS: u64 = 48;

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

/// `pid=21` paraboloid shadow pass call sites inside `inner_paraboloid_shadows` (`0x0065_7290`).
const SITE_PARABOLOID_CALL0_RVA: usize = 0x0065_7395;
const SITE_PARABOLOID_CALL0_OLD: [u8; 5] = [0xE8, 0x56, 0x76, 0xC5, 0x02];
const SITE_PARABOLOID_CALL1_RVA: usize = 0x0065_73B1;
const SITE_PARABOLOID_CALL1_OLD: [u8; 5] = [0xE8, 0x3A, 0x76, 0xC5, 0x02];
const SITE_PARABOLOID_TARGET_RVA: usize = 0x032A_E9F0;
const PARABOLOID_SLOT_OFF: usize = 0x14E4;

/// `sysDependencyScheduler` worker pool constructor (`0x01AD_0D60`), 15-byte RIP-free prologue.
/// Stock `.rdata` configs (`0x0618_8D28`, `0x0618_8D40`, `0x0618_8D58`) spawn 8 + 5 + 1 = 14 workers.
const DETOUR_DEP_POOL_CTOR_RVA: usize = 0x01AD_0D60;
const DEP_POOL_CTOR_ENTRY: [u8; 15] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40,
];

/// `sysDependencyScheduler` `.rdata` worker counts (pool 0 at `0x0618_8D28+4`, pool 1 at `0x0618_8D40+4`).
/// Stock pools spawn 8 + 5 + 1 + 1 = 15 workers across 14 console hardware threads.
const PATCH_DEP_POOL0_WORKERS_RVA: usize = 0x0618_8D2C;
const OLD_DEP_POOL0_WORKERS: [u8; 4] = 8u32.to_le_bytes();
const NEW_DEP_POOL0_WORKERS_4C8T: [u8; 4] = 4u32.to_le_bytes();
const PATCH_DEP_POOL1_WORKERS_RVA: usize = 0x0618_8D44;
const OLD_DEP_POOL1_WORKERS: [u8; 4] = 5u32.to_le_bytes();
const NEW_DEP_POOL1_WORKERS_4C8T: [u8; 4] = 2u32.to_le_bytes();

/// Render-tick sync semaphore poll loop inside `0x023C_F6A0`.
const SITE_SYNC_CHK_RVA: usize = 0x023C_F716;
const SITE_SYNC_CHK_TARGET_RVA: usize = 0x023C_B280;
const SITE_SYNC_CHK_OLD: [u8; 5] = [0xE8, 0x65, 0xBB, 0xFF, 0xFF];
const SITE_SYNC_WAIT_RVA: usize = 0x023C_F724;
const SITE_SYNC_WAIT_TARGET_RVA: usize = 0x0092_ECA0;
const SITE_SYNC_WAIT_OLD: [u8; 5] = [0xE8, 0x77, 0xF5, 0x55, 0xFE];
const DATA_RENDER_SYNC_SEM_RVA: usize = 0x0A21_0CF8;

/// Subrender worker (`0x043C_4140`) user-mode spin mask `and edx, 0x00FFFFFF` at `0x043C_422F`.
const PATCH_SUBRENDER_SPIN_RVA: usize = 0x043C_422F;
const OLD_SUBRENDER_SPIN: [u8; 6] = [0x81, 0xE2, 0xFF, 0xFF, 0xFF, 0x00];

/// `tree_quality` (`0x05EB_7870`) `.rdata` table for medium/high/ultra (`[0.0f32; 3]`) and live global.
const PATCH_TREE_SCREEN_TABLE_RVA: usize = 0x0620_34CC;
const OLD_TREE_SCREEN_TABLE: [u8; 12] = [0; 12];
const DATA_TREE_SCREEN_THRESH_RVA: usize = 0x0767_6558;

static IMAGE_BASE: AtomicUsize = AtomicUsize::new(0);
static CASCADE_ORIG: AtomicUsize = AtomicUsize::new(0);
static DEP_POOL_CTOR_ORIG: AtomicUsize = AtomicUsize::new(0);

static RT_BVH_CADENCE_CFG: AtomicU32 = AtomicU32::new(1);
static RT_BVH_CALLS: AtomicU64 = AtomicU64::new(0);
static RT_BVH_FULL_CALLS: AtomicU64 = AtomicU64::new(0);
static RT_BVH_SKIPPED_CALLS: AtomicU64 = AtomicU64::new(0);

static CASCADE_CADENCE_CFG: [AtomicU32; 4] = [
    AtomicU32::new(1),
    AtomicU32::new(1),
    AtomicU32::new(1),
    AtomicU32::new(1),
];
static CASCADE_CALLS: [AtomicU64; 4] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];
static CASCADE_SKIPPED_CALLS: AtomicU64 = AtomicU64::new(0);

static REFL_SKY_CADENCE_CFG: AtomicU32 = AtomicU32::new(1);
static REFL_CALLS: AtomicU64 = AtomicU64::new(0);
static REFL_SKIPPED_CALLS: AtomicU64 = AtomicU64::new(0);

static PARABOLOID_CADENCE_CFG: AtomicU32 = AtomicU32::new(1);
static PARABOLOID_CALLS: AtomicU64 = AtomicU64::new(0);
static PARABOLOID_SKIPPED_CALLS: AtomicU64 = AtomicU64::new(0);

static DEP_POOL_WORKERS_CFG: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
static PRIORITY_BOOST_ENABLED: AtomicBool = AtomicBool::new(false);
static ADAPTIVE_ENABLED: AtomicBool = AtomicBool::new(false);
static ADAPTIVE_MIN_RT_BVH: AtomicU32 = AtomicU32::new(2);
static ADAPTIVE_MIN_PARABOLOID: AtomicU32 = AtomicU32::new(3);
static ADAPTIVE_MIN_C1: AtomicU32 = AtomicU32::new(2);
static ADAPTIVE_MIN_TREE_PX_BITS: AtomicU32 = AtomicU32::new(0);
static SYNC_WAKE_COUNT: AtomicU64 = AtomicU64::new(0);
static SYNC_HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static RT_BVH_HOOKED: AtomicBool = AtomicBool::new(false);
static CASCADE_HOOKED: AtomicBool = AtomicBool::new(false);
static PARABOLOID_HOOKED: AtomicBool = AtomicBool::new(false);
static REFL_HOOKED: AtomicBool = AtomicBool::new(false);

#[repr(C)]
#[derive(Clone, Copy)]
struct DepPoolCfg {
    max_slots: i32,
    workers: u32,
    priority: i32,
    pad: i32,
    aff_ptr: *const u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct AdaptiveTargets {
    pressure: f32,
    crowd: f32,
    traffic: f32,
    tree_px: f32,
    rt_bvh: u32,
    paraboloid: u32,
    cascade1: u32,
}

struct AdaptiveState {
    ticks: u64,
    last_tick: Option<Instant>,
    ema_ms: f32,
    base_crowd: f32,
    base_traffic: f32,
    base_tree_px: f32,
    engaged: bool,
}

impl AdaptiveState {
    const fn new() -> Self {
        Self {
            ticks: 0,
            last_tick: None,
            ema_ms: 28.0,
            base_crowd: 1.0,
            base_traffic: 1.0,
            base_tree_px: 2.5,
            engaged: false,
        }
    }
}

static ADAPTIVE_STATE: Mutex<AdaptiveState> = Mutex::new(AdaptiveState::new());

/// Parsed opt-in configuration for Beer title-level RE hooks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeerHooksConfig {
    /// `LARP_BEER_RT_BVH_CADENCE`: `1` = off, `2..=8` = full `rt_bvh_core` build every N invocations.
    pub rt_bvh_cadence: u32,
    /// `LARP_BEER_RT_BVH_SKIN_CAP`: `0` = off, `1..=1023` = cap dynamic skin bone updates per BVH pass.
    pub rt_bvh_skin_cap: u32,
    /// `LARP_BEER_SHADOW_CASCADE_MASK`: bitmask `& 0x0E` for cascades `1..=3` (`pid=24..26`); bit 0 never skipped.
    pub shadow_cascade_mask: u32,
    /// `LARP_BEER_REFL_SKY_CADENCE`: `1` = off, `2..=8` = skip cubemap/sky reflection prep on off-cadence frames.
    pub refl_sky_cadence: u32,
    /// `LARP_BEER_PARABOLOID_CADENCE`: `1` = off, `2..=8` = staggered paraboloid local shadow update cadence (`pid=21`).
    pub paraboloid_cadence: u32,
    /// `LARP_BEER_SHADOW_CASCADE_CADENCE`: `[c0, c1, c2, c3]` staggered cascade cadence (`0`=skip, `1`=every, `2..=8`=1/N); `c0` is always `1`.
    pub shadow_cascade_cadence: [u32; 4],
    /// `LARP_BEER_DEP_WORKERS`: `"p0,p1"` overrides stock `8,5` `sysDependencyScheduler` workers on pools 0 and 1.
    pub dep_workers: Option<[u32; 2]>,
    /// `LARP_BEER_PRIORITY_BOOST`: re-enables Windows dynamic priority boost cleared by `0x0221_EDC0` and `0x021B_5CE0`.
    pub priority_boost: bool,
    /// `LARP_BEER_REACTIVE_SYNC`: replaces `Sleep(1)` in `0x023C_F6A0` with reactive `WaitForSingleObject(_DAT_14a210cf8, 1)`.
    pub reactive_sync: bool,
    /// `LARP_BEER_SUBRENDER_SPIN_CAP`: `0` = off, `1..=0x00FF_FFFF` caps `0x043C_4140` worker spin iterations on SMT cores.
    pub subrender_spin_cap: u32,
    /// `LARP_BEER_TREE_SCREEN_CULL`: `Some(px)` (`0.5..=8.0`) sets `_DAT_147676558` fallback screen-pixel cutoff on Medium+.
    pub tree_screen_cull: Option<f32>,
    /// `LARP_BEER_ADAPTIVE`: `1` enables live EMA frame-time CPU budget tuning across population, BVH, shadows, and trees.
    pub adaptive: bool,
}

impl Default for BeerHooksConfig {
    fn default() -> Self {
        Self {
            rt_bvh_cadence: 1,
            rt_bvh_skin_cap: 0,
            shadow_cascade_mask: 0,
            refl_sky_cadence: 1,
            paraboloid_cadence: 1,
            shadow_cascade_cadence: [1, 1, 1, 1],
            dep_workers: None,
            priority_boost: false,
            reactive_sync: false,
            subrender_spin_cap: 0,
            tree_screen_cull: None,
            adaptive: false,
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
        let adaptive = parse_bool_flag(lookup("LARP_BEER_ADAPTIVE").as_deref());
        let rt_bvh_cadence = lookup("LARP_BEER_RT_BVH_CADENCE")
            .and_then(|v| parse_u32_auto(v.trim()))
            .unwrap_or(if adaptive { 2 } else { 1 })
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
            .unwrap_or(if adaptive { 3 } else { 1 })
            .clamp(1, 8);
        let paraboloid_cadence = lookup("LARP_BEER_PARABOLOID_CADENCE")
            .and_then(|v| parse_u32_auto(v.trim()))
            .unwrap_or(if adaptive { 3 } else { 1 })
            .clamp(1, 8);
        let shadow_raw = lookup("LARP_BEER_SHADOW_CASCADE_CADENCE");
        let shadow_cascade_cadence = if shadow_raw.is_some() || shadow_cascade_mask != 0 {
            parse_cascade_cadence(shadow_raw.as_deref(), shadow_cascade_mask)
        } else if adaptive {
            [1, 2, 4, 0]
        } else {
            [1, 1, 1, 1]
        };
        let dep_workers = parse_dep_workers(lookup("LARP_BEER_DEP_WORKERS").as_deref());
        let priority_boost = parse_bool_flag(lookup("LARP_BEER_PRIORITY_BOOST").as_deref());
        let reactive_sync = parse_bool_flag(lookup("LARP_BEER_REACTIVE_SYNC").as_deref());
        let subrender_spin_cap = lookup("LARP_BEER_SUBRENDER_SPIN_CAP")
            .and_then(|v| parse_u32_auto(v.trim()))
            .map(|v| if v == 0 { 0 } else { v.clamp(1, 0x00FF_FFFF) })
            .unwrap_or(0);
        let tree_screen_cull = lookup("LARP_BEER_TREE_SCREEN_CULL")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(|v| v.clamp(0.5, 8.0));

        Self {
            rt_bvh_cadence,
            rt_bvh_skin_cap,
            shadow_cascade_mask,
            refl_sky_cadence,
            paraboloid_cadence,
            shadow_cascade_cadence,
            dep_workers,
            priority_boost,
            reactive_sync,
            subrender_spin_cap,
            tree_screen_cull,
            adaptive,
        }
    }

    /// Returns `true` when at least one opt-in hook is enabled.
    pub fn any_enabled(&self) -> bool {
        self.rt_bvh_cadence >= 2
            || self.rt_bvh_skin_cap >= 1
            || self.shadow_cascade_mask != 0
            || self.refl_sky_cadence >= 2
            || self.paraboloid_cadence >= 2
            || self.shadow_cascade_cadence[1..].iter().any(|&c| c != 1)
            || self.dep_workers.is_some()
            || self.priority_boost
            || self.reactive_sync
            || self.subrender_spin_cap >= 1
            || self.tree_screen_cull.is_some()
            || self.adaptive
    }
}

fn parse_u32_auto(s: &str) -> Option<u32> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u32>().ok()
    }
}

fn parse_bool_flag(raw: Option<&str>) -> bool {
    raw.is_some_and(|s| {
        matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "1" | "on" | "true" | "yes"
        )
    })
}

/// Parses `"p0,p1"` for `sysDependencyScheduler` pools 0 and 1 (stock `8,5`).
/// Values are clamped to `1..=16`; `"0,0"` / `"off"` disables.
pub fn parse_dep_workers(raw: Option<&str>) -> Option<[u32; 2]> {
    let text = raw?.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("off") || text.eq_ignore_ascii_case("0") {
        return None;
    }
    let mut parts = text.split(',').filter_map(|p| parse_u32_auto(p.trim()));
    let p0 = parts.next()?;
    let p1 = parts.next().unwrap_or(2);
    if p0 == 0 && p1 == 0 {
        return None;
    }
    Some([p0.clamp(1, 16), p1.clamp(1, 16)])
}

/// Parses comma-separated 4-tuple `"c0,c1,c2,c3"` (`0`=skip, `1`=every, `2..=8`=1/N) and merges legacy mask.
///
/// Cascade `0` (`pid=23`, nearest the player) is always clamped to `1`.
pub fn parse_cascade_cadence(raw: Option<&str>, legacy_mask: u32) -> [u32; 4] {
    let mut out = [1u32; 4];
    if let Some(text) = raw {
        for (i, part) in text.split(',').take(4).enumerate() {
            if i == 0 {
                continue;
            }
            if let Some(v) = parse_u32_auto(part.trim()) {
                out[i] = v.min(8);
            }
        }
    }
    let mask = sanitize_cascade_mask(legacy_mask);
    for (i, slot) in out.iter_mut().enumerate().skip(1) {
        if (mask & (1u32 << i)) != 0 {
            *slot = 0;
        }
    }
    out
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

/// Encodes the 6-byte `and edx, cap` patch over `OLD_SUBRENDER_SPIN` (`81 E2 FF FF FF 00`).
#[inline]
pub const fn encode_subrender_spin_cap(cap: u32) -> [u8; 6] {
    let clamped = if cap < 1 {
        1
    } else if cap > 0x00FF_FFFF {
        0x00FF_FFFF
    } else {
        cap
    };
    let [b0, b1, b2, b3] = clamped.to_le_bytes();
    [0x81, 0xE2, b0, b1, b2, b3]
}

/// Encodes 3 copies of the `f32` micro-tree screen threshold for Medium/High/Ultra slots.
#[inline]
pub fn encode_tree_screen_table(px: f32) -> [u8; 12] {
    let b = px.clamp(0.5, 8.0).to_le_bytes();
    [
        b[0], b[1], b[2], b[3], b[0], b[1], b[2], b[3], b[0], b[1], b[2], b[3],
    ]
}

/// Computes adaptive live scales/cadences from smoothed CPU tick interval (`ema_ms`).
#[inline]
fn compute_adaptive_targets(
    ema_ms: f32,
    base_crowd: f32,
    base_traffic: f32,
    base_tree_px: f32,
    min_rt_bvh: u32,
    min_para: u32,
    min_c1: u32,
) -> AdaptiveTargets {
    let pressure = ((ema_ms - 26.5) / (33.3 - 26.5)).clamp(0.0, 1.0);
    let min_crowd = (base_crowd * 0.72).clamp(0.12, base_crowd.max(0.12));
    let crowd = (base_crowd * (1.0 - 0.28 * pressure)).clamp(min_crowd, base_crowd.max(0.12));
    let min_traffic = (base_traffic * 0.75).clamp(0.12, base_traffic.max(0.12));
    let traffic = (base_traffic * (1.0 - 0.25 * pressure)).clamp(min_traffic, base_traffic.max(0.12));
    let tree_base = base_tree_px.max(2.0);
    let tree_px = (tree_base + (3.6 - tree_base).max(0.0) * pressure).clamp(0.5, 8.0);
    let rt_bvh = min_rt_bvh.max(if pressure >= 0.75 {
        4
    } else if pressure >= 0.35 {
        3
    } else {
        2
    });
    let paraboloid = min_para.max(if pressure >= 0.45 { 5 } else { 3 });
    let cascade1 = if min_c1 == 0 {
        0
    } else {
        min_c1.max(if pressure >= 0.55 { 3 } else { 2 })
    };
    AdaptiveTargets {
        pressure,
        crowd,
        traffic,
        tree_px,
        rt_bvh,
        paraboloid,
        cascade1,
    }
}

/// Returns `true` when an invocation after `warmup` falls off the staggered `1/cadence` active beat.
#[inline]
pub const fn should_skip_cadence_offset(call_idx: u64, warmup: u64, cadence: u32, offset: u64) -> bool {
    if cadence <= 1 || call_idx < warmup {
        return false;
    }
    ((call_idx - warmup).wrapping_add(offset) % (cadence as u64)) != 0
}

/// Returns `true` when an invocation after `warmup` falls off the `1/cadence` active beat.
#[inline]
pub const fn should_skip_cadence(call_idx: u64, warmup: u64, cadence: u32) -> bool {
    should_skip_cadence_offset(call_idx, warmup, cadence, 0)
}

/// Verifies `call + 5 + disp32 == target` (all RVAs relative to module base).
#[cfg(test)]
#[inline]
pub const fn call_site_target(call_rva: usize, insn: &[u8; 5]) -> Option<usize> {
    if insn[0] != 0xE8 {
        return None;
    }
    let rel = i32::from_le_bytes([insn[1], insn[2], insn[3], insn[4]]);
    Some(call_rva.wrapping_add(5).wrapping_add_signed(rel as isize))
}

/// Called once per `ingame_tick` execution to re-assert Windows PriorityBoost (if requested)
/// and drive the live EMA adaptive CPU budget controller.
pub fn on_ingame_tick_frame() {
    let prio_boost = PRIORITY_BOOST_ENABLED.load(Ordering::Relaxed);
    let adaptive = ADAPTIVE_ENABLED.load(Ordering::Relaxed);
    if !prio_boost && !adaptive {
        return;
    }

    let now = Instant::now();
    let Ok(mut st) = ADAPTIVE_STATE.try_lock() else {
        return;
    };
    st.ticks += 1;

    if prio_boost && (st.ticks == 1 || st.ticks == CADENCE_WARMUP) {
        // SAFETY: `GetCurrentProcess()` returns the pseudo-handle for this process; `0` = FALSE (enable boost).
        let ok = unsafe { SetProcessPriorityBoost(GetCurrentProcess(), 0) };
        if st.ticks == CADENCE_WARMUP {
            tracing::info!(ok, "beer_hooks: re-enabled Windows SetProcessPriorityBoost(FALSE)");
        }
    }

    if !adaptive {
        return;
    }

    if let Some(prev) = st.last_tick.replace(now) {
        let dt_ms = prev.elapsed().as_secs_f32() * 1000.0;
        if (2.0..=180.0).contains(&dt_ms) {
            if st.ticks <= ADAPTIVE_WARMUP_TICKS {
                st.ema_ms = st.ema_ms * 0.85 + dt_ms * 0.15;
            } else {
                st.ema_ms = st.ema_ms * 0.92 + dt_ms * 0.08;
            }
        }
    }

    if st.ticks == ADAPTIVE_WARMUP_TICKS {
        st.base_crowd = larp_hle::population::crowd().clamp(0.1, 1.5);
        st.base_traffic = larp_hle::population::traffic().clamp(0.1, 1.5);
        let min_tree = f32::from_bits(ADAPTIVE_MIN_TREE_PX_BITS.load(Ordering::Relaxed));
        if min_tree > 0.0 {
            st.base_tree_px = min_tree;
        }
        st.engaged = true;
        tracing::info!(
            ema_ms = format_args!("{:.2}", st.ema_ms),
            base_crowd = st.base_crowd,
            base_traffic = st.base_traffic,
            base_tree_px = st.base_tree_px,
            "beer_hooks: adaptive CPU budget warmup complete"
        );
    }

    if st.engaged && st.ticks % 8 == 0 {
        let tgt = compute_adaptive_targets(
            st.ema_ms,
            st.base_crowd,
            st.base_traffic,
            st.base_tree_px,
            ADAPTIVE_MIN_RT_BVH.load(Ordering::Relaxed),
            ADAPTIVE_MIN_PARABOLOID.load(Ordering::Relaxed),
            ADAPTIVE_MIN_C1.load(Ordering::Relaxed),
        );
        let rt_bvh_hooked = RT_BVH_HOOKED.load(Ordering::Relaxed);
        let para_hooked = PARABOLOID_HOOKED.load(Ordering::Relaxed);
        let cascade_hooked = CASCADE_HOOKED.load(Ordering::Relaxed);
        if rt_bvh_hooked {
            RT_BVH_CADENCE_CFG.store(tgt.rt_bvh, Ordering::Relaxed);
        }
        if para_hooked {
            PARABOLOID_CADENCE_CFG.store(tgt.paraboloid, Ordering::Relaxed);
        }
        if cascade_hooked {
            CASCADE_CADENCE_CFG[1].store(tgt.cascade1, Ordering::Relaxed);
        }
        larp_hle::population::set_crowd(Some(tgt.crowd));
        larp_hle::population::set_traffic(Some(tgt.traffic));

        let base = IMAGE_BASE.load(Ordering::Relaxed);
        if base != 0 {
            // SAFETY: `base + DATA_TREE_SCREEN_THRESH_RVA` is the 4-byte aligned f32 in `.data`.
            let slot = unsafe { &*((base + DATA_TREE_SCREEN_THRESH_RVA) as *const AtomicU32) };
            slot.store(tgt.tree_px.to_bits(), Ordering::Relaxed);
        }

        if st.ticks % 1200 == 0 {
            tracing::info!(
                ema_ms = format_args!("{:.2}", st.ema_ms),
                pressure = format_args!("{:.2}", tgt.pressure),
                crowd = format_args!("{:.2}", tgt.crowd),
                traffic = format_args!("{:.2}", tgt.traffic),
                tree_px = format_args!("{:.2}", tgt.tree_px),
                rt_bvh = if rt_bvh_hooked { tgt.rt_bvh } else { 1 },
                rt_bvh_hooked,
                paraboloid = if para_hooked { tgt.paraboloid } else { 1 },
                para_hooked,
                c1 = if cascade_hooked { tgt.cascade1 } else { 1 },
                cascade_hooked,
                refl_hooked = REFL_HOOKED.load(Ordering::Relaxed),
                sync_wakes = SYNC_WAKE_COUNT.load(Ordering::Relaxed),
                "beer_hooks: adaptive CPU budget heartbeat"
            );
        }
    }
}

unsafe extern "system" fn dep_pool_ctor_hook(
    pool_ptr: *mut u8,
    pool_id: u32,
    cfg: *const DepPoolCfg,
) {
    let orig_addr = DEP_POOL_CTOR_ORIG.load(Ordering::Relaxed);
    debug_assert_ne!(orig_addr, 0);
    // SAFETY: `DEP_POOL_CTOR_ORIG` holds `larp_loader::detour` trampoline matching `0x01AD_0D60`.
    let orig: unsafe extern "system" fn(*mut u8, u32, *const DepPoolCfg) =
        unsafe { std::mem::transmute(orig_addr) };

    if !cfg.is_null() && pool_id < 2 {
        let desired = DEP_POOL_WORKERS_CFG[pool_id as usize].load(Ordering::Relaxed);
        if desired >= 1 {
            // SAFETY: `cfg` points to valid `.rdata` `DepPoolCfg` for this pool.
            let mut patched = unsafe { cfg.read_unaligned() };
            let prev = patched.workers;
            patched.workers = desired;
            tracing::info!(
                pool_id,
                stock_workers = prev,
                new_workers = desired,
                priority = patched.priority,
                "beer_hooks: sized sysDependencyScheduler worker pool"
            );
            unsafe { orig(pool_ptr, pool_id, &patched) };
            return;
        }
    }
    unsafe { orig(pool_ptr, pool_id, cfg) };
}

thread_local! {
    static SYNC_CONSUMED: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn sync_check_hook() -> u8 {
    if SYNC_CONSUMED.replace(false) {
        return 1;
    }
    let base = IMAGE_BASE.load(Ordering::Relaxed);
    // SAFETY: `base + SITE_SYNC_CHK_TARGET_RVA` is retail `0x023C_B280()`.
    let orig: unsafe extern "system" fn() -> u8 =
        unsafe { std::mem::transmute(base + SITE_SYNC_CHK_TARGET_RVA) };
    unsafe { orig() }
}

unsafe extern "system" fn sync_wait_hook(ms: u32) {
    let base = IMAGE_BASE.load(Ordering::Relaxed);
    // SAFETY: `base + DATA_RENDER_SYNC_SEM_RVA` holds the Win32 semaphore handle (`_DAT_14a210cf8`).
    let handle = unsafe { ((base + DATA_RENDER_SYNC_SEM_RVA) as *const *mut c_void).read() };
    if !handle.is_null() && (handle as isize) != -1 {
        // SAFETY: `handle` is the live title semaphore awaited by `0x023C_B280`.
        let wait_res = unsafe { WaitForSingleObject(handle, ms) };
        if wait_res == 0 {
            // Preserve signal accounting so `sync_check_hook` returns 1 once without double-decrementing.
            SYNC_CONSUMED.set(true);
            SYNC_WAKE_COUNT.fetch_add(1, Ordering::Relaxed);
        }
        return;
    }

    // SAFETY: `base + SITE_SYNC_WAIT_TARGET_RVA` is retail `Sleep(u32)` thunk.
    let orig: unsafe extern "system" fn(u32) =
        unsafe { std::mem::transmute(base + SITE_SYNC_WAIT_TARGET_RVA) };
    unsafe { orig(ms) };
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
    let mut should_skip = false;
    let mut cascade_cadence = 1u32;
    if (1..=3).contains(&cascade_idx) && !param_1.is_null() {
        cascade_cadence = CASCADE_CADENCE_CFG[cascade_idx as usize].load(Ordering::Relaxed);
        let idx = CASCADE_CALLS[cascade_idx as usize].fetch_add(1, Ordering::Relaxed);
        should_skip = (cascade_cadence == 0)
            || (cascade_cadence >= 2
                && should_skip_cadence_offset(idx, CADENCE_WARMUP, cascade_cadence, cascade_idx as u64));
    }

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
                cascade_idx,
                cadence = cascade_cadence,
                skipped_calls = skipped,
                "beer_hooks: shadow cascade cadence skipped pid={}",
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

unsafe extern "system" fn paraboloid_pass_hook(param_1: *const u8, hemi: u8) {
    thread_local! {
        static LAST_PARABOLOID_SKIP: Cell<bool> = const { Cell::new(false) };
    }

    let skip = if hemi == 0 {
        let idx = PARABOLOID_CALLS.fetch_add(1, Ordering::Relaxed);
        let cadence = PARABOLOID_CADENCE_CFG.load(Ordering::Relaxed);
        // SAFETY: `param_1` is the title's light/paraboloid view struct passed into `paraboloid_pass`.
        let slot = if param_1.is_null() {
            0
        } else {
            unsafe { param_1.add(PARABOLOID_SLOT_OFF).cast::<u32>().read_unaligned() as u64 }
        };
        let s = should_skip_cadence_offset(idx, PARABOLOID_WARMUP, cadence, slot);
        LAST_PARABOLOID_SKIP.set(s);
        s
    } else {
        LAST_PARABOLOID_SKIP.get()
    };

    if skip {
        let skipped = PARABOLOID_SKIPPED_CALLS.fetch_add(1, Ordering::Relaxed) + 1;
        if skipped == 1 || skipped % 600 == 0 {
            tracing::info!(
                cadence = PARABOLOID_CADENCE_CFG.load(Ordering::Relaxed),
                skipped_calls = skipped,
                "beer_hooks: pid=21 paraboloid local shadow cadence throttle active"
            );
        }
        return;
    }

    let base = IMAGE_BASE.load(Ordering::Relaxed);
    // SAFETY: `base + SITE_PARABOLOID_TARGET_RVA` is retail `paraboloid_pass(*const u8, u8)`.
    let orig: unsafe extern "system" fn(*const u8, u8) =
        unsafe { std::mem::transmute(base + SITE_PARABOLOID_TARGET_RVA) };
    unsafe { orig(param_1, hemi) };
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

fn install_reactive_sync(base: usize) {
    if SYNC_HOOKS_INSTALLED.swap(true, Ordering::AcqRel) {
        return;
    }
    // SAFETY: exact call sites inside `0x023C_F6A0` polling loop verified before title start.
    let r_chk = unsafe {
        larp_loader::call_site(
            base + SITE_SYNC_CHK_RVA,
            &SITE_SYNC_CHK_OLD,
            sync_check_hook as *const () as usize,
        )
    };
    let r_wait = unsafe {
        larp_loader::call_site(
            base + SITE_SYNC_WAIT_RVA,
            &SITE_SYNC_WAIT_OLD,
            sync_wait_hook as *const () as usize,
        )
    };
    match (r_chk, r_wait) {
        (Ok(()), Ok(())) => {
            tracing::info!("beer_hooks: installed LARP_BEER_REACTIVE_SYNC (0x023C_F716/F724)");
        }
        (Err(e0), Err(e1)) => {
            SYNC_HOOKS_INSTALLED.store(false, Ordering::Release);
            tracing::warn!(?e0, ?e1, "beer_hooks: failed to install REACTIVE_SYNC");
        }
        (e0, e1) => {
            tracing::warn!(?e0, ?e1, "beer_hooks: partial REACTIVE_SYNC install");
        }
    }
}

/// Installs opt-in Beer RE hooks for retail `1.0.2.1` before the title begins execution.
///
/// All hooks are OFF by default unless configured via `LARP_BEER_*` env vars.
pub fn install(blake3_hex: &str, base: usize) {
    let cfg = BeerHooksConfig::from_env();
    let host_4c8t = larp_hle::modules::placement::effective_frame_threads() <= 8;
    if !host_4c8t && !cfg.any_enabled() {
        tracing::debug!("beer_hooks: all LARP_BEER_* hooks are disabled (default)");
        return;
    }
    if !BUILD_RETAIL_1021.eq_ignore_ascii_case(blake3_hex) {
        if cfg.any_enabled() {
            tracing::warn!(
                hash = blake3_hex,
                "beer_hooks: LARP_BEER_* requested, but hooks are verified only for retail 1.0.2.1; skipping"
            );
        }
        return;
    }

    IMAGE_BASE.store(base, Ordering::Relaxed);

    if host_4c8t {
        if cfg.dep_workers.is_none() {
            // SAFETY: title is not running yet; exact `.rdata` worker count fields read only by `0x0221_EDC0 -> 0x01AD_0D60`.
            unsafe {
                let _ = larp_loader::patch(
                    base + PATCH_DEP_POOL0_WORKERS_RVA,
                    &OLD_DEP_POOL0_WORKERS,
                    &NEW_DEP_POOL0_WORKERS_4C8T,
                );
                let _ = larp_loader::patch(
                    base + PATCH_DEP_POOL1_WORKERS_RVA,
                    &OLD_DEP_POOL1_WORKERS,
                    &NEW_DEP_POOL1_WORKERS_4C8T,
                );
            }
        }
        install_reactive_sync(base);
    }

    if !cfg.any_enabled() {
        return;
    }
    PRIORITY_BOOST_ENABLED.store(cfg.priority_boost, Ordering::Relaxed);
    ADAPTIVE_ENABLED.store(cfg.adaptive, Ordering::Relaxed);
    if cfg.adaptive {
        ADAPTIVE_MIN_RT_BVH.store(cfg.rt_bvh_cadence.max(2), Ordering::Relaxed);
        ADAPTIVE_MIN_PARABOLOID.store(cfg.paraboloid_cadence.max(2), Ordering::Relaxed);
        ADAPTIVE_MIN_C1.store(cfg.shadow_cascade_cadence[1], Ordering::Relaxed);
        if let Some(px) = cfg.tree_screen_cull {
            ADAPTIVE_MIN_TREE_PX_BITS.store(px.to_bits(), Ordering::Relaxed);
        }
    }

    if let Some([p0, p1]) = cfg.dep_workers {
        DEP_POOL_WORKERS_CFG[0].store(p0, Ordering::Relaxed);
        DEP_POOL_WORKERS_CFG[1].store(p1, Ordering::Relaxed);
        // SAFETY: title is not running yet; exact 15-byte RIP-free prologue at `0x01AD_0D60`.
        match unsafe {
            larp_loader::detour(
                base + DETOUR_DEP_POOL_CTOR_RVA,
                &DEP_POOL_CTOR_ENTRY,
                &[],
                dep_pool_ctor_hook as *const () as usize,
                &DEP_POOL_CTOR_ORIG,
            )
        } {
            Ok(()) => tracing::info!(
                pool0 = p0,
                pool1 = p1,
                "beer_hooks: installed LARP_BEER_DEP_WORKERS (0x01AD_0D60)"
            ),
            Err(error) => tracing::warn!(%error, "beer_hooks: failed to install DEP_WORKERS"),
        }
    }

    if cfg.reactive_sync {
        install_reactive_sync(base);
    }

    if cfg.subrender_spin_cap >= 1 {
        let new_bytes = encode_subrender_spin_cap(cfg.subrender_spin_cap);
        // SAFETY: title is not running yet; exact 6-byte `and edx, 0x00FFFFFF` at `0x043C_422F`.
        match unsafe {
            larp_loader::patch(base + PATCH_SUBRENDER_SPIN_RVA, &OLD_SUBRENDER_SPIN, &new_bytes)
        } {
            Ok(()) => tracing::info!(
                cap = cfg.subrender_spin_cap,
                "beer_hooks: patched LARP_BEER_SUBRENDER_SPIN_CAP (0x043C_422F)"
            ),
            Err(error) => tracing::warn!(%error, "beer_hooks: failed to patch SUBRENDER_SPIN_CAP"),
        }
    }

    if let Some(px) = cfg.tree_screen_cull {
        let new_bytes = encode_tree_screen_table(px);
        // SAFETY: exact 12-byte `[0.0f32; 3]` `.rdata` lookup slice for `tree_quality` Medium/High/Ultra.
        match unsafe {
            larp_loader::patch(
                base + PATCH_TREE_SCREEN_TABLE_RVA,
                &OLD_TREE_SCREEN_TABLE,
                &new_bytes,
            )
        } {
            Ok(()) => tracing::info!(
                px,
                "beer_hooks: patched LARP_BEER_TREE_SCREEN_CULL (.rdata 0x0620_34CC)"
            ),
            Err(error) => tracing::warn!(%error, "beer_hooks: failed to patch TREE_SCREEN_CULL"),
        }
    }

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
            Ok(()) => {
                RT_BVH_HOOKED.store(true, Ordering::Relaxed);
                tracing::info!(
                    cadence = cfg.rt_bvh_cadence,
                    "beer_hooks: installed LARP_BEER_RT_BVH_CADENCE (pid=78)"
                );
            }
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

    if cfg.shadow_cascade_cadence[1..].iter().any(|&c| c != 1) {
        for (slot, &val) in CASCADE_CADENCE_CFG.iter().zip(&cfg.shadow_cascade_cadence) {
            slot.store(val, Ordering::Relaxed);
        }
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
            Ok(()) => {
                CASCADE_HOOKED.store(true, Ordering::Relaxed);
                tracing::info!(
                    cadence = ?cfg.shadow_cascade_cadence,
                    mask = format_args!("{:#x}", cfg.shadow_cascade_mask),
                    "beer_hooks: installed LARP_BEER_SHADOW_CASCADE_CADENCE (pid=24..26)"
                );
            }
            Err(error) => {
                tracing::warn!(%error, "beer_hooks: failed to install SHADOW_CASCADE_CADENCE")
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
            Ok(()) => {
                REFL_HOOKED.store(true, Ordering::Relaxed);
                tracing::info!(
                    cadence = cfg.refl_sky_cadence,
                    "beer_hooks: installed LARP_BEER_REFL_SKY_CADENCE (pid=18)"
                );
            }
            Err(error) => {
                tracing::warn!(%error, "beer_hooks: failed to install REFL_SKY_CADENCE")
            }
        }
    }

    if cfg.paraboloid_cadence >= 2 {
        PARABOLOID_CADENCE_CFG.store(cfg.paraboloid_cadence, Ordering::Relaxed);
        // SAFETY: title is not running yet; exact retail call sites inside `inner_paraboloid_shadows` verified.
        let r0 = unsafe {
            larp_loader::call_site(
                base + SITE_PARABOLOID_CALL0_RVA,
                &SITE_PARABOLOID_CALL0_OLD,
                paraboloid_pass_hook as *const () as usize,
            )
        };
        let r1 = unsafe {
            larp_loader::call_site(
                base + SITE_PARABOLOID_CALL1_RVA,
                &SITE_PARABOLOID_CALL1_OLD,
                paraboloid_pass_hook as *const () as usize,
            )
        };
        match (r0, r1) {
            (Ok(()), Ok(())) => {
                PARABOLOID_HOOKED.store(true, Ordering::Relaxed);
                tracing::info!(
                    cadence = cfg.paraboloid_cadence,
                    "beer_hooks: installed LARP_BEER_PARABOLOID_CADENCE (pid=21)"
                );
            }
            (e0, e1) => tracing::warn!(
                ?e0,
                ?e1,
                "beer_hooks: failed to install one or more PARABOLOID_CADENCE call sites"
            ),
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
        assert_eq!(
            call_site_target(SITE_PARABOLOID_CALL0_RVA, &SITE_PARABOLOID_CALL0_OLD),
            Some(SITE_PARABOLOID_TARGET_RVA)
        );
        assert_eq!(
            call_site_target(SITE_PARABOLOID_CALL1_RVA, &SITE_PARABOLOID_CALL1_OLD),
            Some(SITE_PARABOLOID_TARGET_RVA)
        );
        assert_eq!(
            call_site_target(SITE_SYNC_CHK_RVA, &SITE_SYNC_CHK_OLD),
            Some(SITE_SYNC_CHK_TARGET_RVA)
        );
        assert_eq!(
            call_site_target(SITE_SYNC_WAIT_RVA, &SITE_SYNC_WAIT_OLD),
            Some(SITE_SYNC_WAIT_TARGET_RVA)
        );
    }

    #[test]
    fn skin_cap_and_spin_cap_patches_preserve_retail_opcodes() {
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
        assert_eq!(u32::from_le_bytes(pmax[1..5].try_into().unwrap()), 1023);
        assert_eq!(u32::from_le_bytes(pmax[6..10].try_into().unwrap()), 1023);

        assert_eq!(OLD_SUBRENDER_SPIN[0..2], [0x81, 0xE2]);
        assert_eq!(
            u32::from_le_bytes(OLD_SUBRENDER_SPIN[2..6].try_into().unwrap()),
            0x00FF_FFFF
        );
        let spin31 = encode_subrender_spin_cap(31);
        assert_eq!(spin31, [0x81, 0xE2, 31, 0, 0, 0]);

        let tree_tbl = encode_tree_screen_table(2.5);
        assert_eq!(f32::from_le_bytes(tree_tbl[0..4].try_into().unwrap()), 2.5);
        assert_eq!(f32::from_le_bytes(tree_tbl[4..8].try_into().unwrap()), 2.5);
        assert_eq!(f32::from_le_bytes(tree_tbl[8..12].try_into().unwrap()), 2.5);
    }

    #[test]
    fn dep_workers_and_adaptive_targets_behave_smoothly() {
        assert_eq!(parse_dep_workers(None), None);
        assert_eq!(parse_dep_workers(Some("off")), None);
        assert_eq!(parse_dep_workers(Some("0,0")), None);
        assert_eq!(parse_dep_workers(Some("4,2")), Some([4, 2]));
        assert_eq!(parse_dep_workers(Some("99,0")), Some([16, 1]));

        let calm = compute_adaptive_targets(24.0, 1.0, 1.0, 2.5, 2, 3, 2);
        assert_eq!(calm.pressure, 0.0);
        assert_eq!(calm.crowd, 1.0);
        assert_eq!(calm.traffic, 1.0);
        assert_eq!(calm.tree_px, 2.5);
        assert_eq!(calm.rt_bvh, 2);
        assert_eq!(calm.paraboloid, 3);
        assert_eq!(calm.cascade1, 2);

        let stressed = compute_adaptive_targets(36.0, 1.0, 1.0, 2.5, 2, 3, 2);
        assert_eq!(stressed.pressure, 1.0);
        assert!((stressed.crowd - 0.72).abs() < 1e-5);
        assert!((stressed.traffic - 0.75).abs() < 1e-5);
        assert!((stressed.tree_px - 3.6).abs() < 1e-5);
        assert_eq!(stressed.rt_bvh, 4);
        assert_eq!(stressed.paraboloid, 5);
        assert_eq!(stressed.cascade1, 3);

        // Low base density (e.g. 0.25 from tuned settings.ini) must scale DOWN under stress, never UP.
        let low_base = compute_adaptive_targets(38.0, 0.25, 0.25, 2.5, 2, 3, 2);
        assert_eq!(low_base.pressure, 1.0);
        assert!((low_base.crowd - 0.18).abs() < 1e-5);
        assert!((low_base.traffic - 0.1875).abs() < 1e-5);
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
        for i in 0..40 {
            assert!(!should_skip_cadence(i, CADENCE_WARMUP, 1));
        }
        for i in 0..CADENCE_WARMUP {
            assert!(!should_skip_cadence(i, CADENCE_WARMUP, 4));
        }
        assert!(!should_skip_cadence(16, CADENCE_WARMUP, 3));
        assert!(should_skip_cadence(17, CADENCE_WARMUP, 3));
        assert!(should_skip_cadence(18, CADENCE_WARMUP, 3));
        assert!(!should_skip_cadence(19, CADENCE_WARMUP, 3));
        assert!(should_skip_cadence(20, CADENCE_WARMUP, 3));
        assert!(should_skip_cadence(21, CADENCE_WARMUP, 3));
        assert!(!should_skip_cadence(22, CADENCE_WARMUP, 3));

        assert!(!should_skip_cadence_offset(16, CADENCE_WARMUP, 3, 0));
        assert!(should_skip_cadence_offset(16, CADENCE_WARMUP, 3, 1));
        assert!(should_skip_cadence_offset(16, CADENCE_WARMUP, 3, 2));
        assert!(!should_skip_cadence_offset(18, CADENCE_WARMUP, 3, 1));
        assert!(!should_skip_cadence_offset(17, CADENCE_WARMUP, 3, 2));
        assert!(!should_skip_cadence_offset(16, CADENCE_WARMUP, 1, 5));
    }

    #[test]
    fn cascade_cadence_clamps_cascade0_and_merges_legacy_mask() {
        assert_eq!(parse_cascade_cadence(Some("0,2,3,4"), 0), [1, 2, 3, 4]);
        assert_eq!(parse_cascade_cadence(Some("5,2,4,0"), 0), [1, 2, 4, 0]);
        assert_eq!(parse_cascade_cadence(Some("1,99,2,3"), 0b1001), [1, 8, 2, 0]);
        assert_eq!(parse_cascade_cadence(None, 0x0C), [1, 1, 0, 0]);
    }

    #[test]
    fn config_defaults_are_all_off_and_parses_all_phase3_knobs() {
        let def = BeerHooksConfig::from_lookup(|_| None);
        assert_eq!(def, BeerHooksConfig::default());
        assert!(!def.any_enabled());

        let env = HashMap::from([
            ("LARP_BEER_RT_BVH_CADENCE", "2"),
            ("LARP_BEER_RT_BVH_SKIN_CAP", "96"),
            ("LARP_BEER_SHADOW_CASCADE_MASK", "0x0F"),
            ("LARP_BEER_REFL_SKY_CADENCE", "3"),
            ("LARP_BEER_PARABOLOID_CADENCE", "4"),
            ("LARP_BEER_SHADOW_CASCADE_CADENCE", "0,2,3,4"),
            ("LARP_BEER_DEP_WORKERS", "4,2"),
            ("LARP_BEER_PRIORITY_BOOST", "1"),
            ("LARP_BEER_REACTIVE_SYNC", "1"),
            ("LARP_BEER_SUBRENDER_SPIN_CAP", "31"),
            ("LARP_BEER_TREE_SCREEN_CULL", "2.5"),
            ("LARP_BEER_ADAPTIVE", "1"),
        ]);
        let parsed = BeerHooksConfig::from_lookup(|k| env.get(k).map(|s| (*s).to_string()));
        assert_eq!(
            parsed,
            BeerHooksConfig {
                rt_bvh_cadence: 2,
                rt_bvh_skin_cap: 96,
                shadow_cascade_mask: 0x0E,
                refl_sky_cadence: 3,
                paraboloid_cadence: 4,
                shadow_cascade_cadence: [1, 0, 0, 0],
                dep_workers: Some([4, 2]),
                priority_boost: true,
                reactive_sync: true,
                subrender_spin_cap: 31,
                tree_screen_cull: Some(2.5),
                adaptive: true,
            }
        );
        assert!(parsed.any_enabled());
    }
}
