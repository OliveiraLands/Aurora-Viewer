# Android Vulkan (`Mali-G615`) `VK_ERROR_DEVICE_LOST` Diagnosis & Test Log

This document records the exact hardware profile, offline reproduction steps, already-executed bisect tests (so they are never repeated unnecessarily on this device), and the prioritized next steps for resolving Android Vulkan `GPU device lost` faults on Arm Mali GPUs.

---

## 1. Target Hardware & Environment

- **Device:** Motorola Edge 60 Pro (`motorola_edge_60_pro`, board `mt6897`)
- **GPU:** `ARM Mali-G615 MC6` (Valhall)
- **Vulkan Driver:** `Mali-G615 MC6 v1.r44p1-01eac0.999bbcba36b4ca04774e2b05d5802dc0`
- **Reported Memory:** `100 MB dedicated + 11402 MB shared`
- **Descriptor Limits:** `500000` in an array, `49992` sampled per stage, `512` (desktop) / `128` (Android) texture pages
- **Regression Window:** Worked before upstream merge `03ecba77a` (`54e745156` base); regressed after `03ecba77a` / `bb7835652` (which brought `wgpu 30.0.2`, `#5133` `write_staging`, `#4629` volumetric `weather_fog`, `#5402` RT alpha-blend depth `7671a99ec`, etc.). Note: `652e80fd1` (`skip_depth_prepass` single-pass forward on Android) landed just before `54e745156`.

---

## 2. Fast Offline Reproduction Recipe (No Grid Login Required)

The fault reproduces **100% deterministically on Frame 1–9** in offline Demo Mode (`AURORA_DEMO=1`, `AURORA_DEMO_TEXTURES=400`):

```powershell
# 1. Build arm64 library (incremental)
cargo ndk -t arm64-v8a --platform 26 -o packaging/android/app/src/main/jniLibs build --lib -p aurora-viewer --profile ci --locked

# 2. Install debug APK as org.auroraviewer.aurora (does not touch release com.oliveiralands.oliviewer)
cmd /c "set AURORA_BRAND_CONFIG=__none__&& cd /d packaging\android && gradlew.bat installDebug"

# 3. Launch offline Vulkan demo with per-pass split diagnostics
adb shell "pm grant org.auroraviewer.aurora android.permission.RECORD_AUDIO; setprop debug.aurora.vkval 0; setprop debug.aurora.demo 1; setprop debug.aurora.demo_textures 400; setprop debug.aurora.split 1; setprop debug.aurora.skip 0; setprop debug.aurora.nostaging 0; am start -n org.auroraviewer.aurora/org.auroraviewer.aurora.AuroraActivity"
```

### Diagnostic `setprop` Flags

| Property | Effect | Requires Restart? |
|---|---|---|
| `debug.aurora.demo` | `1` sets `AURORA_DEMO=1` (offline synthetic plaza) | Yes |
| `debug.aurora.demo_textures` | e.g. `400` sets `AURORA_DEMO_TEXTURES=400` | Yes |
| `debug.aurora.vkval` | `1` sets `AURORA_GPU_VALIDATION=1` (loads `VK_LAYER_KHRONOS_validation`) | Yes |
| `debug.aurora.nostaging` | `1` sets `AURORA_WRITE_STAGING=0` | Yes |
| `debug.aurora.split` | `1` polls GPU after every pass to pinpoint the exact failing pass | No (per frame) |
| `debug.aurora.skip` | Bitmask: `32`=texture uploads, `128`=terrain, `256`=opaque, `512`=mask, `1024`=blend, `8192`=disable Android `skip_depth_prepass` (force depth prepass ON) | No (per frame) |

> **Important:** Ensure the Android screen is unlocked (`dumpsys window | grep mDreamingLockscreen` shows `false`); otherwise `resumed()` does not run. If testing after a `GPU device lost` in `Auto` mode, remove `files/config/demo/mobile_settings.json` before relaunching so it does not auto-switch to OpenGL ES.

---

## 3. Completed Tests & Ruled-Out Hypotheses (Do Not Repeat)

