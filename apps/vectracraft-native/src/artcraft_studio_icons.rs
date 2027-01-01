// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Storytold ArtCraft UI Primitives & 24-Unit Monoline Vector Icon Grid for `vectracraft-native`.
//!
//! Adapted directly from `storytold/artcraft` (`artcraft-native/src/ui/icons.rs` 24-unit `Grid`
//! and `artcraft-native/src/ui/widgets.rs` `caps`, `hud`, `pill`, `popover_frame`, `menu_header`,
//! `menu_row`, and `blend`), parameterized over `StudioPalette` so `ArtCraft Classic` and
//! `VX Luxury Gold` render crisp solid `1 px` architectural hairlines with zero skeuomorphic
//! stitching or corner hardware.

#![forbid(unsafe_code)]

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};
use std::f32::consts::TAU;
use vectracraft_mono::studio_catalog::{Pattern, RoomPreset, SourceSymbol, Transducer};

/// Simplified, understated monoline vector icons drawn on Storytold ArtCraft's 24-unit grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudioVectorIcon {
    WaveformSource,
    MicCapsule,
    SourceVoice,
    SourceStrings,
    SourceWinds,
    SourceBrass,
    SourceKeys,
    SourcePercussion,
    SourceAmp,
    RoomDirect,
    RoomSmall,
    RoomMedium,
    RoomLarge,
    RoomOpen,
    SurfaceWood,
    SurfaceStonePlaster,
    SurfaceFoam,
    SurfaceGround,
    TransducerDynamic,
    TransducerSmallCondenser,
    TransducerLargeCondenser,
    TransducerRibbon,
    TransducerBoundary,
    PolarLobe(Pattern),
    Cube3d,
    Check,
    ChevronDown,
    ChevronRight,
    Sparkles,
}

impl StudioVectorIcon {
    pub const fn for_source_family(family: &str) -> Self {
        let b = family.as_bytes();
        if b.is_empty() {
            return Self::WaveformSource;
        }
        match b[0] {
            b'M' | b'F' | b'O' | b'H' => Self::SourceVoice,
            b'S' => Self::SourceStrings,
            b'W' => {
                if family.len() > 10 && b[8] == b'B' {
                    Self::SourceBrass
                } else {
                    Self::SourceWinds
                }
            }
            b'B' => Self::SourceBrass,
            b'K' => Self::SourceKeys,
            b'P' => Self::SourcePercussion,
            b'A' => Self::SourceAmp,
            _ => Self::WaveformSource,
        }
    }

    pub const fn for_source_symbol(sym: SourceSymbol) -> Self {
        match sym {
            SourceSymbol::Voice | SourceSymbol::Ensemble => Self::SourceVoice,
            SourceSymbol::Guitar | SourceSymbol::Bowed => Self::SourceStrings,
            SourceSymbol::Wind => Self::SourceWinds,
            SourceSymbol::Brass => Self::SourceBrass,
            SourceSymbol::Keyboard => Self::SourceKeys,
            SourceSymbol::Percussion => Self::SourcePercussion,
            SourceSymbol::Amp => Self::SourceAmp,
            SourceSymbol::Unknown => Self::WaveformSource,
        }
    }

    pub const fn for_room_preset(preset: RoomPreset) -> Self {
        match preset {
            RoomPreset::Direct => Self::RoomDirect,
            RoomPreset::Small => Self::RoomSmall,
            RoomPreset::Medium => Self::RoomMedium,
            RoomPreset::Large => Self::RoomLarge,
            RoomPreset::Open => Self::RoomOpen,
        }
    }

    pub fn for_surface_category(category: &str) -> Self {
        let low = category.to_ascii_lowercase();
        if low.contains("wood") || low.contains("timber") || low.contains("floor") {
            Self::SurfaceWood
        } else if low.contains("foam")
            || low.contains("absorber")
            || low.contains("curtain")
            || low.contains("panel")
            || low.contains("ceiling")
        {
            Self::SurfaceFoam
        } else if low.contains("ground") || low.contains("outdoor") || low.contains("open") {
            Self::SurfaceGround
        } else {
            Self::SurfaceStonePlaster
        }
    }

