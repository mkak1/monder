# Monder v1.0.0

A fast, lightweight, open-source 2D vector animation app written in pure Rust with an **OpenGL 3.3** default backend.
Engineered to run smoothly with **1,000+ objects** on **8 GB RAM** laptops and integrated GPUs like the **Intel HD Graphics 520**.

## Features
- **Offline SVG & Vector Pipeline:** Powered by `usvg` + `lyon_tessellation` (tessellated once on load, external scripts/fetches blocked).
- **After Effects / EffectCraft-style Unpacking:** Split any imported SVG into individually selectable, draggable, and pre-staggered sub-part layers.
- **Interactive Timeline:** Resizable, scrollable tracks with draggable/resizable Motion Pills (`Enter`, `Hold`, `Exit`, `Pulsing`), time ruler scrubbing, and continuous playhead.
- **Quick Motion Workflow:** `Pop In`, `Slide`, `Float`, `Fade`, `Draw-On`, `Rotate`, easing presets (`Spring`, `Silky`, `Bounce`, `Linear`), Stagger slider, and Add/Remove multiple pills per layer.
- **Built-in Shapes & Canvas Presets:** Add Circle, Rounded Rect, Star, or Triangle vector layers and switch between `16:9 1080p`, `9:16 Vertical`, `1:1 Square`, and `720p Fast`.
- **Undo / Redo & Auto-Save:** Instant `Arc`-based Undo/Redo (`Ctrl+Z` / `Ctrl+Y`), Duplicate (`Ctrl+D`), Save (`Ctrl+S`), Play/Pause (`Space`), and silent 60s auto-save recovery.
- **Deterministic Video Export:** Export **PNG Sequences** (zero external dependencies) or pipe directly to **FFmpeg** for **MP4 (H.264)** and **WebM (VP9)** with near-zero RAM usage.
- **Safe `.mond` Project Files:** Versioned schema (`schema_version = 1`), backward-compatible loading, hard resource limits, and atomic disk writes.

## Quick Start
```bash
cargo test -p monder-core
cargo test -p monder-render
CARGO_BUILD_JOBS=2 cargo run -p monder-app
```

## Keyboard Shortcuts
- `Space` — Play / Pause
- `Home` — Jump to `00:00`
- `Ctrl+Z` / `Ctrl+Y` — Undo / Redo
- `Ctrl+S` — Save `.mond`
- `Ctrl+D` — Duplicate selected layer
- `Delete` — Delete selected layer
