use std::sync::{Arc, Mutex};

use niri_config::CornerRadius;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::utils::{Logical, Point, Rectangle, Scale};
use smithay::wayland::compositor::{with_states, SurfaceData};
use wayland_server::protocol::wl_surface::WlSurface;

use crate::handlers::background_effect::get_cached_blur_region;
use crate::niri_render_elements;
use crate::render_helpers::blur::BlurOptions;
use crate::render_helpers::damage::ExtraDamage;
use crate::render_helpers::framebuffer_effect::{FramebufferEffect, FramebufferEffectElement};
use crate::render_helpers::xray::{XrayElement, XrayPos};
use crate::render_helpers::RenderCtx;
use crate::utils::region::TransformedRegion;
use crate::utils::surface_geo;

#[derive(Debug)]
pub struct BackgroundEffect {
    nonxray: FramebufferEffect,
    /// Damage when options change.
    damage: ExtraDamage,
    /// Corner radius for clipping.
    ///
    /// Stored here in addition to `RenderParams` to damage when it changes.
    // FIXME: would be good to remove this duplication of radius.
    corner_radius: CornerRadius,
    blur_config: niri_config::Blur,
    options: Options,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Options {
    pub blur: bool,
    pub xray: bool,
    pub noise: Option<f64>,
    pub saturation: Option<f64>,
    pub feather: Option<f64>,
    pub max_brightness: Option<f64>,
    pub min_brightness: Option<f64>,
    pub region_corner_radius: Option<f64>,
    pub blur_passes: Option<u8>,
    pub blur_offset: Option<f64>,
}

impl Options {
    fn is_visible(&self) -> bool {
        self.xray
            || self.blur
            || self.noise.is_some_and(|x| x > 0.)
            || self.saturation.is_some_and(|x| x != 1.)
    }
}

/// Render-time parameters.
#[derive(Debug)]
pub struct RenderParams {
    /// Geometry of the background effect.
    pub geometry: Rectangle<f64, Logical>,
    /// Effect subregion, will be clipped to `geometry`.
    ///
    /// `subregion.iter()` should return `geometry`-relative rectangles.
    pub subregion: Option<TransformedRegion>,
    /// Geometry and radius for clipping in the same coordinate space as `geometry`.
    pub clip: Option<(Rectangle<f64, Logical>, CornerRadius)>,
    /// Scale to use for rounding to physical pixels.
    pub scale: f64,
}

impl RenderParams {
    fn fit_clip_radius(&mut self) {
        if let Some((geo, radius)) = &mut self.clip {
            // HACK: increase radius to avoid slight bleed on rounded corners.
            *radius = radius.expanded_by(1.);

            *radius = radius.fit_to(geo.size.w as f32, geo.size.h as f32);
        }
    }
}

niri_render_elements! {
    BackgroundEffectElement => {
        FramebufferEffect = FramebufferEffectElement,
        Xray = XrayElement,
        ExtraDamage = ExtraDamage,
    }
}

impl BackgroundEffect {
    pub fn new() -> Self {
        Self {
            nonxray: FramebufferEffect::new(),
            damage: ExtraDamage::new(),
            corner_radius: CornerRadius::default(),
            blur_config: niri_config::Blur::default(),
            options: Options::default(),
        }
    }

    /// Damage the background effect, for example when a blur subregion changes.
    pub fn damage(&mut self) {
        self.damage.damage_all();
        self.nonxray.damage();
    }

    pub fn update_config(&mut self, config: niri_config::Blur) {
        if self.blur_config == config {
            return;
        }

        self.blur_config = config;
        self.damage.damage_all();
        self.nonxray.damage();
    }

