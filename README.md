<div align="center">

# Beer (`beer-r3100`)

**CPU-First Low-End / 4C8T Zen 2 Performance Fork of [VODKA](https://github.com/skuza-oss/vodka)**

[![Upstream Base](https://img.shields.io/badge/VODKA_Base-v0.8.1_(da4549a)-orange?style=for-the-badge)](https://github.com/skuza-oss/vodka)
[![Target Architecture](https://img.shields.io/badge/Target-Zen_2_%2F_4C8T_x86__64-blue?style=for-the-badge)](scripts/build-r3100.ps1)
[![Build](https://img.shields.io/badge/Toolchain-Fat_LTO_%2B_2--Stage_PGO-purple?style=for-the-badge)](scripts/build-pgo-r3100.ps1)
[![License](https://img.shields.io/badge/License-GPL--3.0--or--later-green?style=for-the-badge)](LICENSE)

*Turning an Xbox Series compatibility layer from a 100%-CPU stutter fest into smooth, frame-generated gameplay on 4-core / 8-thread processors.*

[Architecture](#architecture--4-tier-os-priority-pyramid) · [Beer vs. Stock VODKA](#beer-vs-stock-vodka-v077) · [Verified Benchmarks](#verified-benchmarks) · [High-RAM & DirectStorage](#high-ram--directstorage-pipeline) · [Quick Start & PGO](#quick-start-build-pgo-launch) · [Credits & License](#license--upstream-credits)

</div>

> [!IMPORTANT]
> **No original game files included.** This repository contains source code and build/launch scripts only — zero game assets, saves, caches, or proprietary SDK binaries. Supply your own legally obtained Xbox Series title build and follow upstream runtime requirements.

---

## Why Beer Exists (The 4C/8T Wall)

Most emulators and compatibility layers optimize aggressively for the GPU while assuming the host CPU has 6–12+ modern cores to spare. On a **4-core / 8-thread** CPU like the **AMD Ryzen 3 3100** (`2+2` dual-CCX Zen 2 @ 3.88 GHz) paired with an **NVIDIA RTX 3060 12 GB** and **64 GB DDR4**:

- The RTX 3060 sits at **67–83% utilization** with **`0.00 ms` GPU wait**.
- All **8 hardware threads hit 99–100%**, starving critical D3D12 command-list translation behind title job threads.
- Stock Windows scheduling lets 6 guest `subrender` workers at `ABOVE_NORMAL` preempt `2` `larp-list` translators flickering `NORMAL <-> ABOVE_NORMAL` — stretching `2 ms` bursts into **`14–32 ms` stalls** (`597` stalls `> 15 ms` in 75 seconds) while global descriptor/memory mutexes burn thousands of cycles per draw call.

**Beer's Thesis:** Stop letting the compatibility layer compete with the game engine for OS scheduler slices and lock acquisitions. Hand almost the entire 4C/8T CPU budget back to `game_scarlett_master.exe` while eliminating host prep stalls, double-buffering `v0.7.7` VRAM savings, and unlocking native Frame Generation.

---

## Architecture — 4-Tier OS Priority Pyramid

Every Beer optimization is **hardware-adaptive** — activating automatically on `<= 8` logical threads, dual-CCX Zen 2 L3 topologies, and `>= 32/48 GiB` RAM systems — while remaining **100% overridable via environment variables** so higher-core CPUs stay untouched.

```mermaid
flowchart TB
    subgraph L3_CCX0["Priority-Protected Real-Time Translation & Submission"]
        T1["Tier +2: THREAD_PRIORITY_HIGHEST<br/>3x larp-list Translators (512-word chunks) + larp-submit-ahead"]
        T2["Tier +1: THREAD_PRIORITY_ABOVE_NORMAL<br/>Critical Subrender Phases (pid=78 RT BVH, pid=1 Lighting, pid=25/76/11)"]
        T3["Tier 0: Capped at THREAD_PRIORITY_NORMAL<br/>Guest Title Job Workers (LARP_TITLE_PRIORITY_MAX=0 on <=8T)"]
        T1 -->|"Never preempted"| T2
        T2 -->|"Yields to translators"| T3
    end
    subgraph L3_CCX1["Secondary L3 Domain (CCX1: Logical CPUs 4-7)"]
        T4["Isolated Background I/O & Compiles (LARP_BG_CCX=1)<br/>DirectStorage Decompression (BCPack / ZLIB) + In-World PSO Workers"]
    end
    L3_CCX0 -. "Zero L3 cache thrashing" .- L3_CCX1
```

### Core Engineering Pillars

| Subsystem | Upstream Stock Behavior | Beer Optimization | Source |
| :--- | :--- | :--- | :--- |
| **Deferred Translation** | `2` workers, `1024`-word chunks, per-chunk priority toggling (`NORMAL <-> ABOVE_NORMAL`) | **`3` workers** on `4C/8T` (`(8, 4)`), **`512`-word** work-stealing chunks, pinned **`PriorityMode::Highest (+2)`** | [`list/thin.rs`](crates/larp-gpu/src/list/thin.rs) |
| **Queue Submission** | Competes with elevated title worker threads on `8T` pools | **`THREAD_PRIORITY_HIGHEST (+2)`** on `larp-submit-ahead` + early lock release before `execute_late` | [`submitahead.rs`](crates/larp-gpu/src/submitahead.rs), [`queue.rs`](crates/larp-gpu/src/queue.rs) |
| **Title Starvation Fix** | Guest workers escalate themselves to `ABOVE_NORMAL` | Caps guest `SetThreadPriority` escalation at **`NORMAL (0)`** (`LARP_TITLE_PRIORITY_MAX=0`), protects critical `subrender` phases at `+1` | [`placement.rs`](crates/larp-hle/src/modules/placement.rs), [`subrender.rs`](apps/larp/src/subrender.rs) |
| **Zen 2 Dual-CCX Affinity** | Background workers roam freely across CCX0 and CCX1 | Detects `2+2` L3 cache domains (`GetLogicalProcessorInformationEx`) and isolates `dstorage` & in-world PSO workers to **CCX1 (`4–7`)** | [`placement.rs`](crates/larp-hle/src/modules/placement.rs) |
| **Lock-Free Draw Path** | Checks global `VIEWS`/`MEMORY`/`HEAP_SLOTS` locks mid-draw; global cache flushes on UAV/indirect | Deferred `VIEWS.lock()`, **4-way `PromotedStageCache`** with per-entry `has_indirect`/`has_textures` isolation + `v0.7.7` `BundleRecordCache` / `TransientTableCache` + `memory_ready` & 4-entry `rt::structure` epoch caches | [`draw.rs`](crates/larp-gpu/src/draw.rs), [`descriptor.rs`](crates/larp-gpu/src/descriptor.rs) |
| **Frame Deadline Spin** | Standard short spin before OS sleep | Adaptive **`350 us`** final spin margin on `<= 8T` over `v0.7.7` exact-deadline `wait_until` | [`frame.rs`](crates/larp-gpu/src/frame.rs) |
| **Stability & LODs** | Frame-1 guest resets can wipe custom LODs; aggressive culling can break foliage | **`LOD_HOLD`** preserves `lod_scale`, `lod_metres`, `small_cull_threshold`, `vehicle_lod_bias` cleanly (`tree_tessellation_enabled = off` safe) | [`hooks.rs`](apps/larp/src/hooks.rs) |

---

## Beer vs. Stock VODKA `v0.7.7`

Beer merges the full **`v0.7.7` (`6a4f304`)** release — including CPU Waves 1–3, slot-reusing `4 MiB` copy slabs, automatic **DXR BLAS compaction**, `libdeflate 1.27` ZLIB disk persistence, AVX2+FMA audio (`larp-opus`), and `f87f5a6` opt-in lighting/Phase 11 splits (fixing `#2696/#2862` script/lighting hangs) — and layers Beer's 4C/8T and high-RAM tuning cleanly on top:

- **Zero Redundant Double-Caching:** Upstream `v0.7.7` introduced an `8 GiB` persistent plain-ZLIB DirectStorage disk store (`LARP_DSTORAGE_ZLIB_STORE_MB=8192`) alongside `inflate_cache`. Beer gates its `8,192 MiB` CLOCK in-RAM `RamShard` cache strictly to **BCPack** assets (`!key.plain_zlib()`), while sizing `inflate_cache` to **`4,096 MiB`** on `>= 48 GiB` hosts — zero duplicate RAM waste, cleanly subtracted from title working-set reports (`xmem.rs`).
- **PGO + Native Zen 2 Codegen:** Dedicated `-C target-cpu=znver2`, Fat LTO (`lto = "fat"`, `codegen-units = 1`), mimalloc large-page opt-in, and two-stage LLVM PGO instrumentation/finalization scripts (`__llvm_profile_write_file()` hooked right alongside clean `nr::clean_exit(0)` shutdown).

---

## Verified Benchmarks

Tested on **AMD Ryzen 3 3100 (4C/8T Zen 2 @ 3.88 GHz)** + **64 GiB DDR4** + **NVIDIA RTX 3060 12 GiB**, **1920x1080**, **DLSS Quality**, **Xbox Series S** preset, **Hardware Ray Tracing ON**.

### 1. Native CPU Overhead & Frametime Progression

| Build / Stage | Native FPS (`avg / med`) | Frame Time (`avg`) | `prep_ms` (`avg`) | In-World Hitches | Slow `thin >15 ms` Stalls | Avg Draws |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| Clean P6 Baseline (`settings.ini`) | `18.70 / 18.80` | `53.54 ms` | `12.31 ms` | `47` | `597` | `6183` |
| A/B Scheduling + `thin=3, chunk=512` | `21.27 / 20.90` | `47.67 ms` | `8.35 ms` | `45` | `8` (`-98.7%`) | `4794` |
| A/B + Native Intel XeSS FG (`2x`) | `23.99 / 24.30` *(~48–54 FG)* | `42.53 ms` | `8.18 ms` | `38` | `13` | `4262` |
| **Beer Phase 6 (`v0.7.6` + PGO Zen 2)** | **`24.16 / 24.80`** *(city, `>=25 fps`: 8/16)* | **`41.69 ms`** | **`6.33 ms`** *(`-48.6%`)* | **`13`** *(`-72%`)* | **`6`** *(`-99.0%`)* | `3450` |
| **Beer `v0.7.7` (`6a4f304` + PGO Zen 2)** | **`21.91 / 21.50`** *(steady night hwy; up to `28.70` @ `1766` draws; **`83–88 FG FPS`**)* | **`51.06 ms`** *(incl. spawn)* / **`34.8 ms`** *(hwy)* | **`7.79 ms`** *(`5.6 ms` hwy, `0.00 ms` GPU)* | **`0` PSO drops** | **`making=0`** *(fully warmed)* | `3227` *(peak `5355`)* |

> [!NOTE]
> The Phase 6 daylight city run (`24.16 avg`, `199`-sample driving run `22.98 avg / 31.00 max`) and the `v0.7.7` night highway driving run (`15` steady post-spawn samples from `15.8` @ `4,706` night headlight draws up to **`28.7 FPS / 5.6 ms` prep**, **`83–88 FPS`** displayed under MFG) reflect different scene lighting/draw loads. On `v0.7.7`, VRAM pressure vanished completely even under heavy night streaming.

### 2. `v0.7.7` Memory, BLAS Compaction & DirectStorage Telemetry

| Metric (`bench-p7-final.log`, `make=0`) | Observed Value | Significance |
| :--- | :--- | :--- |
| **VRAM Allocation / Budget** | **`8,258 / 11,340 MiB`** (`3,075 MiB` min headroom) | **`0`** over-target samples, **`0`** evictions, **`0`** refused allocations |
| **DXR BLAS Compaction** | **`3,570` BLAS compacted** (`289 -> 126 MiB`) | **`-56%`** RT acceleration-structure VRAM footprint |
| **DirectStorage Disk Store** | `46,659` entries, `6,075 MiB` (`2,715 / 8,192 MiB` ZLIB cap) | `bad_records = 0`, `torn_index_bytes = 0` |
| **DirectStorage RAM Caches** | `8,192 MiB` BCPack + `4,096 MiB` `libdeflate 1.27` ZLIB | `33,725 MiB` PC RAM still free on 64 GiB host |

### Hardware Ceiling Reality Check

On a 4C/8T Zen 2 CPU, Beer drives host prep down to **`~5.6–7.8 ms`** (`gpu_wait_ms = 0.00 ms`). The remaining **`~32–38 ms`** sits inside the game executable itself (DXR BVH traversal `pid=78`, shadow cascades, dense night lighting, and streaming decompression). With Frame Generation enabled (`2x` Intel XeSS FG or `2x–4x` MFG), actual displayed frame rate reaches **~48–88 FPS** cleanly; breaking past ~30 native FPS in dense downtown requires either Zen 2 FCLK/DDR4 timing tuning or a 6–8 core unified-L3 AM4 CPU (e.g., Ryzen 5 5600 / 5700X3D).

---

## High-RAM & DirectStorage Pipeline

```text
  Disk (.rpf / DirectStorage)
         │
         ├──► Plain ZLIB assets ──► libdeflate 1.27 AVX2 ──► Persistent Disk Store (8 GiB cap) + 4 GiB RAM inflate_cache
         │                                                      (skipped from RamShard so ZLIB is never double-cached)
         └──► BCPack assets     ──► 2+2 workers (CCX1) ───────► 8 GiB CLOCK RamShard in-RAM cache (subtracts from xmem WS)
```

---

## Quick Start (Build, PGO, Launch)

### Prerequisites
- **OS & Hardware:** Windows 10/11 x64, AVX2 CPU (Zen 2+ optimal), NVIDIA RTX or AMD RDNA 2+ GPU (`>= 8 GB` VRAM), Agility SDK `1.620.2` (via upstream runtime downloader).
- **Toolchain (for building):** Rust toolchain (`rust-toolchain.toml`), VS Build Tools (C++ x64 + Windows SDK), DirectX Shader Compiler (`DXC`), LLVM (`llvm-profdata.exe` for PGO).

### 1. Standard Optimized Build (`znver2` + Fat LTO)
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-r3100.ps1
```

### 2. Two-Stage PGO Build (Recommended for Peak Frame Pacing)
```powershell
# Stage A: Build instrumented binary in target\pgo-gen
powershell -ExecutionPolicy Bypass -File .\scripts\build-pgo-r3100.ps1 -Stage Instrument

# Play/drive through dense city & night highways (~2-5 min), then exit cleanly to flush .profraw
# Stage B: Merge profile data into merged.profdata and compile Fat LTO + PGO release binary
powershell -ExecutionPolicy Bypass -File .\scripts\build-pgo-r3100.ps1 -Stage Finalize
```

### 3. One-Time Windows Setup (Optional, Recommended)
Run **`setup-admin-once.cmd`** as Administrator once to configure HAGS (`HwSchMode=2`) and the NVIDIA shader heap profile.

### 4. Launch & Frame Generation
```powershell
set GAME_EXE=X:\Path\To\game_scarlett_master.exe
.\launch-vodka-r3100.cmd
```
- **First launch on `v0.7.7`:** Allow one full warm-up pass so `warm-manifest-v2-*.bin` reaches ~`3.34 MB` (`making=0`) — every subsequent launch enters the world with **`0` shader/PSO stalls**. For instant first-boot exploration at the cost of rare in-world compiles, pass `LARP_LAZY_PIPELINES=1`.
- **Frame Generation Options:**
  - **Native Intel XeSS FG (`2x`)** *(ultra-low jitter on RTX 30 series + DLSS upscaler)*: set `frame_generator = xess`, `frame_generation = 2x` (uses `xess\libxess_fg.dll` + `libxell.dll`).
  - **MFG Unlocker (`2x–4x`, Hotkey `Backspace`):** set `frame_generator = dlss`, `frame_generation = 2x`, `reflex = on`. If enabling standalone XeMFG mode inside MFG Unlocker on RTX 3060, place `libxess_fg.dll` and `libxell.dll` into `target\release\mfg\RTXMFG-XeSS\`.
- **Recommended 4C/8T Settings:**
  ```ini
  console = series-s
  frame_rate = 30
  upscaler = dlss
  upscaler_mode = quality
  frame_generator = xess     ; or dlss with MFG Unlocker
  frame_generation = 2x
  neural_rendering = off
  tree_tessellation_enabled = off
  lod_scale = 0.25
  small_cull_threshold = 2
  crowd_density = 25%
  traffic_density = 25%
  ```

---

## Key Environment Variables

| Variable | Default (`<= 8T` / `>= 48 GiB`) | Description |
| :--- | :--- | :--- |
| `LARP_THIN_THREADS` | `3` on `4C/8T` (`(8, 4)`) | Deferred GPU command-list translator worker count |
| `LARP_THIN_CHUNK` | `512` on `<= 8T` | Words buffered before handing off a translation chunk |
| `LARP_THIN_PRIORITY` | `highest` (`+2`) on `<= 8T` | Translator OS priority (`0/normal`, `1/above`, `2/highest`, `demand`) |
| `LARP_TITLE_PRIORITY_MAX` | `0` (`NORMAL`) on `<= 8T` | Caps guest `SetThreadPriority` escalation (`off` disables) |
| `LARP_BG_CCX` | `1` (dual-CCX Zen 2) | Isolates DirectStorage & in-world PSO compile workers to CCX1 (`4–7`) |
| `LARP_LOD_HOLD` | `1` | Protects `lod_scale`, `lod_metres`, `small_cull_threshold`, `vehicle_lod_bias` from frame-1 resets |
| `LARP_BCPACK_RAM_CACHE_MB` | `8192` (`<= 16384`) | In-RAM CLOCK decoded BCPack asset cache budget (MiB) |
| `LARP_INFLATE_CACHE_MB` | `4096` (`<= 16384`) | In-RAM `libdeflate` ZLIB working set budget (MiB) |
| `LARP_DSTORAGE_WORKERS` | `2` (`+2` burst) | DirectStorage decompression worker thread count |
| `LARP_IN_WORLD_PIPELINE_WORKERS` | `1` on `<= 8T` | Caps in-world pipeline compilation workers once entered |
| `LARP_LIGHTING_SPLIT_4WAY` | `0` (opt-in since `v0.7.7`) | Forces 4-way lighting split; keep `0` unless testing lighting hangs |

> Full deep-dive architecture notes live in **[`README-FORK.md`](README-FORK.md)**. For upstream launcher options, Photo Mode PNG export, HDR, VI-Ultrawide, and native PC controls (`F5`–`F11`), check [`CHANGELOG.md`](CHANGELOG.md).

---

## License & Upstream Credits

**Beer (`beer-r3100`)** and **VODKA** are licensed under **GNU General Public License v3.0 or later ([`LICENSE`](LICENSE))** (`GPL-3.0-or-later`). Binary distributions must provide equivalent access to the exact corresponding source, build scripts, and replacement shaders under GPLv3 section 6.

- **Upstream Base:** [VODKA (`skuza-oss/vodka`)](https://github.com/skuza-oss/vodka) by **skuza** & contributors (`v0.7.7`, commit `6a4f304`).
- **Foundations & Ports:** [VIctory](https://github.com/Marvisak/VIctory), [XCL](https://github.com/ivall/xcl), [CNF-larp-GTA-6](https://github.com/roystonfernz21/CNF-larp-GTA-6), [larpcity/larp](https://github.com/larpcity/larp), [gamingwithhomie/larp](https://github.com/gamingwithhomie/larp), [vodka-rdna](https://github.com/VGLALALA/vodka-rdna), [Darner](https://git.gtahub.st/TrustNo1/Darner), [OceanDrive](https://oceanport.site/SpaYco/OceanDrive), [recompdev/Tequila](https://github.com/recompdev/tequila), **GIMZZY** (`GimzzyLarpSrcV3.0.0`), [VI-Ultrawide](https://github.com/outcome/VI-Ultrawide), and [Universal MFG-Unlocker](https://github.com/dashdogy/MFG-Unlocker).
