# Monder

A fast, lightweight 2D vector animation app built in pure Rust with an **OpenGL-first** workflow.
Designed to stay smooth with **1,000+ objects** even on **8 GB RAM** laptops and integrated GPUs like the **Intel HD Graphics 520**.

## Key Features (Milestone 1)
- **`.mond` project files** with `schema_version = 1` and **atomic saves** (writes to `.tmp`, syncs, renames).
- **Safe offline SVG import** (no scripts, no external fetches, strict size and element limits).
- **Pure-function deterministic engine** (`evaluate(doc, frame_index) -> EvaluatedFrame`).
- **Low-memory Workspace layout:**
  - `crates/monder-core` — headless engine (`#![forbid(unsafe_code)]`), fast unit tests without a GPU.
  - `crates/monder-render` — OpenGL viewport & scene rendering layer.
  - `crates/monder-app` — sleek dark-mode `egui` + `glow` desktop UI (Layers, Canvas, Inspector, Smart Timeline, Status Bar).
- **Pre-configured GitHub Actions** for automated CI tests and cross-platform builds (Windows `.exe`, Linux, macOS).

## Quick Start

### Run locally (low-RAM friendly)
```bash
# Fast type-check without full linking
cargo check

# Run unit tests for the headless core engine
cargo test -p monder-core

# Launch Monder (OpenGL via glow)
CARGO_BUILD_JOBS=2 cargo run -p monder-app
```

### Build an optimized release binary
```bash
cargo build --release -p monder-app
```

## Roadmap
- **Milestone 1 (Current):** 3-crate workspace, `.mond` atomic save/load, motion pills, Smart Timeline, OpenGL viewport preview with 1,248-object demo scene, CI/CD release builds.
- **Milestone 2:** Full `usvg` + `lyon` SVG-to-OpenGL tessellation pipeline & static group texture caching.
- **Milestone 3:** Instanced GPU batching for 5,000+ objects, editable Bézier motion paths, Undo/Redo via `Arc` structural sharing.
- **Milestone 4:** Native video export via `craft-libs` (`craft-hevcenc` / `craft-av1enc` / `craft-vp9enc`) or FFmpeg pipe.
