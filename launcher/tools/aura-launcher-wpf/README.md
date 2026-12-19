# AURA Settings Studio (WPF)

A dark charcoal / neon-forest-green WPF tuning UI for the AURA game settings, built around `IniConfigManager.cs` (`IniDocument`) and targeting a **GTX 1660 Ti (6 GB VRAM) / 16 GB RAM** at a strict **30 FPS** target (1280x720).

## Build / run

Requires the .NET 10 SDK on Windows (the project targets `net10.0-windows`).

```powershell
cd tools\aura-launcher-wpf
dotnet build -c Release
dotnet run
```

The executable is emitted to `bin\Release\net10.0-windows\AuraSettings.exe` (or `bin\Debug\net10.0-windows\AuraSettings.exe` with `-c Debug`).

## What it does

- Loads `data\7952987A\settings.ini` (via `IniDocument.DefaultSettingsPath`, with a relative fallback if the install is moved) and displays every current value in the controls.
- Case-insensitive reads/writes through `IniDocument`; unedited lines, comments, section headers and unseen values are preserved.
- `Save Changes` reloads the file, updates only keys whose controls changed (or keys missing from the file), and calls `IniDocument.SaveWithBackup`, which copies the original to `data\7952987A\backups\settings.ini.bak_yyyyMMdd_HHmmss` **before** writing. The backup path and confirmation are shown in the status bar.
- `GTX 1660 Ti 30 FPS Smooth` stages the values from `IniDocument.GetGtx1660Ti30FpsStabilityPreset()`: `resolution=1280x720`, `upscaler=fsr`, `upscaler_mode=quality`, `upscaler_sharpening=0.6`, `draw_scale=75%`, `frame_rate=30`, `frame_generation=off`, `motion_blur=off`, low/off shadows, RT, LOD, grass and vehicles (`lod_scale=0.5`, `grass_lod=0.25`, `small_cull_threshold=4`, `vehicle_hd_count=1`, `rt_dynamic_shadows=off`, `rt_lod_light_shadows=off`, `shadow_long_shadows=off`, `shadow_particle_shadows=off`, etc.). It only fills the controls; nothing is written until `Save Changes` is clicked.
- `frame_rate` is locked to **30 FPS** in the UI (the dropdown only offers `30`, and every save writes `frame_rate = 30`).
- Dropdowns and sliders only offer values the v1.1.1 engine accepts in `settings.ini`. `draw_scale=75%` is passed to the engine by `bin\launch-aura.ps1` as `LARP_DRAW_SCALE` because the engine's INI parser only lists fixed percentages (20,30,40,50,60,70,80,90,100,125,150), while the environment variable accepts any 20-150%.
- `bin\launch-aura.ps1` reads `frame_rate` and `draw_scale` from `data\7952987A\settings.ini`, always locks `LARP_FRAME_RATE=30` (never 20, 40 or 60), exports a valid `draw_scale` as `LARP_DRAW_SCALE`, and enables `LARP_VSYNC=1` plus `LARP_EVEN_PACE=1` to cut tearing and pacing jitter.
- `Launch Aura` runs `bin\launch-aura.ps1` in a new PowerShell window (if present) and reports missing-script / start errors in the status bar.
- `Reload` discards unsaved changes and reads `settings.ini` again.

## Controls covered

- **Performance**: `frame_rate` (locked to 30), Frame Generation toggle (`off` default; on writes `2x`, or keeps an already loaded non-off value), `frame_generator`, `upscaler`, `upscaler_mode`, `upscaler_sharpening`, `taa`, `motion_blur`, `motion_blur_limit`.
- **Resolution & Textures**: `resolution` (title sizes), `draw_scale` (20-150%, shown as %; draw-distance scale, not render resolution), `texture_quality`, `texture_detail`.
- **LOD & Crowd**: `lod_scale`, `tree_quality`, `imposter_quality`, `grass_lod`, `small_cull_threshold`, `vehicle_hd_count`, `max_tex_upgrades_per_frame`.
- **Shadows & Ray Tracing**: `rt_dynamic_shadows`, `rt_lod_light_shadows`, `rt_directional_shadows`, `rt_local_shadows`, `bvh_quality`, `shadow_long_shadows`, `shadow_particle_shadows`, `shadow_grass_shadows`, `shadow_soft_shadows`, `directional_shadow_quality`, `local_shadow_quality`, `global_illumination_quality`, `lighting_quality`, `reflection_quality`.
- **World & Effects**: `mirror_quality`, `volumetrics_quality`, `volumetrics_lighting_quality`, `water_quality`, `water_lighting_quality`, `water_simulation_quality`, `subsurface_scatter_quality`, `particle_quality`, `decal_quality`, `ssro_sample_count`.

Unknown values already present in `settings.ini` are added to the matching dropdown/slider so they are displayed and never silently overwritten.

## Files

- `IniConfigManager.cs` — INI engine (`IniDocument`, line-preserving `SetValue`, timestamped `SaveWithBackup`) and the GTX 1660 Ti 30 FPS preset.
- `AuraPaths.cs` — resolves the settings path, AURA root and `bin\launch-aura.ps1`.
- `App.xaml` / `App.xaml.cs` — application entry and unhandled-error dialog.
- `Theme.xaml` — charcoal/black + neon/forest green palette and control styles.
- `MainWindow.xaml` / `MainWindow.xaml.cs` — layout, bindings, 30 FPS preset, save, reload and launch logic.
- `AuraSettings.csproj`, `app.manifest` — dotnet/MSBuild project setup (WinExe, WPF, per-monitor DPI).
