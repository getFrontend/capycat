//! Software renderer for the macOS panel: tiny-skia draws the pet into a
//! premultiplied RGBA buffer, AppKit draws the Ukrainian text of the speech
//! bubble into the same buffer (system font, no font files shipped), and the
//! result becomes the `contents` of a Core Animation layer.

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSColor, NSFont, NSFontAttributeName, NSFontWeightBold, NSFontWeightSemibold,
    NSForegroundColorAttributeName, NSGraphicsContext, NSLineBreakMode, NSMutableParagraphStyle,
    NSParagraphStyleAttributeName, NSStringDrawingOptions, NSStringNSExtendedStringDrawing,
    NSTextAlignment,
};
use objc2_core_foundation::{CFRetained, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    kCGColorSpaceSRGB, CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGContext,
    CGImage, CGImageAlphaInfo,
};
use objc2_foundation::{NSAttributedStringKey, NSDictionary, NSString};
use objc2_quartz_core::{CALayer, CATransaction};
use tiny_skia::{Color, Pixmap, PixmapMut, Transform};

use crate::art::{self, ArtOptions};
use crate::pet::*;

type Attrs = NSDictionary<NSAttributedStringKey, AnyObject>;

pub struct Renderer {
    /// Device pixels per logical canvas pixel.
    scale: f32,
    pixmap: Pixmap,
    cache: art::ArtCache,
    space: CFRetained<CGColorSpace>,
    bubble_attrs: Retained<Attrs>,
    speed_attrs: Retained<Attrs>,
}

fn srgb() -> Option<CFRetained<CGColorSpace>> {
    // SAFETY: a static string constant exported by Core Graphics.
    CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .or_else(CGColorSpace::new_device_rgb)
}

fn attrs(font: &NSFont, rgb: u32, center: bool) -> Retained<Attrs> {
    let color = NSColor::colorWithSRGBRed_green_blue_alpha(
        ((rgb >> 16) & 0xFF) as f64 / 255.0,
        ((rgb >> 8) & 0xFF) as f64 / 255.0,
        (rgb & 0xFF) as f64 / 255.0,
        1.0,
    );
    let para = NSMutableParagraphStyle::new();
    para.setAlignment(if center {
        NSTextAlignment::Center
    } else {
        NSTextAlignment::Left
    });
    para.setLineBreakMode(if center {
        NSLineBreakMode::ByWordWrapping
    } else {
        NSLineBreakMode::ByClipping
    });
    // SAFETY: the keys are static string constants exported by AppKit.
    let keys: [&NSAttributedStringKey; 3] = unsafe {
        [
            NSFontAttributeName,
            NSForegroundColorAttributeName,
            NSParagraphStyleAttributeName,
        ]
    };
    let values: [&AnyObject; 3] = [font, &color, &para];
    NSDictionary::from_slices(&keys, &values)
}

/// Wraps premultiplied RGBA pixels in a Core Graphics bitmap context whose
/// coordinates run top-down, like tiny-skia's.
///
/// # Safety
/// `data` must point to `w * h * 4` writable bytes that outlive the context.
unsafe fn bitmap_context(
    data: *mut u8,
    w: usize,
    h: usize,
    space: &CGColorSpace,
) -> Option<CFRetained<CGContext>> {
    let ctx = CGBitmapContextCreate(
        data as *mut c_void,
        w,
        h,
        8,
        w * 4,
        Some(space),
        CGImageAlphaInfo::PremultipliedLast.0,
    )?;
    CGContext::translate_ctm(Some(&ctx), 0.0, h as f64);
    CGContext::scale_ctm(Some(&ctx), 1.0, -1.0);
    Some(ctx)
}

/// A snapshot of `pixmap` as an image (premultiplied RGBA, sRGB).
pub fn image_of(pixmap: &mut Pixmap) -> Option<CFRetained<CGImage>> {
    let space = srgb()?;
    let (w, h) = (pixmap.width() as usize, pixmap.height() as usize);
    // SAFETY: the buffer is w*h*4 bytes and outlives the context.
    let ctx = unsafe { bitmap_context(pixmap.data_mut().as_mut_ptr(), w, h, &space)? };
    CGBitmapContextCreateImage(Some(&ctx))
}

impl Renderer {
    pub fn new(scale: f32) -> Option<Renderer> {
        let width = (CANVAS_W * scale).round().max(8.0) as u32;
        let height = (CANVAS_H * scale).round().max(8.0) as u32;
        let s = scale as f64;
        // SAFETY: plain constants exported by AppKit.
        let (semibold, bold) = unsafe { (NSFontWeightSemibold, NSFontWeightBold) };
        let font = NSFont::systemFontOfSize_weight(13.0 * s, semibold);
        let small = NSFont::systemFontOfSize_weight((8.5 * s).max(7.0), bold);
        Some(Renderer {
            scale,
            pixmap: Pixmap::new(width, height)?,
            cache: art::ArtCache::default(),
            space: srgb()?,
            bubble_attrs: attrs(&font, 0x3C2C20, true),
            speed_attrs: attrs(&small, 0x8EF098, false),
        })
    }

