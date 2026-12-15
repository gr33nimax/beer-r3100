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
- **Subrender & Thin-List scheduling** (`apps/larp/src/subrender.rs`, `crates/larp-gpu/src/list/thin.rs`): keeps `6` subrender recording workers on `<= 12T` so 4-way Lighting Split and Phase 11 Split stay active while keeping `fast_pop` and `a2_first` ON; keeps `LARP_DEFER_LISTS` ON with `2` thin workers + `chunk=1024` + 8-entry MRU ref ring on `<= 8T` to overlap DX12 translation with game recording without core oversubscription.
- **Pipeline & Shadow workers** (`crates/larp-gpu/src/pipeline/make.rs`, `crates/larp-gpu/src/shadow.rs`): caps `in_world_requested_cap()` to `1` on `<= 8T` with foreground priority inheritance (`wait_for`) so `pso_wait_ms` never starves behind background threads; uses `1` `larp-wide` shadow worker on `<= 8T`; keeps `PreloadNoDepthMode::Auto` / `Retention::Default` for fast ~38s warm boots while disabling `shed_dxil` on `>= 48 GiB` RAM.
- **NVIDIA DXCache trim** (`crates/larp-gpu/src/drivercache.rs`): skips automatic DXCache working-set trimming on `>= 48 GiB` RAM.

### 2. Host Submission (`prep_ms`) Hot-Path Reduction
- **Sendprep** (`crates/larp-gpu/src/host/sendprep.rs`): defaults OFF on `<= 8T` when frame prep is CPU-bound.
- **Pending handle close cap & write ranges** (`crates/larp-gpu/src/host.rs`): caps per-frame `pending_close` to `4` on `<= 8T`; replaces $O(R^2)$ range dedup with sort+dedup above 8 entries; guards empty `PLANNED` TLS checks.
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
| `LARP_DEFER_LISTS` | `1` (2 workers on `<= 8T`) | Deferred command-list recording |
| `LARP_THIN_CHUNK` | `1024` on `<= 8T` | Thin-list worker chunk size |
| `LARP_SUBRENDER_WORKERS` | `6` on `<= 12T` | Subrender recording threads (keeps splits active) |
| `LARP_SUBRENDER_FAST_POP` | `1` | Fast subrender queue pop |
| `LARP_SUBRENDER_A2_FIRST` | `1` | Prioritise secondary subrender pass |
| `LARP_IN_WORLD_PIPELINE_WORKERS` | `1` on `<= 8T` | Background PSO compile workers in-world |
| `LARP_SENDPREP` | `0` on `<= 8T` | Asynchronous send-prep thread |
| `LARP_DRIVER_CACHE_TRIM` | `0` on `>= 48 GiB` | Trim NVIDIA DXCache working set |
| `LARP_ARENA_KEEP` | `2048` MiB on `>= 48 GiB` | Warm GPU pager arena cache budget |
| `LARP_ADAPTIVE_MIP_LIMITS` | `1` on `<= 8T` | Adaptive mip streaming limits |
| `VODKA_BATCH_DETILE` | `1` | Batched GPU detile dispatch |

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