| # | Test / Hypothesis | Configuration | Result | Conclusion |
|---|---|---|---|---|
| 1 | **Vulkan API / Barrier / Layout Violation** | `debug.aurora.vkval=1` (`VK_LAYER_KHRONOS_validation` loaded), `skip=0`, `split=1` | `VK_LAYER_KHRONOS_validation` loaded cleanly; **zero `VUID` / validation errors**; `GPU device lost` at frame 9 `step 'scene_a'` (`blend=0`, `mask=(1160, 6)`) | **Ruled out** — not a Vulkan API/barrier validation bug. |
| 2 | **Journal Texture Write Staging (`0f03d27a9` / `#5133`)** | `debug.aurora.nostaging=1` (`AURORA_WRITE_STAGING=0`), `skip=0`, `split=1` | `GPU device lost` at **frame 1** `step 'scene_a'` (`mask=(1100, 6)`) | **Ruled out** — `write_staging` is not the cause. |
| 3 | **Texture Page Thread / Descriptor Array Pressure (`1e5d62c60`)** | Synchronous page creation (`ask_for_page=false`), `page_capacity=128`, `max_layers=64`, `ETC2=off` | `GPU device lost` at **frame 1** with only 1 tiny `32×32` page created | **Ruled out** — not `page_thread`, not VRAM exhaustion, not ETC2. |
| 4 | **Real Texture Uploads Skipped (`skip=32`)** | Real grid session (`bb7835652`), `debug.aurora.skip=32`, `split=1` | **Stable 4+ min** (13,452 objects, 617 meshes, 3,383 skin bindings) | Because all textures stayed as 1×1 `PLACEHOLDER` (`alpha = 1.0`), `alpha < cutoff` never triggered `discard`! |
| 5 | **Skip `opaque` (`skip=256`)** | Demo mode, `skip=256`, `mask` ON | `GPU device lost` at **frame 9** `step 'scene_a'` (`mask=(1160, 6)`) | **`opaque` is NOT the cause.** |
| 6 | **Skip `opaque + mask` (`skip=768`)** | Demo mode, `skip=768` | **100% STABLE** (loaded 400/403 textures across 17 pages; terrain, sky, water, avatars, blends all ran cleanly) | Fault is isolated to `mask`. |
| 7 | **Skip ONLY `mask` (`skip=512`)** | Demo mode, `skip=512` (`opaque + terrain + blend + 400 textures` all ON from frame 0) | **100% STABLE** (loaded all 400 textures, 17 pages, 1500+ staged texture writes, zero device loss) | **100% proven: `mask` (`fs_mask` / `fs_mask_2s`) is the frame-1 trigger in `scene_a`.** |
| 8 | **All ON (`skip=0`)** | Demo mode, `skip=0` | `GPU device lost` at **frame 1** `step 'scene_a'` (`mask=(1100, 6)`) | Deterministic frame-1 repro. |
| 9 | **4× MSAA / `ALPHA_TO_COVERAGE` initial pipelines in `Backend::new`** | Android starts directly at `msaa_samples=1`, `AntiAliasing::None`, `ssr=false`, `soft_shadows=false` + trimmed `weather_fog`, `read_layer_direct`, `sky_at_layer` | Eliminated duplicate 186+118 pipeline compile and `aurora-pipeline` teardown `SIGSEGV`, but `fs_mask` **still failed at frame 1** (`mask=(1100, 6)`) | Good startup/stability fix to keep, but not the root cause of the `fs_mask` fault. |
| 10 | **`discard` without `return` before `shade_material`** | Added `return vec4<f32>(0.0)` after `discard` in `fs_mask`/`fs_mask_g`/`fs_blend`, and rewrote `fs_mask` to call `shade(in, front)` directly with `discard` at the end | `mask 2s` still took ~18 s to compile and still failed at frame 1 (`scene_a`) | Not `eval_material`/`shade_material` split. |
| 11 | **Trim `7671a99ec` RT helpers + `receiver_coverage` (`skip=0`)** | Stripped `local_share`/`screen_ao`/`screen_indirect`/`screen_sky`/`screen_open` RT branches + `receiver_coverage` | Still failed at **frame 1** `step 'scene_a'` (`mask=(1100, 6)`) | Not the `7671a99ec` RT blend-layer code. |
| 12 | **Restore depth prepass (`skip=8192`, `skip_depth_prepass=false`)** | Depth prepass (`fs_depth_mask`) enabled + `mask` ON | Depth prepass (`fs_depth_mask`) **passed**; `scene_a` still failed at **frame 1** (`mask=(1100, 6)`) | `skip_depth_prepass` (`652e80fd1`) is **ruled out**. |
| 13 | **Remove `discard` completely from `mask` & `blend`** | `mask`/`mask_2s` used **`fs_opaque`** (`Equal` depth, `depth_write=false`, zero `discard`), `fs_blend` returned `vec4(0.0)` instead of `discard` | **STILL failed at frame 1** `step 'scene_a'` (`mask=(1100, 6)`); `mask 2s` still took 14.9 s to compile | **CRITICAL BREAKTHROUGH:** `rg.opaque` (49 faces) running `fs_opaque` is **100% stable** (`skip=512`), while `rg.mask` (6 faces) running the **exact same `fs_opaque` shader (zero `discard`)** crashes on frame 1! The trigger is therefore **inside the 6 draws of `rg.mask`/`rg.mask_2s`** (either a specific `DrawRecord` flag/material branch inside `shade()` that only those 6 faces hit, or their `multi_draw_indexed_indirect` / vertex / texture data), **NOT** `fs_mask` or `discard`. |