    pub const fn for_transducer(tr: Transducer) -> Self {
        match tr {
            Transducer::Dynamic => Self::TransducerDynamic,
            Transducer::SmallCondenser => Self::TransducerSmallCondenser,
            Transducer::LargeCondenser => Self::TransducerLargeCondenser,
            Transducer::Ribbon => Self::TransducerRibbon,
            Transducer::BoundaryOmni => Self::TransducerBoundary,
        }
    }
}

/// Storytold ArtCraft 24-unit vector icon coordinate mapper (`artcraft-native/src/ui/icons.rs`).
struct Grid {
    origin: Pos2,
    scale: f32,
    stroke: Stroke,
}

impl Grid {
    fn new(rect: Rect, color: Color32) -> Self {
        let side = rect.width().min(rect.height()).max(2.0);
        let origin = rect.center() - vec2(side, side) * 0.5;
        let scale = side / 24.0;
        Self {
            origin,
            scale,
            stroke: Stroke::new((1.45 * scale).clamp(1.0, 1.55), color),
        }
    }

    #[inline]
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }

    fn line(&self, painter: &Painter, pts: &[(f32, f32)]) {
        let mapped: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        painter.add(Shape::line(mapped, self.stroke));
    }

    fn closed(&self, painter: &Painter, pts: &[(f32, f32)]) {
        let mapped: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        painter.add(Shape::closed_line(mapped, self.stroke));
    }

    fn rect(&self, painter: &Painter, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let b = Rect::from_min_size(self.p(x, y), vec2(w, h) * self.scale);
        painter.rect_stroke(b, r * self.scale, self.stroke, StrokeKind::Middle);
    }

    fn circle(&self, painter: &Painter, x: f32, y: f32, r: f32) {
        painter.circle_stroke(self.p(x, y), r * self.scale, self.stroke);
    }

    fn arc(&self, painter: &Painter, cx: f32, cy: f32, r: f32, from_deg: f32, to_deg: f32) {
        let steps = 18;
        let pts: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let a = (from_deg + (to_deg - from_deg) * (i as f32 / steps as f32)).to_radians();
                self.p(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        painter.add(Shape::line(pts, self.stroke));
    }
}

/// Paint a rotated mathematical first-order polar pickup curve `G(theta) = a + (1-a)cos(theta)`.
/// Positive front lobe uses `front_fill` + `front_stroke`; any negative out-of-phase rear lobe
/// (`Figure-8`, `Hypercardioid`, `Supercardioid`) uses `rear_stroke` so polarity physics are clear
/// with zero floating text definitions.
#[allow(clippy::too_many_arguments)]
pub fn paint_polar_lobe_rotated(
    painter: &Painter,
    center: Pos2,
    radius_px: f32,
    pattern: Pattern,
    heading_up_rad: f32,
    front_fill: Color32,
    front_stroke: Stroke,
    rear_stroke: Stroke,
) {
    let a = pattern.alpha() as f32;
    let steps = 48_usize;
    let mut front_pts = Vec::with_capacity(steps + 2);
    let mut rear_pts = Vec::new();
    for i in 0..=steps {
        let theta = TAU * (i as f32 / steps as f32);
        let g = a + (1.0 - a) * theta.cos();
        // Local angle 0 points along microphone aim vector; screen Y points downward.
        let world_ang = heading_up_rad + theta;
        let dir = vec2(world_ang.sin(), -world_ang.cos());
        if g >= 0.0 {
            front_pts.push(center + dir * (g * radius_px));
        } else {
            rear_pts.push(center + dir * (g.abs() * radius_px));
        }
    }
    if front_pts.len() >= 3 {
        if front_fill != Color32::TRANSPARENT {
            for idx in 1..(front_pts.len() - 1) {
                painter.add(Shape::convex_polygon(
                    vec![center, front_pts[idx], front_pts[idx + 1]],
                    front_fill,
                    Stroke::NONE,
                ));
            }
        }
        painter.add(Shape::closed_line(front_pts, front_stroke));
    }
    if rear_pts.len() >= 2 {
        rear_pts.insert(0, center);
        rear_pts.push(center);
        painter.add(Shape::line(rear_pts, rear_stroke));
    }
}

