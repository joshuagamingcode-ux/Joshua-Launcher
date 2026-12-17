# Third-party notices

Joshua Launcher is GPL-3.0-or-later ([LICENSE](LICENSE)). This file lists what in the
repository, or in a release build, is not the project's own work, and the terms it is under.
The repository holds **no files from the game** and none from Microsoft's console SDKs; what it
may hold is set out in [docs/asset-policy.md](docs/asset-policy.md).

## The engine

This project is built on [larp](https://github.com/gamingwithhomie/larp) v1.1.6 by
gamingwithhomie and contributors, GPL-3.0-or-later, with the work of ReVictory-RDNA3 (the
original project this fork is based on) on top. larp descends from
[VIctory](https://github.com/Marvisak/VIctory) (Marvisak and contributors, GPL-3.0-or-later)
and credits [Darner](https://github.com/tyr0nsur/Darner) and
[XCL](https://github.com/ivall/xcl).

## Files carried in the repository (not covered by the GPL)

| Path | What | Owner and licence |
|---|---|---|
| `crates/joshua-gpu/d3d12ma/D3D12MemAlloc.h`, `.cpp` | D3D12 Memory Allocator | Advanced Micro Devices, Inc., MIT (notice in the files) |
| `crates/joshua-gpu/src/nis/` | NVIDIA Image Scaling SDK 1.0.3 (sharpening) | NVIDIA Corporation, MIT ([nis/LICENSE.txt](crates/joshua-gpu/src/nis/LICENSE.txt)) |
| `crates/joshua-formats/src/bcpack-tables.bin` | Constant tables of the BCPack texture-compression format | Not the project's work; part of the format, kept by the owner's decision (2026-11-23, [docs/asset-policy.md](docs/asset-policy.md)). The GPL does not cover it |
| `apps/joshua-launcher/assets/background.jpg` | Launcher artwork | From upstream [ReVIctory](https://github.com/ReTerryDavis/ReVIctory), recorded there as not from the game |

## Compiled into the program from source

| Crate | What | Owner and licence |
|---|---|---|
| `mimalloc` 0.1.52 (bundles mimalloc 3.3.2) | The program's Rust allocator (`apps/joshua-launcher/src/main.rs`), larp's choice since v1.2: per-thread heaps, so the shader-translation and recording threads do not queue on the system heap's lock. The title's own `malloc`, the graphics runtime and the driver keep the system heaps | Microsoft Corporation (mimalloc) and the crate's authors, MIT |

## Files packed into a release build

A release `JoshuaLauncher.exe` carries these (compressed) and writes them beside itself at
start; they are not in the repository. Anyone redistributing a release redistributes them too
and must keep these notices with it.

| Folder | What | Owner and licence |
|---|---|---|
| `D3D12\` | Microsoft D3D12 Agility SDK 1.620 runtime (`D3D12Core.dll`, `d3d12SDKLayers.dll`) | Microsoft Corporation, redistributable under the Agility SDK's licence (NuGet `Microsoft.Direct3D.D3D12`) |
| `fsr\` | AMD FidelityFX SDK redistributables (loader, FSR upscaler, frame generation) | Advanced Micro Devices, Inc., MIT |
| `dlss\` | NVIDIA NGX DLSS runtimes (`nvngx_dlss.dll`, `nvngx_dlssd.dll`, `nvngx_dlssg.dll`), used only on NVIDIA RTX GPUs | NVIDIA Corporation, NVIDIA RTX SDKs licence (<https://github.com/NVIDIA/DLSS/blob/main/LICENSE.txt>); object code only, NVIDIA's terms, not the GPL, apply to them |
| `shader-replace\` | larp's replacement shaders, compiled | larp's authors, GPL-3.0-or-later; translations of the game's programs, so kept out of the repository |
| `mods\JoshuaMenu.asi`, `mods\ViceHook.dll`, `mods\JoshuaMenu\` | Joshua Menu: adaptation of Bogdy Menu 1.0.0 by ByBogdy (based on Kerosene by ACDevkit and contributors) using ViceHook by 0x000NULL (built from the ViceHook larp-support branch); theme, branding and Spanish/English default adapted for Joshua Launcher. Source kept outside the repository in `joshua-menu\`; compiled with MSVC. | MIT (Bogdy Menu, Kerosene and ViceHook). Licence and notice texts are kept with the source and packed in `mods\JoshuaMenu\licenses\` (`BogdyMenu-LICENSE.txt`, `BogdyMenu-NOTICE.txt`, `ViceHook-LICENSE.txt`, `ViceHook-NOTICE.md`, `NOTICE-THIRD-PARTY.txt` and `NOTICE-SOURCES.txt`). |

## Code ported or adapted from other projects

Notices are also kept in the files named.

| Source | Licence | Where |
|---|---|---|
| FFmpeg `libavcodec/wmaprodec.c`, `wmaprodata.h` | LGPL-2.1-or-later, used under GPL-3.0-or-later | `crates/joshua-formats/src/xma.rs`, `xma/tables.rs` |
| AMD addrlib (Mesa `src/amd/addrlib`) | MIT, © Advanced Micro Devices, Inc. | `crates/joshua-formats/src/texture.rs` |
| Mesa `src/amd/compiler/aco_opcodes.py` (opcode names) | MIT, © 2018 Valve Corporation | `crates/joshua-shader/src/gfx10/opcodes.rs` |
| ReVictory-RDNA3's launcher, overlay, cheats and tools (its contributors) | GPL-3.0-or-later | `apps/joshua-launcher/src/launcher*`, `support/`, `crates/joshua-gpu/src/rv*`, `crates/joshua-hle/src/rv*` |
| [iceboerg00/larp-amd](https://github.com/iceboerg00/larp-amd) via VIctory Bogdy 2.4.0: comparison-sampler reduction fix (`LARP_CMP_SAMPLER_FIX`) | GPL-3.0-or-later | `crates/joshua-shader/src/emit/mod.rs`, `crates/joshua-gpu/src/shader_cache.rs` |
| larp-amd lineage via VIctory Bogdy 2.4.0: 16-bit depth bias scaling for the 24-bit host stand-in (`LARP_D16_BIAS`) | GPL-3.0-or-later | `crates/joshua-gpu/src/pipeline/host.rs` |
| iceboerg00/bogdy-amd 5414ec2 and LeagueRaINi's bogdy-amd #1026, via VIctory Bogdy 2.4.0: branch on plain conditions for the shadow classifier (`LARP_AMD_PLAIN_BRANCHES`) | GPL-3.0-or-later | `crates/joshua-shader/src/emit/bitcode/opt.rs`, `crates/joshua-shader/src/lib.rs`, `crates/joshua-gpu/src/shader_cache.rs` |
| lemonteaau's iceboerg00/bogdy-amd #209 via bogdy-rdna 1d86ea3 and VIctory Bogdy 2.4.0: Radeon constant-buffer sentinel in the heap stride table and raw-load guard (`LARP_AMD_CBV_SENTINEL`) | GPL-3.0-or-later | `crates/joshua-shader/src/emit/lower.rs`, `crates/joshua-shader/src/emit/shader.rs`, `crates/joshua-shader/src/lib.rs`, `crates/joshua-gpu/src/descriptor/host.rs`, `crates/joshua-gpu/src/shader_cache.rs` |
| VIctory Bogdy 2.4.0: write-watch chunk marks and cold skip of unchanged 2 MiB chunks in host-copy refreshes (`LARP_COLD_SKIP`) | GPL-3.0-or-later | `crates/joshua-gpu/src/shadow.rs`, `crates/joshua-gpu/src/shadow/cold_skip.rs`, `crates/joshua-gpu/src/watch.rs`, `crates/joshua-gpu/src/host.rs` |
| VIctory Bogdy 2.4.0: optional skip of empty draws, dispatches and mesh dispatches on AMD (`LARP_SKIP_EMPTY_DRAWS`) | GPL-3.0-or-later | `crates/joshua-gpu/src/emptywork.rs`, `crates/joshua-gpu/src/draw.rs`, `crates/joshua-gpu/src/host.rs`, `crates/joshua-gpu/src/lib.rs` |
| VIctory Bogdy 2.4.0: killed pixel lanes going on until the export keeping their quad partners (`LARP_KILLS_GO_ON`) and the AMD hang guard (`LARP_AMD_HANG_GUARD`) | GPL-3.0-or-later | `crates/joshua-shader/src/emit/mod.rs`, `crates/joshua-shader/src/emit/lower.rs`, `crates/joshua-shader/src/lib.rs`, `crates/joshua-gpu/src/host.rs`, `crates/joshua-gpu/src/shader_cache.rs` |
| lemonteaau's iceboerg00/bogdy-amd #209 via bogdy-rdna 1d86ea3 and VIctory Bogdy 2.4.0: Radeon view-slot hold across the `slotfree` wait (`LARP_AMD_SLOT_HOLD`) | GPL-3.0-or-later | `crates/joshua-gpu/src/slotfree.rs`, `crates/joshua-gpu/src/descriptor.rs`, `crates/joshua-gpu/src/descriptor/host.rs`, `crates/joshua-gpu/src/draw.rs` |
| skuza-oss/vodka PR #1578 (hodenbaer; larp b43e9f4e) via VIctory Bogdy 2.4.0: secondary console LOD bias added to the sampler's primary bias | GPL-3.0-or-later | `crates/joshua-gpu/src/sampler.rs` |
| VIctory Bogdy 2.4.0: opt-in LOD bias offset and minimum anisotropy for title samplers (`LARP_MIP_BIAS`, `LARP_ANISOTROPY`) | GPL-3.0-or-later | `crates/joshua-gpu/src/sampler.rs`, `crates/joshua-gpu/src/descriptor/host.rs` |
| VIctory Bogdy 2.4.0 (from upstream larpcity/larp #2563): live crowd and traffic density hooks (`LARP_CROWD_DENSITY`, `LARP_TRAFFIC_DENSITY`) | GPL-3.0-or-later | `crates/joshua-hle/src/population.rs`, `crates/joshua-hle/src/lib.rs`, `crates/joshua-hle/src/settings.rs`, `crates/joshua-hle/src/settings/look.rs`, `crates/joshua-game/src/hooks.rs`, `crates/joshua-game/src/settings.rs`, `apps/joshua-launcher/src/hooks.rs`, `apps/joshua-launcher/src/run.rs`, `docs/environment-variables.md` |
| Darner `crates/darner-shader/src/emit/postfx.rs`, `darner-gpu` `shader_cache` (via VIctory Bogdy 2.4.0; original matchers by TrustNo1 / vIda, the vignette from a VIctory-MTrv0-Ultra build, the gradient after ZiZc3's VI-Patch "No Dark Edges"): screen effects left out at the settings' request (`LARP_DEPTH_OF_FIELD`, `LARP_VIGNETTE`, `LARP_DARK_EDGES`, `LARP_HEAT_HAZE`) | GPL-3.0 / GPL-3.0-or-later | `crates/joshua-shader/src/lib.rs`, `crates/joshua-shader/src/emit/postfx.rs`, `crates/joshua-shader/src/emit/mod.rs`, `crates/joshua-gpu/src/shader_cache.rs`, `crates/joshua-gpu/src/shader_replace.rs`, `crates/joshua-game/src/settings.rs`, `crates/joshua-hle/src/settings.rs`, `docs/environment-variables.md` |
| VIctory Bogdy 2.4.0 (from upstream larp 3f516a15, #6026 and #6271): zeros for pooled textures the title discards (the alias pool's textures are cleared or copied with zeros when taken into use out of the undefined layout with discard) | GPL-3.0-or-later | `crates/joshua-gpu/src/barriers.rs`, `crates/joshua-gpu/src/poolheap.rs`, `crates/joshua-gpu/src/resource.rs` |
| VIctory Bogdy 2.4.0 (from upstream larp fad4e5d2, #6555): streaming loads for unsent mip reads from upload memory, keeping the submitted texture readable across compaction until its replacement copy is sent | GPL-3.0-or-later | `crates/joshua-gpu/src/mips.rs` |
| VIctory Bogdy 2.4.0: replacement shader set refreshed from its `shaders/replace-amd` HLSL (compiled with DXC, kept in the external bundle, not in this repository), the `shadow-merge` local RT shadow tile variant (`LARP_SHADOW_TILE_MERGE`; skuza-oss/vodka PR #2460 by hodenbaer), and the stripped final-composite forms (`postfx/no-vignette`, `postfx/no-dark-edges`, `postfx/no-both`) compiled from its final-composite replacement HLSL; plus the optimized replacements of its upstream `shaders/replace` set (structured `CS_ShadowRenderTiledCascades` port with `[WaveSize(32)]` added for Radeon, screen-space GI probes, temporal GI, material masks, deferred PBR / terrain / foliage / hair / DoF composite shaders, cloud and froxel passes, raster classification and ped mesh variants; the 4 tiled-lighting vertex replacements use `tiled_light_rect.hlsli` adapted to this layer's rectangle geometry stage, `vid / 3` instead of `vid / 6`) | GPL-3.0-or-later | `shader-replace/` (bundle), `crates/joshua-gpu/src/shader_replace.rs` |
| larpcity/bogdy #4123 (oVolkra, garlique; upstream #991 and #3845) via VIctory Bogdy 2.4.0: thick 3D texture layouts repeat the whole mip chain in each depth slab | GPL-3.0-or-later | `crates/joshua-formats/src/texture.rs` |

## Libraries

Rust crates come from crates.io under their own licences (listed in `Cargo.lock`), among them
[egui](https://github.com/emilk/egui) (MIT OR Apache-2.0) for the F1 drawer, `windows` /
`windows-sys` (MIT OR Apache-2.0), `zlib-rs` (Zlib) and `blake3` (CC0-1.0 OR Apache-2.0).

## Open licence questions

- **NVIDIA's RTX SDKs licence** forbids using the SDK in a way that would subject it to an
  open-source licence. The NGX DLLs are separate, dynamically loaded files under NVIDIA's own
  terms, but a GPL program shipping them has not been confirmed with NVIDIA.