    /// Opacity of the last frame at a pixel, for hit-testing.
    pub fn alpha_at(&self, x: i32, y: i32) -> u8 {
        let (w, h) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        if x < 0 || y < 0 || x >= w || y >= h {
            return 0;
        }
        self.pixmap.data()[((y * w + x) * 4 + 3) as usize]
    }

    /// Draws one frame and hands it to the layer.
    pub fn present(
        &mut self,
        layer: &CALayer,
        species: Species,
        pose: &Pose,
        opts: ArtOptions,
        bubble: Option<&str>,
        speed: Option<&str>,
    ) {
        let s = self.scale;
        let sd = s as f64;
        self.pixmap.fill(Color::TRANSPARENT);
        let base = Transform::from_scale(s, s);
        art::draw_pet_cached(
            &mut self.pixmap.as_mut(),
            base,
            species,
            pose,
            opts,
            &mut self.cache,
        );

        // Speech bubble: measure the text with AppKit, draw the body with skia.
        let mut bubble_text: Option<(Retained<NSString>, CGRect)> = None;
        if let Some(t) = bubble {
            let text = NSString::from_str(t);
            let max_w = (236.0 - 22.0) * sd;
            // SAFETY: the dictionary holds attribute keys with matching values.
            let r = unsafe {
                text.boundingRectWithSize_options_attributes_context(
                    CGSize::new(max_w, 10_000.0),
                    NSStringDrawingOptions::UsesLineFragmentOrigin,
                    Some(&self.bubble_attrs),
                    None,
                )
            };
            let tw = (r.size.width.ceil() / sd) as f32;
            let th = ((r.size.height.ceil() / sd) as f32).min(54.0);
            let bw = (tw + 22.0).clamp(70.0, 236.0);
            let bh = th + 14.0;
            let bx = ((CANVAS_W - bw) / 2.0).max(2.0);
            let by = (68.0 - bh).max(2.0);
            draw_bubble(&mut self.pixmap.as_mut(), base, (bx, by, bw, bh), species);
            let rect = CGRect::new(
                CGPoint::new(
                    ((bx + (bw - tw) / 2.0) * s) as f64 - 2.0,
                    ((by + 7.0) * s) as f64,
                ),
                CGSize::new((tw * s) as f64 + 4.0, (th * s) as f64 + 1.0),
            );
            bubble_text = Some((text, rect));
        }

        let (w, h) = (self.pixmap.width() as usize, self.pixmap.height() as usize);
        // SAFETY: the pixmap buffer is w*h*4 bytes and lives longer than `ctx`.
        let Some(ctx) =
            (unsafe { bitmap_context(self.pixmap.data_mut().as_mut_ptr(), w, h, &self.space) })
        else {
            return;
        };

        if bubble_text.is_some() || speed.is_some() {
            let gc = NSGraphicsContext::graphicsContextWithCGContext_flipped(&ctx, true);
            NSGraphicsContext::saveGraphicsState_class();
            NSGraphicsContext::setCurrentContext(Some(&gc));
            if let Some((text, rect)) = &bubble_text {
                // SAFETY: the dictionary holds attribute keys with matching values.
                unsafe {
                    text.drawWithRect_options_attributes_context(
                        *rect,
                        NSStringDrawingOptions::UsesLineFragmentOrigin
                            | NSStringDrawingOptions::TruncatesLastVisibleLine,
                        Some(&self.bubble_attrs),
                        None,
                    );
                }
            }
            if let Some(label) = speed {
                // Small LCD-like readout on the keyboard's front lip.
                let (x, y, rw, rh) = art::speed_text_rect();
                let text = NSString::from_str(label);
                let line = 10.5 * sd;
                let top = (y as f64 + rh as f64 / 2.0) * sd - line / 2.0;
                let rect = CGRect::new(
                    CGPoint::new(x as f64 * sd, top),
                    CGSize::new(rw as f64 * sd, line + 2.0),
                );
                // SAFETY: as above.
                unsafe {
                    text.drawWithRect_options_attributes_context(
                        rect,
                        NSStringDrawingOptions::UsesLineFragmentOrigin,
                        Some(&self.speed_attrs),
                        None,
                    );
                }
            }
            NSGraphicsContext::restoreGraphicsState_class();
        }

        let Some(image) = CGBitmapContextCreateImage(Some(&ctx)) else {
            return;
        };
        let cf: &CFType = &image;
        let obj: &AnyObject = cf.as_ref();
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        // SAFETY: a CGImage is a valid value for `contents`.
        unsafe { layer.setContents(Some(obj)) };
        CATransaction::commit();
    }
}

fn draw_bubble(pm: &mut PixmapMut, base: Transform, rect: (f32, f32, f32, f32), species: Species) {
    art::draw_bubble(pm, base, rect, art::bubble_tip(species));
}