    pub fn update_render_elements(
        &mut self,
        corner_radius: CornerRadius,
        effect: niri_config::BackgroundEffect,
        has_blur_region: bool,
    ) {
        // If the surface explicitly requests a blur region, default blur to true.
        let blur = if has_blur_region {
            effect.blur != Some(false)
        } else {
            effect.blur == Some(true)
        };

        let mut options = Options {
            blur,
            xray: effect.xray == Some(true),
            noise: effect.noise,
            saturation: effect.saturation,
            feather: effect.feather,
            max_brightness: effect.max_brightness,
            min_brightness: effect.min_brightness,
            region_corner_radius: effect.region_corner_radius,
            blur_passes: effect.blur_passes,
            blur_offset: effect.blur_offset,
        };

        // If we have some background effect but xray wasn't explicitly set, default it to true
        // since it's cheaper.
        if options.is_visible() && effect.xray.is_none() {
            options.xray = true;
        }

        if self.options == options && self.corner_radius == corner_radius {
            return;
        }

        self.options = options;
        self.corner_radius = corner_radius;
        self.damage.damage_all();
        self.nonxray.damage();
    }

    pub fn is_visible(&self) -> bool {
        self.options.is_visible()
    }

    /// Global blur strength, or this surface's own (`blur-passes` / `blur-offset`). Only used for
    /// the non-xray effect; the xray background blur is shared.
    fn blur_options(&self) -> BlurOptions {
        let mut opts = BlurOptions::from(self.blur_config);
        if let Some(p) = self.options.blur_passes {
            opts.passes = p.clamp(1, 8);
        }
        if let Some(o) = self.options.blur_offset {
            opts.offset = o;
        }
        opts
    }

