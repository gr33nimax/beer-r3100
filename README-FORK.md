# Beer (`beer-r3100`) — Low-End / 4C8T CPU Fork of VODKA

**Beer** ([`gr33nimax/beer-r3100`](https://github.com/gr33nimax/beer-r3100)) is a CPU-first performance fork of [VODKA](https://github.com/skuza-oss/vodka) (`v0.7.7` `6a4f304` base), licensed under **GPL-3.0-or-later** (see [`LICENSE`](LICENSE)).

Every optimization is **hardware-adaptive** (automatically activating on `<= 8` logical threads, dual-CCX Zen 2 cache domains, and `>= 32/48 GiB` RAM hosts) and **environment-overridable**, leaving upstream behavior intact on high-core CPUs.

---

## Why Beer Exists (The Problem & The Fix)

Measured on **AMD Ryzen 3 3100 (4C/8T Zen 2, 2+2 dual-CCX @ 3.88 GHz) + 64 GiB DDR4 + NVIDIA RTX 3060 12 GiB** at `1920x1080` (`DLSS Quality`, Series S, hardware RT ON):

- **The Bottleneck:** The RTX 3060 runs at `72–83%` load (`gpu_wait_ms = 0.00 ms`) while the 4C/8T CPU sits pinned at `99–100%`. In stock scheduling, `larp-list` only spawned 2 workers alternating `NORMAL <-> ABOVE_NORMAL` while 6 game subrender threads ran at `ABOVE_NORMAL`. Windows preempted `2.1 ms` translation bursts into `14–32 ms` stalls (`597` stalls `>15 ms` over 75s), while per-draw mutexes (`VIEWS`, `MEMORY`, `MAP`, `HEAP_SLOTS`, `list.deferred`) burned ~20,000 cycles/call.
- **What Beer Does:** Eliminates emulator-side scheduling preemption and lock contention on every draw call so the CPU budget goes almost exclusively to the game engine itself.

---

## Key Architecture Optimizations (Through Phase 6)

### 1. 4-Tier OS Priority Pyramid & `<= 8T` Threading
- **`larp-list` (`crates/larp-gpu/src/list/thin.rs`):** On `4C/8T` (`logical <= 8`, `physical == 4`), scales deferred translators from `2 -> 3` threads with `512`-word work-stealing chunks (down from `1024`) and introduces `PriorityMode::Highest` (`THREAD_PRIORITY_HIGHEST`, `+2`), pinned cleanly at startup with zero per-chunk `SetThreadPriority` thrashing.
- **`larp-submit-ahead` (`crates/larp-gpu/src/submitahead.rs`):** Runs at `THREAD_PRIORITY_HIGHEST (+2)` alongside `larp-list` so GPU submission never blocks behind title job workers.
- **Title Priority Cap (`crates/larp-hle/src/modules/placement.rs`):** Automatically caps `LARP_TITLE_PRIORITY_MAX` at `NORMAL (0)` on `<= 8T` pools so guest worker threads cannot preempt GPU translators (`+2`) or critical subrender passes (`+1`: `pid=78` RT BVH, `pid=1` Lighting splits, `pid=25/76/11`).
- **Dual-CCX Isolation (`placement.rs`):** Detects 2+2 Zen 2 L3 domains via `GetLogicalProcessorInformationEx` and pins background `dstorage` decompression & in-world pipeline compile workers to CCX1 (`4–7`, `LARP_BG_CCX=1`, keeping `LARP_BG_CCX=1` enforced after A/B testing proved CCX0/CCX1 mixing hurts frame pacing).

### 2. Zero-Lock Draw Hot Path (`draw.rs`, `memory.rs`, `rt.rs`, `descriptor.rs`)
- **Deferred `VIEWS.lock()` in `promoted_table_view_slot`:** Checks `table_srv_slot_cache` and `placeholder_slots` *before* acquiring the global `VIEWS` Mutex (`descriptor::view_of_record`), removing lock contention across all 3 `larp-list` workers.
- **Non-Wiping 4-Way `PromotedStageCache`:** Expands associativity `2 -> 4` ways and moves `indirect_epoch` and `texture_writes` from the global cache epoch to per-entry flags (`has_indirect`, `has_textures`), stopping compute dispatches and RT/UAV transitions from flushing unrelated graphics stages.
- **Multi-Table `own_table_cache` & Stack Fast Paths:** Removes the `single_table_stage` gate so multi-table shaders reuse `Source::Own` descriptor slabs cleanly; adds single-pick stack slice fast path skipping `sort_unstable`/`dedup`; adds O(1) stack lookup for `made` slots in `user_data`.
- **Lock-Free Per-List State Caches:**
  - `memory_ready` cache validated via atomic `memory::HANDED_EPOCH`, frame, and root slice match (zero `MEMORY.lock()` / `list.deferred` locks on repeat draws).
  - 4-entry `rt::structure` cache validated via atomic `rt::STRUCTURE_EPOCH` + lock-free `descriptor::view_key()` (zero `VIEWS.lock()`, `MAP.read()`, `HEAP_SLOTS.lock()` on repeat RT draws).
  - `direct_pipeline_cached` on `State`, vertex-subset reuse in `input_buffers`, and TLS 64-call batching for `inc_drawn`/`inc_dispatched` (eliminating per-draw `lock xadd`).

### 3. Host Submission, Memory & LOD Stability
- **Baked `<= 8T` Flags:** `LARP_DEFER_LISTS=1`, `LARP_SUBMIT_AHEAD=1`, `LARP_ONE_QUEUE=1`, `LARP_MMCSS_RELAY=1`, `LARP_RT_WHOLE=1`, `LARP_HEAP_GROW_ONE=1`, `LARP_CULL_FIRST=1`, `LARP_LIGHTING_SPLIT_4WAY=0` (opt-in since `v0.7.7` `f87f5a6`, fixing script/lighting hangs with `LARP_RT_PHASE_BOOST`/`LARP_HEAVY_PHASE_BOOST` active on `<= 8T`), `LARP_SUBRENDER_WORKERS=6`.
- **High-RAM Streaming Caches (`v0.7.7` Hybrid):** Combines `v0.7.7`'s persistent `8192 MiB` plain-ZLIB DirectStorage disk store with Beer's `8192 MiB` CLOCK in-RAM `RamShard` cache (gated strictly to BCPack so plain-ZLIB isn't double-cached) and a `4096 MiB` `libdeflate 1.27` ZLIB working set (`LARP_INFLATE_CACHE_MB`, cap `16384`) on `>= 48 GiB` RAM, subtracted cleanly from title working-set reports (`xmem.rs`).
- **`LOD_HOLD` (`apps/larp/src/hooks.rs`):** Holds `lod_scale`, `lod_metres`, `small_cull_threshold`, and `vehicle_lod_bias` against frame-1 title resets while avoiding aggressive foliage culling bugs (`lod_scale = 0.25`, `small_cull_threshold = 2`, `tree_tessellation_enabled = off` recommended).

---

## Measured Benchmarks (Ryzen 3 3100 + RTX 3060 12 GiB + 64 GiB RAM)

Verified at `1920x1080`, `DLSS Quality`, Series S, hardware RT enabled:

| Stage | Native FPS (`avg / med`) | Frame Time (`avg`) | `prep_ms` (`avg`) | In-World Hitches | Slow `thin >15ms` Traces | Avg Draws |
| --- | --- | --- | --- | --- | --- | --- |
| Clean P6 Baseline (`settings.ini`) | 18.70 / 18.80 | 53.54 ms | 12.31 ms | 47 | 597 | 6183 |
| A/B Priority + `thin=3, chunk=512` | 21.27 / 20.90 | 47.67 ms | 8.35 ms | 45 | 8 (`-98.7%`) | 4794 |
| A/B + Native Intel XeSS FG `2x` | 23.99 / 24.30 (~48–54 FG) | 42.53 ms | 8.18 ms | 38 | 13 | 4262 |
| **Beer Phase 6 (`v0.7.6` + PGO + Zen 2)** | **24.16 / 24.80** (`>=25 fps`: 8/16, city) | **41.69 ms** | **6.33 ms (`-48.6%`)** | **13 (`-72%`)** | **6 (`-99.0%`)** | **3450** |
| **Beer `v0.7.7` (`6a4f304` + 2-Stage PGO)** | **21.91 / 21.50** (steady night hwy; up to 28.70; **83–88 FG**) | **51.06 ms** (34.8 hwy) | **7.79 ms** (5.6 hwy) | **0 PSO drops** (`making=0`) | — | **3227** (peak 5355) |

*Open-world 19-minute driving log (`v0.7.6` base, 199 world samples): `avgFPS = 22.98`, `maxFPS = 31.00`, `avgPrep = 9.01 ms`, `gpu_wait_ms = 0.00 ms`. On `v0.7.7`, DXR BLAS compaction cut RT acceleration-structure memory by 56% (`3,570` compacted, `289 -> 126 MiB`) with `8,258 / 11,340 MiB` VRAM and `0` allocations refused/dropped.*

### Hardware Ceiling Note
Beer eliminates almost all emulator overhead (`~6.3 ms` prep, `0.5–2.6 ms` world `thin_wait`), leaving ~34 ms inside `game_scarlett_master.exe` itself (RT BVH `pid=78`, shadow cascades, G-buffer traversal, and asset streaming on 4C/8T). Breaking past ~25–30 native FPS in dense city traffic requires either RAM/CPU overclocking (Zen 2 FCLK/DDR4 timing tuning) or upgrading to a 6–8 core unified-L3 AM4 CPU (e.g. Ryzen 5 5600 / 5700X3D).

---

## Key Environment Variables

| Variable | Default (`<= 8T` / `>= 48 GiB`) | Purpose |
| --- | --- | --- |
| `LARP_THIN_THREADS` | `3` on `4C/8T` (`8, 4`) | Deferred command-list translator worker count |
| `LARP_THIN_CHUNK` | `512` on `<= 8T` | Words buffered before handing off a chunk |
| `LARP_THIN_PRIORITY` | `highest` (`+2`) on `<= 8T` | `0/normal`, `1/above`, `2/highest`, or `demand` |
| `LARP_TITLE_PRIORITY_MAX` | `0` (`NORMAL`) on `<= 8T` | Caps guest `SetThreadPriority` escalation (`off` disables) |
| `LARP_BG_CCX` | `1` (dual-CCX) | Isolates background workers to secondary L3 CCX (`4–7`) |
| `LARP_LOD_HOLD` | `1` | Preserves `lod_scale`, `lod_metres`, `small_cull_threshold` |
| `LARP_BCPACK_RAM_CACHE_MB` | `8192` (`<= 16384`) | In-RAM decoded BCPack asset cache budget (MiB) |
| `LARP_INFLATE_CACHE_MB` | `4096` (`<= 16384`) | In-RAM decoded zlib working set budget (MiB) |
| `LARP_DSTORAGE_WORKERS` | `2` (`+2` burst) | DirectStorage decompression worker count |

---

## Quick Start (Build, PGO, Launch)

1. **Build (`-C target-cpu=znver2` + Fat LTO):**
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\build-r3100.ps1
   ```
2. **Optional 2-Stage PGO (recommended):**
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\build-pgo-r3100.ps1 -Stage Instrument
   # Play/drive through the city for ~2 minutes via launch-vodka-r3100.cmd, exit cleanly
   powershell -ExecutionPolicy Bypass -File .\scripts\build-pgo-r3100.ps1 -Stage Finalize
   ```
3. **One-time Admin Setup** (NVIDIA shader heap profile + HAGS `HwSchMode=2`):
   Run `setup-admin-once.cmd` as Administrator once.
4. **Launch:**
   Pass your game executable path as an argument or set `GAME_EXE`:
   ```powershell
   set GAME_EXE=X:\Path\To\game_scarlett_master.exe
   .\launch-vodka-r3100.cmd
   ```
   - **Frame Generation:** Supports VODKA's native **Intel XeSS FG (`2x`)** (`frame_generator = xess` using `xess\libxess_fg.dll` + `libxell.dll`) or **MFG Unlocker** (`frame_generator = dlss`, hotkey `Backspace`; copy `libxess_fg.dll` + `libxell.dll` into `target\release\mfg\RTXMFG-XeSS\` if using standalone XeMFG).
   - **Recommended Visuals for 4C/8T:** `frame_rate = 30`, `upscaler = dlss`, `upscaler_mode = quality`, `frame_generation = 2x`, `neural_rendering = off`, `tree_tessellation_enabled = off`, `lod_scale = 0.25`, `small_cull_threshold = 2`, `crowd_density = 25%`, `traffic_density = 25%`.
