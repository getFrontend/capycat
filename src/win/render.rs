//! Software renderer for the layered window: tiny-skia draws the pet, GDI
//! draws the Ukrainian text of the speech bubble (system font, no font files
//! shipped), and `UpdateLayeredWindow` presents the result with per-pixel alpha.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use tiny_skia::{Color, Pixmap, Transform};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

use crate::art::{self, ArtOptions};
use crate::pet::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct Renderer {
    pub width: i32,
    pub height: i32,
    scale: f32,
    mem_dc: HDC,
    dib: HBITMAP,
    old_bitmap: HGDIOBJ,
    font: HFONT,
    old_font: HGDIOBJ,
    bits: *mut u8,
    pixmap: Pixmap,
}

impl Renderer {
    /// `scale` is device pixels per logical canvas pixel.
    pub fn new(scale: f32) -> Option<Renderer> {
        let width = (CANVAS_W * scale).round().max(8.0) as i32;
        let height = (CANVAS_H * scale).round().max(8.0) as i32;
        unsafe {
            let screen = GetDC(null_mut());
            let mem_dc = CreateCompatibleDC(screen);
            ReleaseDC(null_mut(), screen);
            if mem_dc.is_null() {
                return None;
            }
            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = width;
            bmi.bmiHeader.biHeight = -height; // top-down
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut c_void = null_mut();
            let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if dib.is_null() || bits.is_null() {
                DeleteDC(mem_dc);
                return None;
            }
            let old_bitmap = SelectObject(mem_dc, dib);
            let face = wide("Segoe UI");
            let font = CreateFontW(
                -((13.5 * scale).round() as i32),
                0,
                0,
                0,
                FW_SEMIBOLD as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                ANTIALIASED_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                face.as_ptr(),
            );
            let old_font = SelectObject(mem_dc, font);
            Some(Renderer {
                width,
                height,
                scale,
                mem_dc,
                dib,
                old_bitmap,
                font,
                old_font,
                bits: bits as *mut u8,
                pixmap: Pixmap::new(width as u32, height as u32)?,
            })
        }
    }

    /// Draws one frame and pushes it to the window.
    pub fn present(
        &mut self,
        hwnd: HWND,
        species: Species,
        pose: &Pose,
        opts: ArtOptions,
        bubble: Option<&str>,
    ) {
        let s = self.scale;
        self.pixmap.fill(Color::TRANSPARENT);
        let base = Transform::from_scale(s, s);
        art::draw_pet(&mut self.pixmap.as_mut(), base, species, pose, opts);

        // Speech bubble: measure the text with GDI, draw the body with skia.
        let mut text_rect_px: Option<RECT> = None;
        let mut text = Vec::new();
        if let Some(t) = bubble {
            text = t.encode_utf16().collect();
            let max_w = ((236.0 - 22.0) * s).round() as i32;
            let mut r = RECT {
                left: 0,
                top: 0,
                right: max_w,
                bottom: 0,
            };
            unsafe {
                DrawTextW(
                    self.mem_dc,
                    text.as_ptr(),
                    text.len() as i32,
                    &mut r,
                    DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_CENTER,
                );
            }
            let tw = (r.right - r.left) as f32 / s;
            let th = ((r.bottom - r.top) as f32 / s).min(54.0);
            let bw = (tw + 22.0).clamp(70.0, 236.0);
            let bh = th + 14.0;
            let bx = ((CANVAS_W - bw) / 2.0).max(2.0);
            let by = (68.0 - bh).max(2.0);
            art::draw_bubble(
                &mut self.pixmap.as_mut(),
                base,
                (bx, by, bw, bh),
                art::bubble_tip(species),
            );
            let left = ((bx + (bw - tw) / 2.0) * s).round() as i32;
            let top = ((by + 7.0) * s).round() as i32;
            text_rect_px = Some(RECT {
                left,
                top,
                right: left + (tw * s).ceil() as i32 + 3,
                bottom: top + (th * s).ceil() as i32,
            });
        }

        // tiny-skia is premultiplied RGBA, the DIB wants premultiplied BGRA.
        let total = (self.width * self.height) as usize * 4;
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, total) };
        for (d, p) in dst
            .chunks_exact_mut(4)
            .zip(self.pixmap.data().chunks_exact(4))
        {
            d[0] = p[2];
            d[1] = p[1];
            d[2] = p[0];
            d[3] = p[3];
        }

        if let Some(mut r) = text_rect_px {
            unsafe {
                SetBkMode(self.mem_dc, TRANSPARENT as i32);
                SetTextColor(self.mem_dc, 0x0020_2C3C); // COLORREF 0x00BBGGRR: dark brown
                DrawTextW(
                    self.mem_dc,
                    text.as_ptr(),
                    text.len() as i32,
                    &mut r,
                    DT_WORDBREAK | DT_NOPREFIX | DT_CENTER | DT_END_ELLIPSIS,
                );
                GdiFlush();
            }
            // GDI does not maintain alpha. The bubble is fully opaque under the
            // text, so force alpha to 255 there.
            let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, total) };
            let y0 = (r.top - 2).max(0);
            let y1 = (r.bottom + 2).min(self.height);
            let x0 = (r.left - 2).max(0);
            let x1 = (r.right + 2).min(self.width);
            for y in y0..y1 {
                for x in x0..x1 {
                    dst[((y * self.width + x) * 4 + 3) as usize] = 255;
                }
            }
        }

        unsafe {
            let screen = GetDC(null_mut());
            let size = SIZE {
                cx: self.width,
                cy: self.height,
            };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(
                hwnd,
                screen,
                null(),
                &size,
                self.mem_dc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            );
            ReleaseDC(null_mut(), screen);
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem_dc, self.old_font);
            SelectObject(self.mem_dc, self.old_bitmap);
            DeleteObject(self.font);
            DeleteObject(self.dib);
            DeleteDC(self.mem_dc);
        }
    }
}
