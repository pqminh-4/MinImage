/// Spring-damped 120–240 FPS optical camera for cursor-anchored zoom & inertial pan.
#[derive(Debug, Clone)]
pub struct SpringCamera {
    pub scale: f32,
    pub target_scale: f32,
    pub pan_x: f32,
    pub target_pan_x: f32,
    pub pan_y: f32,
    pub target_pan_y: f32,
    pub img_w: f32,
    pub img_h: f32,
    pub view_w: f32,
    pub view_h: f32,
    pub rotation_deg: f32,
    pub flip_h: bool,
    pub full_bleed_cover: bool,
    pub dpr: f32,
}

impl Default for SpringCamera {
    fn default() -> Self {
        Self {
            scale: 1.0,
            target_scale: 1.0,
            pan_x: 0.0,
            target_pan_x: 0.0,
            pan_y: 0.0,
            target_pan_y: 0.0,
            img_w: 1.0,
            img_h: 1.0,
            view_w: 1380.0,
            view_h: 860.0,
            rotation_deg: 0.0,
            flip_h: false,
            full_bleed_cover: false,
            dpr: 1.0,
        }
    }
}

impl SpringCamera {
    pub const MIN_SCALE: f32 = 0.04;
    pub const MAX_SCALE: f32 = 32.0;

    pub fn set_image_size(&mut self, w: u32, h: u32) {
        self.img_w = (w.max(1)) as f32;
        self.img_h = (h.max(1)) as f32;
    }

    pub fn set_viewport_size(&mut self, w: f32, h: f32) {
        self.view_w = w.max(1.0);
        self.view_h = h.max(1.0);
        self.clamp_target_pan();
        self.clamp_current_pan();
    }

    /// Computes safe horizontal/vertical pan bounds for a given scale:
    /// - When the image fits within the viewport on an axis, centers it cleanly (max_pan = 0).
    /// - When zoomed larger than the viewport, stops cleanly near the image edge with a small
    ///   breathing clearance (40px X / 64px Y) so edge text stays readable clear of floating chrome
    ///   without ever letting the photo drift off-screen.
    fn pan_limits_for_scale(&self, scale: f32) -> (f32, f32) {
        let (ew, eh) = self.effective_image_dims();
        let disp_w = ew * scale;
        let disp_h = eh * scale;
        let max_x = if disp_w > self.view_w {
            (disp_w - self.view_w) * 0.5 + 40.0
        } else {
            0.0
        };
        let max_y = if disp_h > self.view_h {
            (disp_h - self.view_h) * 0.5 + 64.0
        } else {
            0.0
        };
        (max_x, max_y)
    }

    pub fn clamp_target_pan(&mut self) {
        let (max_x, max_y) = self.pan_limits_for_scale(self.target_scale);
        self.target_pan_x = self.target_pan_x.clamp(-max_x, max_x);
        self.target_pan_y = self.target_pan_y.clamp(-max_y, max_y);
    }

    fn clamp_current_pan(&mut self) {
        let (max_x, max_y) = self.pan_limits_for_scale(self.scale);
        self.pan_x = self.pan_x.clamp(-max_x, max_x);
        self.pan_y = self.pan_y.clamp(-max_y, max_y);
    }

    fn effective_image_dims(&self) -> (f32, f32) {
        let rot = ((self.rotation_deg as i32) % 360 + 360) % 360;
        if rot == 90 || rot == 270 {
            (self.img_h, self.img_w)
        } else {
            (self.img_w, self.img_h)
        }
    }

    /// Computes crisp edge-to-edge Fit scale (fills full Aero Prism window cleanly with zero wasted chrome).
    pub fn compute_fit_scale(&self) -> f32 {
        let (ew, eh) = self.effective_image_dims();
        (self.view_w / ew).min(self.view_h / eh).clamp(Self::MIN_SCALE, 4.0)
    }

    /// Computes 100% full-bleed Cover scale (fills corner-to-corner like Demo 3), clamped to MAX_SCALE.
    pub fn compute_cover_scale(&self) -> f32 {
        let (ew, eh) = self.effective_image_dims();
        (self.view_w / ew)
            .max(self.view_h / eh)
            .clamp(Self::MIN_SCALE, Self::MAX_SCALE)
    }

    pub fn is_at_fit_or_cover(&self) -> bool {
        (self.target_scale - self.compute_fit_scale()).abs() < 0.03
            || (self.target_scale - self.compute_cover_scale()).abs() < 0.03
    }

    /// Re-fits smoothly while preserving the user's Fit vs Full-Bleed Cover mode (e.g. on Rotate).
    pub fn refit_current_mode_smooth(&mut self) {
        self.target_scale = if self.full_bleed_cover {
            self.compute_cover_scale()
        } else {
            self.compute_fit_scale()
        };
        self.target_pan_x = 0.0;
        self.target_pan_y = 0.0;
    }

    pub fn fit_immediate(&mut self) {
        let s = if self.full_bleed_cover {
            self.compute_cover_scale()
        } else {
            self.compute_fit_scale()
        };
        self.scale = s;
        self.target_scale = s;
        self.pan_x = 0.0;
        self.target_pan_x = 0.0;
        self.pan_y = 0.0;
        self.target_pan_y = 0.0;
    }

    pub fn fit_smooth(&mut self) {
        self.full_bleed_cover = false;
        self.target_scale = self.compute_fit_scale();
        self.target_pan_x = 0.0;
        self.target_pan_y = 0.0;
    }

    pub fn cover_smooth(&mut self) {
        self.full_bleed_cover = true;
        self.target_scale = self.compute_cover_scale();
        self.target_pan_x = 0.0;
        self.target_pan_y = 0.0;
    }

