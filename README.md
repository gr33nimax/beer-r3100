# beer-r3100

A lean, single-branch build of **[Tequila v0.8.1](https://github.com/recompdev/tequila)** (`7a1051a`) compiled natively for **AMD Zen 2 (`znver2`)** and tuned for **4-core / 8-thread CPUs** (specifically Ryzen 3 3100 + RTX 3060 12 GB).

Includes both rendering engines in one build:
- **`native` (default in `launch-tequila-r3100.cmd`)** — direct D3D12 PC renderer from Tequila `v0.8.1` (`native/`), built with `-C target-cpu=znver2` and Fat LTO.
- **`classic`** — the translated D3D12 compatibility runtime with Zen 2 `thin.rs` scheduler defaults and `beer_hooks.rs` CPU hooks for retail `1.0.2.1`.

> **License:** GPL-3.0-or-later ([LICENSE](LICENSE)). Full upstream and contributor credits are in [ATTRIBUTION.md](ATTRIBUTION.md) (built on [recompdev/tequila](https://github.com/recompdev/tequila), Hustler, Darner, LarpSandwich Native, and earlier VODKA/Beer work).
>
> **No game files, copyrighted assets, shader packs, or proprietary GPU runtime DLLs are included in this repository.**

---

## What Changed vs. Upstream Tequila v0.8.1

| File | Change | Applies to |
| --- | --- | --- |
| `apps/larp/src/beer_hooks.rs` (+ calls in `main.rs`, `run.rs`, `hooks.rs`) | Retail `1.0.2.1` (`b99f876b…`) 4C/8T CPU hooks: `sysDependencyScheduler` pool sizing (`4,2`), subrender spin cap, tree screen-pixel cull, reactive sync wake, RT BVH / paraboloid / shadow cascade / reflection sky cadence controls, and opt-in adaptive CPU budget (`LARP_BEER_ADAPTIVE=1`) | `classic` |
| `crates/larp-gpu/src/list/thin.rs` | Zen 2 / `<= 8T` scheduler defaults: `3` translator threads on `4C/8T` (`(8, 4)`), `chunk = 512` words, `PriorityMode::Highest` (`+2`, no demotion/sleep-lower), while preserving env overrides and `> 8T` behavior | `classic` |
| `scripts/build-tequila-r3100.ps1` | Builds `native/tequila_native.dll`, `native/tequila-native.exe`, and `tequila.exe --features native-pack` sequentially with `-C target-cpu=znver2`, Fat LTO (`codegen-units=1`), Agility SDK `1.620.2` SHA-256 verification, optional `-PipelineList` embedding, and `shader-replace` staging | Build |
| `launch-tequila-r3100.cmd` | Launcher wrapper supporting `native` (default) and `classic` modes, local runtime auto-detection (`dlss`, `streamline`, `mfg`, `fsr`, `xess`), Zen 2 env defaults, and shared `ACache\larp-cache` | Run |

`apps/larp/src/subrender.rs` is kept unmodified because upstream Tequila `v0.8.1` already leaves worker count at the title's native `5` on CPUs with `< 16` logical threads.

---

## Requirements

- **OS:** Windows 10/11 x64
- **GPU:** NVIDIA RTX recommended (AMD Radeon and Intel Arc are early support in upstream Tequila `v0.8.x`)
- **Toolchain:** Rust `1.88+` (`x86_64-pc-windows-msvc`), LLVM/Clang, Windows SDK (`dxc.exe`)
- **D3D12 Agility SDK `1.620.2`:** `D3D12Core.dll` (SHA-256 `70A6D47D335B4A15180544C01A35B84474522A369DC582D85FE057313A3AEAA0`) placed at `D3D12\D3D12Core.dll` or `target\release\D3D12\D3D12Core.dll` (or passed via `-D3D12Core`)
- **Optional runtime folders** (placed in `target\release\`): `dlss\`, `dlss-int8\`, `streamline\`, `mfg\`, `fsr\`, `xess\`, `mods\`

---

## Build

```powershell
# Full release build (znver2, Fat LTO, codegen-units=1)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-tequila-r3100.ps1 -Lto fat

# Embed a carried VICPSOS1 pipeline list (recommended for smoother first native run)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-tequila-r3100.ps1 -Lto fat -PipelineList target\release\native\render.pipelines

# Faster iteration build
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-tequila-r3100.ps1 -Lto thin
```

Outputs:
- `target\release\tequila.exe` (classic engine + embedded `native` artifacts and `D3D12Core.dll`)
- `target\release\native\tequila_native.dll` & `tequila-native.exe`
- `target\release\native\D3D12\D3D12Core.dll`
- `target\release\shader-replace\` (compiled replacements, retired entries excluded)

Tests for the modified scheduler:

```powershell
cargo test --locked -p larp-gpu --lib thin::scheduler_tests
```

---

## Run

```cmd
:: Native PC renderer (default)
launch-tequila-r3100.cmd

:: Classic renderer with Zen 2 thin.rs defaults and beer_hooks
launch-tequila-r3100.cmd classic

:: Explicit game executable path
launch-tequila-r3100.cmd native "D:\path\to\game_scarlett_master.exe"
```

### First Run (`native`)

- On the first launch, Tequila builds `native\render.pack` from your own copy of the game and compiles the pipeline list (`render.pipelines`). Nothing is written to the game directory.
- Upgrading from `v0.7.x` to `v0.8.x` triggers a one-time `render.pack` rebuild; existing saves, `settings.ini`, `bindings.ini`, and mods are preserved.
- If the native renderer cannot start (for example, mismatched game build hash), Tequila falls back to `classic` and logs the reason.

---

## Key Environment Variables

| Variable | Default in `launch-tequila-r3100.cmd` | Notes |
| --- | --- | --- |
| `LARP_ENGINE` | `native` (or `classic`) | Selects renderer engine |
| `LARP_RESOLUTION` | `1920x1080` | Output resolution |
| `LARP_SL_BUFFERS` | `3` | Streamline buffer count |
| `LARP_THIN_THREADS` | `3` | Classic command-list translator threads |
| `LARP_THIN_PRIORITY` | `highest` | `normal`, `demand`, `above_normal`, or `highest` (`+2`) |
| `LARP_THIN_CHUNK` | `512` | Words per translator handoff chunk |
| `LARP_BEER_DEP_WORKERS` | `4,2` | `sysDependencyScheduler` pool worker counts (`classic`) |
| `LARP_BEER_REACTIVE_SYNC` | `1` | Reactive sync wake hook (`classic`) |
| `LARP_BEER_SUBRENDER_SPIN_CAP` | `31` | Subrender spin cap (`classic`) |
| `LARP_BEER_TREE_SCREEN_CULL` | `2.5` | Minimum screen-space tree size (`classic`) |
| `LARP_BEER_RT_BVH_CADENCE` | `1` | RT BVH update cadence (`1` = every frame) |
| `LARP_BEER_RT_BVH_SKIN_CAP` | `48` | Max skinned BLAS updates per frame |
| `LARP_BEER_SHADOW_CASCADE_CADENCE` | `1,1,1,1` | Shadow cascade cadence (`classic`) |
| `LARP_BEER_PARABOLOID_CADENCE` | `1` | Local paraboloid shadow cadence (`classic`) |
| `LARP_BEER_REFL_SKY_CADENCE` | `1` | Reflection/sky cubemap cadence (`classic`) |
| `LARP_BEER_ADAPTIVE` | `0` | Adaptive CPU budget governor (`1` to enable, `classic`) |

---

## Keeping Up With Upstream Tequila

This repository keeps a single branch (`main` on `beer`, tracking local `r3100`) on top of `recompdev/tequila` (`upstream`):

```powershell
git fetch upstream --tags
git rebase --onto vX.Y.Z <previous-upstream-tag> r3100
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-tequila-r3100.ps1 -Lto fat -PipelineList target\release\native\render.pipelines
```

See [CHANGELOG.md](CHANGELOG.md) for upstream Tequila release notes and [native/docs/PC_RENDER.md](native/docs/PC_RENDER.md) for native renderer internals.
