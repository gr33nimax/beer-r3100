# VODKA — Ryzen 3 3100 / Zen 2 / High-RAM Fork (`vodka-r3100`)

CPU-focused optimization fork of [VODKA](https://github.com/...) (`upstream-v0.7.5`, commit `926b76c`), licensed under **GPL-3.0-or-later** (see [`LICENSE`](LICENSE)).

Every optimization in this fork is **hardware-adaptive** (triggered automatically on `<= 8` logical threads, dual-CCX cache domains, `>= 32/48 GiB` RAM, or `>= 9 GiB` VRAM) and **environment-overridable** so stock defaults remain intact via env vars.

## Target Bottleneck Profile

Measured on AMD Ryzen 3 3100 (4C/8T, Zen 2, 2+2 dual-CCX), 64 GiB DDR4, RTX 3060 12 GiB, DRAM-less SATA SSDs:
- Primary bottleneck was CPU frame prep (`thin_wait_ms` ~33 ms median + `prep_ms` ~14 ms median, while `gpu_wait_ms` was ~0 ms).
- Secondary bottleneck was DRAM-less SATA SSD read/write contention + small RAM caches causing streaming hitches while driving.

## Key Changes

### 1. CPU Threading, Dual-CCX Affinity & `<= 8T` Scheduling
- **Zen 2 Dual-CCX placement** (`crates/larp-hle/src/modules/placement.rs`, `crates/larp-gpu/src/host.rs`): detects equal-sized L3 cache domains via `GetLogicalProcessorInformationEx` without setting `background_ecores_count() > 0` (preserving 2-worker `dstorage` CPU limits). Places background helpers (`dstorage store`, `larp-reaper`, `Mip`/`Ahead` streaming workers, relay helpers) onto the secondary CCX and sets `SetThreadIdealProcessor` for frame/GPU relay threads on the primary CCX.
- **Allocator commit tuning** (`apps/larp/src/main.rs`): uses `MI_OPTION_PURGE_DELAY = 5000` and `MI_OPTION_PAGE_COMMIT_ON_DEMAND = 0` on `>= 32 GiB` hosts to avoid 200 ms `VirtualFree`/zero-page fault churn.
- **Subrender & Thin-List scheduling** (`apps/larp/src/subrender.rs`, `crates/larp-gpu/src/list/thin.rs`): keeps `6` subrender recording workers on `<= 12T` so Lighting Split (defaulting to 3-way instead of 4-way on `<= 8T` to avoid oversubscription) and Phase 11 Split stay active while keeping `fast_pop` and `a2_first` ON; optimizes `LIGHT_SYNC` with an atomic `LIGHT_WAITERS` counter + 32-step spin loop; defaults `LARP_DEFER_LISTS` ON with `3` thin workers (`LARP_THIN_PRIORITY=above_normal`), `chunk=384` + 8-entry MRU ref ring on `<= 8T`.
- **HLE Audio, Input & Relay Core Spreading** (`crates/larp-hle/src/modules/placement.rs`, `audio.rs`, `apu/workers.rs`, `gameinput.rs`, `gameinput/{sdl,haptics,mnk}.rs`): spreads `prefer_primary_ccx()` relay threads across physical CCX0 cores (`0, 2, 1, 3`); caps XMA/APU to `1` worker on `<= 8T` (4 ms XMA active rest) isolated to secondary CCX (`bind_background_ecores`); replaces 244-key `0x08..=0xFE` Win32 `GetAsyncKeyState` scan with a compact `KEYBOARD_VKS` table; throttles SDL hotplug polling (`500 ms`) & idle sleep (`250 ms` without pad / `4 ms` with pad); activates DualSense `haptics` ring capture only when USB 4-channel endpoint plays; deduplicates idle `bindings.ini` reads with metadata checks while preserving two-read debounce; backs off idle rumble polling to `64 ms`.
- **Pipeline, Shadow & RT Hot Paths** (`crates/larp-gpu/src/pipeline/make.rs`, `pipeline/host.rs`, `shadow.rs`, `rt.rs`, `draw.rs`): caps `in_world_requested_cap()` to `1` on `<= 8T` with foreground priority inheritance (`wait_for`); uses `2` `larp-wide` shadow workers on `<= 8T`; batches RT header (`24B`) and geometry (`56B`) VEH reads (`5->1` and `10->1`); caches `GetRaytracingAccelerationStructurePrebuildInfo` per thread across BLAS/TLAS refits without cloning geometries on hit; precomputes `HostPipeline` bind flags (`any_lists`, `any_promoted_*`), skips duplicate `seen.textures_now`, and skips `bump_indirect_epoch` on read-only/image-only compute dispatches.
- **NVIDIA DXCache & PGO Lifecycle Flush** (`crates/larp-gpu/src/drivercache.rs`, `crates/larp-hle/build.rs`, `lifecycle.rs`): skips automatic DXCache working-set trimming on `>= 48 GiB` RAM; flushes LLVM `.profraw` via `__llvm_profile_write_file()` inside `lifecycle::end()` before `TerminateProcess` when built with `-C profile-generate`.

### 2. Host Submission (`prep_ms`) Hot-Path Reduction & Baked `<= 8T` Flags
- **Submit-ahead, One-Queue & Heap Scatter** (`crates/larp-gpu/src/submitahead.rs`, `queues.rs`, `host.rs`, `sparse.rs`, `staging.rs`, `resource/texture_at_cache.rs`): defaults `LARP_SUBMIT_AHEAD=1`, `LARP_ONE_QUEUE=1`, `LARP_MMCSS_RELAY=1`, and `LARP_RT_WHOLE=1` (on `<= 8T` + `>= 10 GiB` VRAM) plus `LARP_HEAP_SCATTER=1`, `LARP_TEXTURE_AT_CACHE=1`, and `LARP_UPLOAD_TAILS=1` (all env-overridable).
- **Single Copy-Queue Drain & Pending Close** (`crates/larp-gpu/src/host.rs`): skips speculative early copy-queue drain/signal when `effective_frame_threads() <= 8` (draining once in the late pass); sets `pending_close_limit()` to `0` when thin lists are active on `<= 8T`; deduplicates consecutive identical `defer_gpu_write` entries; replaces $O(R^2)$ range dedup with sort+dedup above 8 entries; guards empty `PLANNED` TLS checks.
- **Lock-free region lookups & small buffers** (`crates/larp-gpu/src/regions.rs`, `shadow.rs`, `watch.rs`, `draw.rs`, `heapfeed.rs`, `renderopt.rs`, `descriptor/stage.rs`): lock-free snapshots for `in_wc_heap` / `meets_wc_heap` / `in_coherent`, `FastSet`/`FastMap` in `shadow.rs`, TLS vector reuse in `watch.rs`, `SmallVec<[u32; 16]>` in `draw.rs`, tighter `writers_done` spin bound (`16`), and striped descriptor sweep / view mirror / release-held defaults ON.

### 3. 64 GiB RAM Exploitation & Streaming
- **Working-set accounting** (`crates/larp-hle/src/modules/xmem.rs`): subtracts emulator-managed RAM layer caches from `XMemGetWorkingSetStatistics` so the title never sees emulator caches eat into console memory headroom.
- **BCPack RAM cache & SATA SSD write coalescing** (`crates/larp-hle/src/modules/dstorage/store.rs`): 16-shard CLOCK `RamCache` (`LARP_BCPACK_RAM_CACHE_MB`, default `8192 MiB` on `>= 48 GiB`), RAM-first lookup + disk promotion, background I/O priority (`THREAD_MODE_BACKGROUND_BEGIN`), and single coalesced `write_all_at` per batch.
- **Inflate cache & DStorage lock-free guard** (`crates/larp-hle/src/modules/dstorage/inflate_cache.rs`, `dstorage.rs`): `4096 MiB` inflate cache on `>= 48 GiB` (`16384` entries, `16 MiB` max record) and `RAW_ADDR_IN_FLIGHT` RAII fast-path.
- **GPU Pager, Mips & Batch Detile** (`crates/larp-gpu/src/pager.rs`, `mips.rs`, `texevents.rs`, `detile_gpu.rs`, `apps/larp/src/hooks.rs`): fixes `LARP_ARENA_KEEP` clamping, raises `WARM_CAP_NORMAL` to `2048 MiB` on `>= 48 GiB`, raises `kept_limit` (`1536 MiB` on `>= 9 GiB` VRAM), `POOL_BYTES` (`256 MiB`), `STAGED_MAX` (`512 MiB`), defaults `VODKA_BATCH_DETILE` and `LARP_ADAPTIVE_MIP_LIMITS` ON, and lowers streaming worker priority (`BELOW_NORMAL`).

## Environment Variables (New / Updated Defaults)

| Variable | Default on 8T / >=48 GiB | Description |
| --- | --- | --- |
| `LARP_BCPACK_RAM_CACHE_MB` | `8192` (`2048` on >=32 GiB, `0` below) | In-RAM BCPack cache budget in MiB |
| `LARP_DEFER_LISTS` | `1` (3 workers on `<= 8T`) | Deferred command-list recording |
| `LARP_THIN_CHUNK` | `384` | Thin-list worker chunk size |
| `LARP_THIN_PRIORITY` | `above_normal` on `<= 8T` | Translator thread priority mode |
| `LARP_SUBMIT_AHEAD` | `1` on `<= 8T` (when `late`) | Offload D3D12 `ExecuteCommandLists` submission |
| `LARP_ONE_QUEUE` | `1` on `<= 8T` | Route compute queue to graphics host queue (no cross-queue waits) |
| `LARP_HEAP_SCATTER` | `1` | GPU compute scatter for descriptor heaps |
| `LARP_RT_WHOLE` | `1` on `<= 8T` + `>= 10 GiB` VRAM | Whole RT buffers instead of tiled |
| `LARP_TEXTURE_AT_CACHE` | `1` | Bounded per-thread placed texture lookup cache |
| `LARP_UPLOAD_TAILS` | `1` | Tail reuse in staging upload arenas |
| `LARP_MMCSS_RELAY` | `1` on `<= 8T` | Windows MMCSS `"Games"` boost for relay/land threads |
| `LARP_LIGHTING_SPLIT_4WAY` | `0` on `<= 8T` (`3-way` active) | Avoids 4th lighting thread oversubscription on 4C/8T |
| `LARP_SUBRENDER_WORKERS` | `6` on `<= 12T` | Subrender recording threads (keeps splits active) |
| `LARP_SUBRENDER_FAST_POP` | `1` | Fast subrender queue pop |
| `LARP_SUBRENDER_A2_FIRST` | `1` | Prioritise secondary subrender pass |
| `LARP_IN_WORLD_PIPELINE_WORKERS` | `1` on `<= 8T` | Background PSO compile workers in-world |
| `LARP_SENDPREP` | `0` on `<= 8T` | Asynchronous send-prep thread |
| `LARP_DRIVER_CACHE_TRIM` | `0` on `>= 48 GiB` | Trim NVIDIA DXCache working set |
| `LARP_ARENA_KEEP` | `2048` MiB on `>= 48 GiB` | Warm GPU pager arena cache budget |
| `LARP_ADAPTIVE_MIP_LIMITS` | `1` on `<= 8T` | Adaptive mip streaming limits |
| `VODKA_BATCH_DETILE` | `1` | Batched GPU detile dispatch |

## Measured Benchmarks (Ryzen 3 3100 + RTX 3060 12 GB + 64 GB RAM, 1920x1080 DLSS Quality + 2x FG + RT ON)

| Build Stage | All In-World Native FPS (avg / med) | Effective Output w/ 2x FG | Frame Time (med) | `prep_ms` (med) | Steady Cell (`3k-5k` draws) |
| --- | --- | --- | --- | --- | --- |
| Stock Baseline (user-reported before fork) | 20–26 (FG broken) | 20–26 FPS | — | — | — |
| v1 Initial (`ef7e9bb`) | 19.60 / 19.8 | ~39.6 FPS | 50.6 ms | 10.1 ms | 19.4 / 19.5 FPS (`54.91 ms` avg) |
| v1 Tuned Stage 0 (`a7a2027`) | 22.10 / 22.4 | ~44.8 FPS | 45.4 ms | — | — |
| v2 Code + PGO + `nvprofile` (v1 `settings.ini`) | 22.34 / 22.40 | ~44.8 FPS | 44.65 ms | 8.15 ms | 22.47 / 22.50 FPS (4k–5k draws) |
| **v2 Final (Code + PGO + `nvprofile` + Max-CPU `settings.ini`)** | **24.39 / 23.40** (peaks **39.5**) | **~47–49 FPS** (peaks **79 FPS**) | **42.80 ms** | **7.45 ms** | **23.68 / 24.10 FPS** (`42.10 ms`) |

## Quick Start

1. **Build** (`target-cpu=znver2` + Fat LTO + `shader-replace` staging):
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\build-r3100.ps1
   ```
2. **One-time Admin Setup** (NVIDIA shader heap profile + explicit HAGS):
   Run `setup-admin-once.cmd` as Administrator once (reboot if `HwSchMode` changed).
3. **Launch** (`Series S + DLSS Quality + 2x FG`, stages all local runtimes):
   Run `launch-vodka-r3100.cmd`. Logs are written to `%LOCALAPPDATA%\larp\vodka-r3100-last-run.log`.
4. **Optional 2-Stage PGO**:
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\build-pgo-r3100.ps1 -Stage Instrument
   # Launch via launch-vodka-r3100.cmd, drive through the city for 2-3 minutes, exit cleanly
   powershell -ExecutionPolicy Bypass -File .\scripts\build-pgo-r3100.ps1 -Stage Finalize
   ```