    pub fn render(
        &self,
        ctx: RenderCtx<GlesRenderer>,
        ns: Option<usize>,
        mut params: RenderParams,
        xray_pos: XrayPos,
        push: &mut dyn FnMut(BackgroundEffectElement),
    ) {
        if !self.is_visible() {
            return;
        }

        // Feathered (non-xray only): clip to the blur region's bounding box, rounded, and let the
        // shader fade the effect in over `feather` px from that edge.
        let feather = self
            .options
            .feather
            .filter(|f| *f > 0. && !self.options.xray)
            .unwrap_or(0.) as f32;
        let max_brightness = self
            .options
            .max_brightness
            .filter(|_| !self.options.xray)
            .unwrap_or(0.)
            .clamp(0., 1.) as f32;
        let min_brightness = self
            .options
            .min_brightness
            .filter(|_| !self.options.xray)
            .unwrap_or(0.)
            .clamp(0., 1.) as f32;
        // Rounded pieces (non-xray only): one effect per connected group of region rects, clipped
        // to the group's bounding box with rounded corners.
        let region_radius = self
            .options
            .region_corner_radius
            .filter(|r| *r > 0. && !self.options.xray && feather == 0.)
            .map(|r| r as f32);
        if let (Some(radius), Some(region)) = (region_radius, params.subregion.as_ref()) {
            let rects: Vec<_> = region.iter().collect();
            let blur = self.options.blur && !self.blur_config.off;
            let blur_options = blur.then_some(self.blur_options());
            let noise = if blur { self.blur_config.noise } else { 0. };
            let noise = self.options.noise.unwrap_or(noise) as f32;
            let saturation = if blur { self.blur_config.saturation } else { 1. };
            let saturation = self.options.saturation.unwrap_or(saturation) as f32;
            for (i, (lo, hi)) in region_components(&rects).into_iter().enumerate() {
                let bbox = Rectangle::new(lo, (hi - lo).to_size());
                let Some(bbox) = bbox.intersection(params.geometry) else {
                    continue;
                };
                if bbox.size.w < 1. || bbox.size.h < 1. {
                    continue;
                }
                let corner = CornerRadius::from(radius).fit_to(bbox.size.w as f32, bbox.size.h as f32);
                let piece = RenderParams {
                    geometry: bbox,
                    subregion: None,
                    clip: Some((bbox, corner)),
                    scale: params.scale,
                };
                // Each piece needs its own element id (its own framebuffer cache).
                let piece_ns = ns.unwrap_or(0) * 4096 + 1 + i;
                let elem = self.nonxray.render(
                    Some(piece_ns),
                    piece,
                    blur_options,
                    noise,
                    saturation,
                    0.,
                    max_brightness,
                    min_brightness,
                );
                push(elem.into());
            }
            return;
        }

        if feather > 0. {
            let bbox = params.subregion.as_ref().and_then(|region| {
                region.iter().fold(None, |acc: Option<(Point<f64, Logical>, Point<f64, Logical>)>, (a, b)| {
                    Some(match acc {
                        None => (a, b),
                        Some((lo, hi)) => (
                            Point::new(lo.x.min(a.x), lo.y.min(a.y)),
                            Point::new(hi.x.max(b.x), hi.y.max(b.y)),
                        ),
                    })
                })
            });
            let clip_geo = bbox.map_or(params.geometry, |(lo, hi)| {
                Rectangle::new(lo, (hi - lo).to_size())
            });
            params.clip = Some((clip_geo, CornerRadius::default()));
        }

        if let Some(clip) = &mut params.clip {
            clip.1 = self.corner_radius;
        }
        params.fit_clip_radius();

        let damage = self.damage.render(params.geometry);

        // Use noise/saturation from options, falling back to blur defaults if blurred, and
        // to no effect if not blurred.
        let blur = self.options.blur && !self.blur_config.off;
        let blur_options = blur.then_some(self.blur_options());
        let noise = if blur { self.blur_config.noise } else { 0. };
        let noise = self.options.noise.unwrap_or(noise) as f32;
        let saturation = if blur {
            self.blur_config.saturation
        } else {
            1.
        };
        let saturation = self.options.saturation.unwrap_or(saturation) as f32;

        if self.options.xray {
            let Some(xray) = ctx.xray else {
                return;
            };

            push(damage.into());
            xray.render(
                ctx,
                params,
                xray_pos,
                blur,
                noise,
                saturation,
                &mut |elem| push(elem.into()),
            );
        } else {
            // Render non-xray effect.
            let elem = self
                .nonxray
                .render(
                ns,
                params,
                blur_options,
                noise,
                saturation,
                feather,
                max_brightness,
                min_brightness,
            );
            push(elem.into());
        }
    }
}

fn render_params_for_tile(
    geometry: Rectangle<f64, Logical>,
    scale: f64,
    clip_to_geometry: bool,
    block_out: bool,
    blur_region: Option<Arc<Vec<Rectangle<i32, Logical>>>>,
    surface_geo: Rectangle<f64, Logical>,
    surface_anim_scale: Scale<f64>,
) -> Option<RenderParams> {
    // Effects not requested by the surface itself are drawn to match the geometry.
    let mut clip = true;

    let mut effect_geometry = geometry;
    let mut subregion = None;
    if let Some(rects) = blur_region {
        if rects.is_empty() {
            // Surface has a set, but empty blur region.
            return None;
        } else {
            // If the surface itself requests the effects, apply different defaults.
            clip = clip_to_geometry;

            // Use geometry-shaped blur for blocked-out windows to avoid unintentionally
            // leaking any surface shapes. We render those windows as geometry-shaped solid
            // rectangles anyway.
            if block_out {
                clip = true;
            } else {
                let mut surface_geo = surface_geo.upscale(surface_anim_scale);
                surface_geo.loc += geometry.loc;

                subregion = Some(TransformedRegion {
                    rects,
                    scale: surface_anim_scale,
                    offset: surface_geo.loc,
                });

                surface_geo = surface_geo
                    .to_physical_precise_round(scale)
                    .to_logical(scale);
                effect_geometry = surface_geo;
            }
        }
    }

    // This corner radius is reset to self.corner_radius in render().
    let clip = clip.then_some((geometry, CornerRadius::default()));

    Some(RenderParams {
        geometry: effect_geometry,
        subregion,
        clip,
        scale,
    })
}

/// Per-surface background effect stored in its data map.
struct SurfaceBackgroundEffect(Mutex<BackgroundEffect>);

impl SurfaceBackgroundEffect {
    fn get(states: &SurfaceData) -> &Self {
        states
            .data_map
            .get_or_insert(|| SurfaceBackgroundEffect(Mutex::new(BackgroundEffect::new())))
    }
}

pub fn damage_surface(states: &SurfaceData) {
    if let Some(effect) = states.data_map.get::<SurfaceBackgroundEffect>() {
        effect.0.lock().unwrap().damage();
    }
}

// Silence, Clippy
// A Smithay user is talking
#[allow(clippy::too_many_arguments)]
pub fn render_for_tile(
    ctx: RenderCtx<GlesRenderer>,
    ns: Option<usize>,
    geometry: Rectangle<f64, Logical>,
    scale: f64,
    clip_to_geometry: bool,
    surface: &WlSurface,
    surface_off: Point<f64, Logical>,
    surface_anim_scale: Scale<f64>,
    blur_config: niri_config::Blur,
    radius: CornerRadius,
    effect: niri_config::BackgroundEffect,
    should_block_out: bool,
    xray_pos: XrayPos,
    push: &mut dyn FnMut(BackgroundEffectElement),
) {
    with_states(surface, |states| {
        let background_effect = SurfaceBackgroundEffect::get(states);
        let mut background_effect = background_effect.0.lock().unwrap();

        let blur_region = get_cached_blur_region(states);
        let has_blur_region = blur_region.as_ref().is_some_and(|r| !r.is_empty());

        background_effect.update_config(blur_config);
        background_effect.update_render_elements(radius, effect, has_blur_region);

        if !background_effect.is_visible() {
            return;
        }

        let mut surface_geo = surface_geo(states).unwrap_or_default().to_f64();
        surface_geo.loc += surface_off;

        let Some(params) = render_params_for_tile(
            geometry,
            scale,
            clip_to_geometry,
            should_block_out,
            blur_region,
            surface_geo,
            surface_anim_scale,
        ) else {
            return;
        };

        let xray_pos = xray_pos.offset(params.geometry.loc - geometry.loc);
        background_effect.render(ctx, ns, params, xray_pos, push);
    });
}

/// Bounding boxes of the connected groups of `rects` (corner pairs): rects that overlap or share an
/// edge (with some overlap along it) are in the same group.
fn region_components(
    rects: &[(Point<f64, Logical>, Point<f64, Logical>)],
) -> Vec<(Point<f64, Logical>, Point<f64, Logical>)> {
    const EPS: f64 = 0.01;
    let n = rects.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let touch = |a: &(Point<f64, Logical>, Point<f64, Logical>),
                 b: &(Point<f64, Logical>, Point<f64, Logical>)| {
        let x_overlap = a.0.x < b.1.x - EPS && b.0.x < a.1.x - EPS;
        let y_overlap = a.0.y < b.1.y - EPS && b.0.y < a.1.y - EPS;
        let x_touch = a.0.x <= b.1.x + EPS && b.0.x <= a.1.x + EPS;
        let y_touch = a.0.y <= b.1.y + EPS && b.0.y <= a.1.y + EPS;
        (x_overlap && y_touch) || (y_overlap && x_touch)
    };
    for i in 0..n {
        for j in (i + 1)..n {
            if touch(&rects[i], &rects[j]) {
                let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                if a != b {
                    parent[a] = b;
                }
            }
        }
    }
    let mut boxes: Vec<(usize, (Point<f64, Logical>, Point<f64, Logical>))> = Vec::new();
    for i in 0..n {
        let root = find(&mut parent, i);
        let (lo, hi) = rects[i];
        if let Some((_, (blo, bhi))) = boxes.iter_mut().find(|(r, _)| *r == root) {
            *blo = Point::new(blo.x.min(lo.x), blo.y.min(lo.y));
            *bhi = Point::new(bhi.x.max(hi.x), bhi.y.max(hi.y));
        } else {
            boxes.push((root, (lo, hi)));
        }
    }
    // Stable order (by position), so a piece keeps its element id from frame to frame.
    let mut out: Vec<_> = boxes.into_iter().map(|(_, b)| b).collect();
    out.sort_by(|a, b| a.0.y.total_cmp(&b.0.y).then(a.0.x.total_cmp(&b.0.x)));
    out
}