    pub fn actual_pixels_smooth(&mut self) {
        let inv_dpr = 1.0 / self.dpr.max(1.0);
        self.target_scale = inv_dpr.clamp(Self::MIN_SCALE, Self::MAX_SCALE);
        self.target_pan_x = 0.0;
        self.target_pan_y = 0.0;
    }

    pub fn zoom_at_cursor(&mut self, cursor_x: f32, cursor_y: f32, multiplier: f32) {
        let cx = cursor_x - self.view_w * 0.5;
        let cy = cursor_y - self.view_h * 0.5;

        let prev = self.target_scale;
        let next = (prev * multiplier).clamp(Self::MIN_SCALE, Self::MAX_SCALE);
        let ratio = next / prev.max(1e-5);

        self.target_pan_x = cx - (cx - self.target_pan_x) * ratio;
        self.target_pan_y = cy - (cy - self.target_pan_y) * ratio;
        self.target_scale = next;
        self.clamp_target_pan();
    }

    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        self.pan_x += dx;
        self.pan_y += dy;
        self.target_pan_x += dx;
        self.target_pan_y += dy;
        self.clamp_target_pan();
        self.clamp_current_pan();
    }

    pub fn toggle_double_click(&mut self, cursor_x: f32, cursor_y: f32) {
        let fit = self.compute_fit_scale();
        let actual_100 = (1.0 / self.dpr.max(1.0)).clamp(Self::MIN_SCALE, Self::MAX_SCALE);
        if (self.target_scale - fit).abs() < 0.04 {
            let mult = (actual_100 / self.target_scale.max(0.05)).clamp(1.25, 4.0);
            self.zoom_at_cursor(cursor_x, cursor_y, mult);
        } else {
            self.fit_smooth();
        }
    }

    /// Frame-rate independent spring step (identical feel at 60Hz, 120Hz, 144Hz, 240Hz).
    /// Returns true while still animating so Iced requests the next vsync frame and sleeps when idle!
    pub fn step(&mut self, dt_seconds: f32) -> bool {
        let dt = dt_seconds.clamp(0.001, 0.05);
        let alpha = 1.0 - (-22.0 * dt).exp();

        let ds = self.target_scale - self.scale;
        let dx = self.target_pan_x - self.pan_x;
        let dy = self.target_pan_y - self.pan_y;

        let moving = ds.abs() > 0.00025 || dx.abs() > 0.08 || dy.abs() > 0.08;
        if moving {
            self.scale += ds * alpha;
            self.pan_x += dx * alpha;
            self.pan_y += dy * alpha;
        } else {
            self.scale = self.target_scale;
            self.pan_x = self.target_pan_x;
            self.pan_y = self.target_pan_y;
        }
        moving
    }

    pub fn is_animating(&self) -> bool {
        (self.target_scale - self.scale).abs() > 0.00025
            || (self.target_pan_x - self.pan_x).abs() > 0.08
            || (self.target_pan_y - self.pan_y).abs() > 0.08
    }

    pub fn zoom_percent(&self) -> u32 {
        (self.scale * self.dpr.max(1.0) * 100.0).round().max(1.0) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_camera_fit_cover_and_cursor_zoom_converge() {
        let mut cam = SpringCamera::default();
        cam.set_viewport_size(1400.0, 900.0);
        cam.set_image_size(4000, 2000);
        cam.fit_immediate();
        assert!((cam.scale - 0.35).abs() < 0.001);
        assert!(!cam.is_animating());

        // Cover fills taller edge (900 / 2000 = 0.45)
        cam.cover_smooth();
        assert!((cam.target_scale - 0.45).abs() < 0.001);
        assert!(cam.is_animating());

        // Cursor-anchored zoom shifts target pan smoothly
        cam.zoom_at_cursor(900.0, 300.0, 2.0);
        assert!((cam.target_scale - 0.90).abs() < 0.001);
        assert!(cam.target_pan_x.abs() > 1.0);

        // Step at 120Hz converges cleanly to resting state
        for _ in 0..120 {
            cam.step(1.0 / 120.0);
        }
        assert!(!cam.is_animating());
        assert!((cam.scale - cam.target_scale).abs() < 0.001);
    }

    #[test]
    fn spring_camera_pan_clamps_to_image_bounds_and_centers_when_smaller() {
        let mut cam = SpringCamera::default();
        cam.set_viewport_size(1400.0, 900.0);
        // Tall invoice image (1200 x 2400)
        cam.set_image_size(1200, 2400);
        cam.fit_immediate();

        // At Fit scale, image fits completely inside viewport -> panning stays cleanly centered
        cam.pan_by(500.0, -900.0);
        assert_eq!(cam.pan_x, 0.0);
        assert_eq!(cam.pan_y, 0.0);

        // Zoom to 1.0x (1200px wide <= 1400, 2400px tall > 900)
        cam.scale = 1.0;
        cam.target_scale = 1.0;
        cam.pan_by(400.0, -5000.0);
        assert_eq!(cam.pan_x, 0.0, "Axis smaller than viewport must stay centered");
        let expected_max_y = (2400.0 - 900.0) * 0.5 + 64.0;
        assert!(
            (cam.pan_y - (-expected_max_y)).abs() < 0.01,
            "Vertical pan must stop cleanly near bottom edge (got {})",
            cam.pan_y
        );

        // Zooming back out below viewport size must re-center target pan automatically
        cam.zoom_at_cursor(700.0, 450.0, 0.25);
        assert_eq!(cam.target_pan_x, 0.0);
        assert_eq!(cam.target_pan_y, 0.0);
    }
}