---

## 4. Key Observations

1. **Same shader (`fs_opaque`), different result between `rg.opaque` and `rg.mask`:**
   - `rg.opaque` (49 faces) with `fs_opaque` → **100% stable** (`skip=512`).
   - `rg.mask` (6 faces in demo: `MAT_PBR_EMISSIVE` + PBR mask + 3 Legacy mask materials) with **the exact same `fs_opaque`** → **100% deterministic `VK_ERROR_DEVICE_LOST` on frame 1**.
   - Even `mask 2s` using `fs_opaque` still took ~14.9 s in `mali-compiler`, showing that **all** `shade()` pipelines compile slowly on Mali-G615 `r44p1`.
2. **Why `skip = 32` hid the crash:**
   - Without real texture uploads, those masked/blended faces sampled `PLACEHOLDER`, changing either the texture binding/page or the material evaluation path.

---

## 5. Next Round of Tests (Prioritized — Start Here)

1. **Test 1 — Bisect the 6 draws of `rg.mask` (`mask=(1100, 6)`) and log their `DrawRecord` flags/textures:**
   - Log the 6 `DrawRecord` entries in `rg.mask` / `rg.mask_2s` (their `flags`, `tex` slots, `pbr`/`legacy` flags, `double_sided`, `emissive`) and test drawing them one by one (or skipping `mask` vs `mask_2s`) to pinpoint the exact 1 face out of 6 that triggers the fault.
2. **Test 2 — Test `rg.mask` with a trivial flat-color shader (no `shade()`):**
   - If flat-color on `rg.mask` **survives**, the crash is a **specific branch inside `shade()`** (e.g. `FLAG_PBR` + emissive, `legacy_light`, `normal_map`, etc.) hit by one of those 6 faces.
   - If flat-color on `rg.mask` **still crashes**, the crash is in **geometry / vertex / index / `multi_draw_indexed_indirect` buffer data** for `rg.mask`.
3. **Test 3 — Git bisect against `54e745156` (pre-merge base):**
   - Build `54e745156` in offline demo mode (`AURORA_DEMO=1`, `AURORA_DEMO_TEXTURES=400`) on this exact device to verify whether `54e745156` passes frame 1; if so, bisect the ~25 render commits between `54e745156` and `03ecba77a` (starting with `wgpu 30.0.1` vs `30.0.2` in `147df1003`).
4. **Test 4 — Mali Offline Compiler (`malioc --core Mali-G615`):**
   - Dump `fs_opaque` SPIR-V and inspect register/stack spilling to understand why `mali-compiler` takes ~15 s per pipeline.

---

## 6. Temporary Diagnostic Code to Remove Before Final PR/Release

- `crates/aurora-viewer/src/android.rs`: `read_sysprop` / `apply_debug_sysprops` (`debug.aurora.demo`, `debug.aurora.demo_textures`, `debug.aurora.vkval`, `debug.aurora.nostaging`).
- `crates/aurora-render/src/renderer.rs`: `(android_skip() & 8192) == 0` diagnostic bit on `skip_depth_prepass`.
- `packaging/android/app/src/main/jniLibs/arm64-v8a/libVkLayer_khronos_validation.so`: make sure validation layer `.so` is **not** shipped in Play Store release builds.