/// Paint `StudioVectorIcon` centered inside `rect` using Storytold ArtCraft's 24-unit monoline grid.
pub fn paint_vector_icon(painter: &Painter, rect: Rect, icon: StudioVectorIcon, color: Color32) {
    let g = Grid::new(rect, color);
    match icon {
        StudioVectorIcon::WaveformSource => {
            for (x, h) in [
                (4.0, 4.0),
                (8.0, 9.0),
                (12.0, 15.0),
                (16.0, 10.0),
                (20.0, 5.0),
            ] {
                g.line(painter, &[(x, 12.0 - h * 0.5), (x, 12.0 + h * 0.5)]);
            }
        }
        StudioVectorIcon::MicCapsule | StudioVectorIcon::TransducerLargeCondenser => {
            g.rect(painter, 9.0, 2.5, 6.0, 12.0, 3.0);
            g.line(
                painter,
                &[
                    (18.5, 10.5),
                    (18.5, 12.0),
                    (16.5, 15.8),
                    (12.0, 18.5),
                    (7.5, 15.8),
                    (5.5, 12.0),
                    (5.5, 10.5),
                ],
            );
            g.line(painter, &[(12.0, 18.5), (12.0, 21.5)]);
        }
        StudioVectorIcon::TransducerDynamic => {
            g.circle(painter, 12.0, 7.0, 4.2);
            g.closed(
                painter,
                &[(9.5, 10.8), (14.5, 10.8), (13.3, 21.0), (10.7, 21.0)],
            );
        }
        StudioVectorIcon::TransducerSmallCondenser => {
            g.rect(painter, 10.2, 3.0, 3.6, 17.5, 1.2);
            g.line(painter, &[(10.2, 7.0), (13.8, 7.0)]);
        }
        StudioVectorIcon::TransducerRibbon => {
            g.rect(painter, 8.5, 3.0, 7.0, 15.0, 3.5);
            g.line(painter, &[(12.0, 5.0), (12.0, 16.0)]);
            g.line(painter, &[(12.0, 18.0), (12.0, 21.5)]);
        }
        StudioVectorIcon::TransducerBoundary => {
            g.closed(
                painter,
                &[(3.0, 17.5), (7.5, 12.5), (16.5, 12.5), (21.0, 17.5)],
            );
            g.circle(painter, 12.0, 15.0, 1.6);
        }
        StudioVectorIcon::SourceVoice => {
            g.circle(painter, 9.5, 8.5, 4.0);
            g.arc(painter, 9.5, 20.0, 6.2, 195.0, 345.0);
            g.arc(painter, 15.0, 9.0, 3.5, -45.0, 45.0);
            g.arc(painter, 15.0, 9.0, 6.2, -45.0, 45.0);
        }
        StudioVectorIcon::SourceStrings => {
            // Simplified minimal geometric figure-eight acoustic body + single neck stem (zero clutter)
            g.circle(painter, 9.2, 15.2, 5.0);
            g.line(painter, &[(12.8, 11.6), (19.8, 4.6)]);
            g.line(painter, &[(18.2, 3.6), (20.8, 6.2)]);
        }
        StudioVectorIcon::SourceWinds => {
            g.line(painter, &[(5.0, 19.0), (19.0, 5.0)]);
            g.circle(painter, 10.0, 14.0, 1.0);
            g.circle(painter, 13.5, 10.5, 1.0);
        }
        StudioVectorIcon::SourceBrass => {
            g.line(painter, &[(4.0, 13.0), (15.0, 13.0)]);
            g.closed(painter, &[(15.0, 13.0), (20.5, 8.5), (20.5, 17.5)]);
            g.rect(painter, 7.0, 10.0, 5.5, 3.0, 1.0);
        }
        StudioVectorIcon::SourceKeys => {
            g.rect(painter, 3.5, 5.5, 17.0, 13.0, 1.5);
            g.line(painter, &[(9.2, 5.5), (9.2, 18.5)]);
            g.line(painter, &[(14.8, 5.5), (14.8, 18.5)]);
        }
        StudioVectorIcon::SourcePercussion => {
            g.closed(
                painter,
                &[(4.0, 9.0), (12.0, 6.2), (20.0, 9.0), (12.0, 11.8)],
            );
            g.line(
                painter,
                &[
                    (4.0, 9.0),
                    (4.0, 16.5),
                    (12.0, 19.2),
                    (20.0, 16.5),
                    (20.0, 9.0),
                ],
            );
        }
        StudioVectorIcon::SourceAmp => {
            g.rect(painter, 4.0, 4.5, 16.0, 15.0, 1.8);
            g.circle(painter, 12.0, 13.0, 4.0);
        }
        StudioVectorIcon::RoomDirect => {
            g.circle(painter, 7.0, 12.0, 2.2);
            g.line(painter, &[(9.5, 12.0), (18.5, 12.0)]);
            g.line(painter, &[(15.5, 9.0), (18.5, 12.0), (15.5, 15.0)]);
        }
        StudioVectorIcon::RoomSmall => g.rect(painter, 7.0, 7.0, 10.0, 10.0, 1.2),
        StudioVectorIcon::RoomMedium => g.rect(painter, 5.0, 5.0, 14.0, 14.0, 1.4),
        StudioVectorIcon::RoomLarge => {
            g.rect(painter, 3.0, 3.0, 18.0, 18.0, 1.5);
            g.rect(painter, 7.5, 7.5, 9.0, 9.0, 1.0);
        }
        StudioVectorIcon::RoomOpen => {
            g.line(painter, &[(2.5, 18.0), (21.5, 18.0)]);
            g.arc(painter, 12.0, 18.0, 7.5, 195.0, 345.0);
        }
        StudioVectorIcon::SurfaceWood => {
            g.rect(painter, 3.5, 4.5, 17.0, 15.0, 1.2);
            g.line(painter, &[(3.5, 9.5), (20.5, 9.5)]);
            g.line(painter, &[(3.5, 14.5), (20.5, 14.5)]);
        }
        StudioVectorIcon::SurfaceStonePlaster => {
            g.rect(painter, 3.5, 4.5, 17.0, 15.0, 1.2);
            g.line(painter, &[(3.5, 12.0), (20.5, 12.0)]);
            g.line(painter, &[(12.0, 4.5), (12.0, 12.0)]);
            g.line(painter, &[(8.0, 12.0), (8.0, 19.5)]);
        }
        StudioVectorIcon::SurfaceFoam => {
            g.line(
                painter,
                &[
                    (3.0, 17.5),
                    (6.5, 7.5),
                    (10.0, 17.5),
                    (13.5, 7.5),
                    (17.0, 17.5),
                    (20.5, 7.5),
                ],
            );
        }
        StudioVectorIcon::SurfaceGround => {
            g.line(painter, &[(3.0, 17.5), (21.0, 17.5)]);
            g.line(painter, &[(7.5, 17.5), (6.5, 12.5)]);
            g.line(painter, &[(12.0, 17.5), (12.0, 11.0)]);
            g.line(painter, &[(16.5, 17.5), (17.5, 12.5)]);
        }
        StudioVectorIcon::PolarLobe(pat) => {
            let r = rect.width().min(rect.height()) * 0.42;
            let rear_c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 135);
            paint_polar_lobe_rotated(
                painter,
                rect.center(),
                r,
                pat,
                0.0,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 34),
                Stroke::new(1.2, color),
                Stroke::new(1.0, rear_c),
            );
        }
        StudioVectorIcon::Cube3d => {
            g.closed(
                painter,
                &[
                    (12.0, 2.5),
                    (20.5, 7.2),
                    (20.5, 16.8),
                    (12.0, 21.5),
                    (3.5, 16.8),
                    (3.5, 7.2),
                ],
            );
            g.line(painter, &[(3.5, 7.2), (12.0, 12.0), (20.5, 7.2)]);
            g.line(painter, &[(12.0, 12.0), (12.0, 21.5)]);
        }
        StudioVectorIcon::Check => g.line(painter, &[(19.5, 6.5), (9.5, 16.8), (4.5, 12.0)]),
        StudioVectorIcon::ChevronDown => g.line(painter, &[(6.5, 9.5), (12.0, 15.0), (17.5, 9.5)]),
        StudioVectorIcon::ChevronRight => g.line(painter, &[(9.5, 6.5), (15.0, 12.0), (9.5, 17.5)]),
        StudioVectorIcon::Sparkles => {
            g.closed(
                painter,
                &[
                    (11.0, 4.0),
                    (13.0, 9.5),
                    (18.5, 11.5),
                    (13.0, 13.5),
                    (11.0, 19.0),
                    (9.0, 13.5),
                    (3.5, 11.5),
                    (9.0, 9.5),
                ],
            );
        }
    }
}
