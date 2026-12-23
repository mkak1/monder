use eframe::egui::IconData;

/// Generates a crisp 32x32 geometric Monder badge icon in memory (zero external `.ico` needed).
pub fn build_monder_icon() -> IconData {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let cx = x as f32 - 15.5;
            let cy = y as f32 - 15.5;
            let inside_bg = cx.abs() < 14.0 && cy.abs() < 14.0;
            if !inside_bg {
                continue;
            }
            // Dark slate base
            rgba[idx] = 0x18;
            rgba[idx + 1] = 0x1A;
            rgba[idx + 2] = 0x1F;
            rgba[idx + 3] = 255;

            // Simple stylized teal "M" strokes
            let fx = x as f32 / 31.0;
            let fy = y as f32 / 31.0;
            let left_bar = (0.20..0.32).contains(&fx) && (0.24..0.76).contains(&fy);
            let right_bar = (0.68..0.80).contains(&fx) && (0.24..0.76).contains(&fy);
            let diag_l = (fx - 0.24..fx + 0.08).contains(&(0.24 + (fy - 0.24) * 0.72))
                && (0.24..0.60).contains(&fy)
                && (0.26..0.52).contains(&fx);
            let diag_r = (0.76 - (fy - 0.24) * 0.72 - fx).abs() < 0.075
                && (0.24..0.60).contains(&fy)
                && (0.48..0.74).contains(&fx);

            if left_bar || right_bar || diag_l || diag_r {
                rgba[idx] = 0x2D;
                rgba[idx + 1] = 0xD4;
                rgba[idx + 2] = 0xBF;
                rgba[idx + 3] = 255;
            }
        }
    }
    IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
