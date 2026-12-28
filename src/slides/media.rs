use super::{
    draw_glass_card, draw_pill_btn, draw_text, draw_text_ellipsis, fill_circle, fill_rounded,
    is_hovered, rgba, solid, stroke_rounded, text_muted, text_primary, text_secondary, with_alpha,
    Action, DrawCtx, HitRegion, SlideHitMap,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1RenderTarget, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
};

#[derive(Clone, Copy)]
enum Icon {
    Prev,
    Play,
    Pause,
    Next,
}

/// Round transport button with a vector icon; the hit area matches the circle's bounds.
fn transport_btn(
    d: &DrawCtx<'_>,
    cx: f32,
    cy: f32,
    r: f32,
    icon: Icon,
    action: Action,
    hits: &mut SlideHitMap,
) {
    let rect = D2D_RECT_F {
        left: cx - r,
        top: cy - r,
        right: cx + r,
        bottom: cy + r,
    };
    let hovered = is_hovered(d.hover, rect);
    let primary = matches!(icon, Icon::Play | Icon::Pause);
    let ink = if primary {
        let grow = if hovered { 1.0 } else { 0.0 };
        fill_circle(d.ctx, cx, cy, r + grow, with_alpha(d.accent, d.alpha));
        rgba(0.04, 0.03, 0.02, d.alpha)
    } else {
        if hovered {
            fill_circle(d.ctx, cx, cy, r, rgba(1.0, 1.0, 1.0, 0.10 * d.alpha));
        }
        text_primary(d.alpha)
    };

    match icon {
        // Shifted right so the triangle looks centred.
        Icon::Play => triangle(
            d,
            (cx - 5.0, cy - 9.0),
            (cx + 10.0, cy),
            (cx - 5.0, cy + 9.0),
            ink,
        ),
        Icon::Pause => {
            for left in [cx - 7.0, cx + 2.0] {
                let bar = D2D_RECT_F {
                    left,
                    top: cy - 9.0,
                    right: left + 5.0,
                    bottom: cy + 9.0,
                };
                fill_rounded(d.ctx, bar, 1.5, ink);
            }
        }
        Icon::Prev | Icon::Next => {
            // `dir` mirrors the icon: +1 points right, -1 points left.
            let dir = if matches!(icon, Icon::Next) {
                1.0
            } else {
                -1.0
            };
            for start in [-8.0, 0.0] {
                triangle(
                    d,
                    (cx + dir * start, cy - 6.0),
                    (cx + dir * (start + 8.0), cy),
                    (cx + dir * start, cy + 6.0),
                    ink,
                );
            }
            let x = cx + dir * 9.0;
            let bar = D2D_RECT_F {
                left: x - 1.25,
                top: cy - 6.0,
                right: x + 1.25,
                bottom: cy + 6.0,
            };
            fill_rounded(d.ctx, bar, 1.0, ink);
        }
    }

    hits.regions.push(HitRegion { rect, action });
}

fn triangle(d: &DrawCtx<'_>, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: D2D1_COLOR_F) {
    let Some(brush) = solid(d.ctx, color) else {
        return;
    };
    // SAFETY: The factory and context are live; the sink is closed before the geometry is filled.
    unsafe {
        let Ok(path) = d.factory.CreatePathGeometry() else {
            return;
        };
        let Ok(sink) = path.Open() else {
            return;
        };
        sink.BeginFigure(crate::d2d_pt!(a.0, a.1), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(crate::d2d_pt!(b.0, b.1));
        sink.AddLine(crate::d2d_pt!(c.0, c.1));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        if sink.Close().is_ok() {
            d.ctx.FillGeometry(&path, &brush, None);
        }
    }
}

pub fn draw(
    d: &DrawCtx<'_>,
    area: D2D_RECT_F,
    thumb: Option<&ID2D1Bitmap>,
    hits: &mut SlideHitMap,
) {
    let col_gap = 12.0;
    let media_w = (area.right - area.left - col_gap - 12.0) * 0.62;
    let media_card = D2D_RECT_F {
        left: area.left + 6.0,
        top: area.top + 6.0,
        right: area.left + 6.0 + media_w,
        bottom: area.bottom - 6.0,
    };
    let vol_card = D2D_RECT_F {
        left: media_card.right + col_gap,
        top: area.top + 6.0,
        right: area.right - 6.0,
        bottom: area.bottom - 6.0,
    };

    // === LEFT: MEDIA PLAYER ===
    draw_glass_card(d.ctx, media_card, 14.0, d.alpha);
    let art_rect = D2D_RECT_F {
        left: media_card.left + 14.0,
        top: media_card.top + 14.0,
        right: media_card.left + 94.0,
        bottom: media_card.top + 94.0,
    };
    if d.media.media_active && !d.reduce_effects {
        stroke_rounded(
            d.ctx,
            D2D_RECT_F {
                left: art_rect.left - 2.0,
                top: art_rect.top - 2.0,
                right: art_rect.right + 2.0,
                bottom: art_rect.bottom + 2.0,
            },
            12.0,
            crate::theme::yellow(0.32 * d.alpha),
            3.0,
        );
    }
    fill_rounded(d.ctx, art_rect, 10.0, rgba(1.0, 1.0, 1.0, 0.05 * d.alpha));
    stroke_rounded(
        d.ctx,
        art_rect,
        10.0,
        crate::theme::orange(0.35 * d.alpha),
        1.0,
    );

    if !d.media.media_active {
        draw_text(
            d.ctx,
            &d.text.title_center,
            "♪",
            art_rect,
            text_muted(d.alpha),
        );
        draw_text(
            d.ctx,
            &d.text.title,
            "Nothing playing",
            D2D_RECT_F {
                left: art_rect.right + 16.0,
                top: media_card.top + 24.0,
                right: media_card.right - 14.0,
                bottom: media_card.top + 54.0,
            },
            text_primary(d.alpha),
        );
        draw_text(
            d.ctx,
            &d.text.caption,
            "Start Spotify, YouTube, or any media player",
            D2D_RECT_F {
                left: art_rect.right + 16.0,
                top: media_card.top + 56.0,
                right: media_card.right - 14.0,
                bottom: media_card.top + 78.0,
            },
            text_secondary(d.alpha),
        );
    } else {
        if let Some(bmp) = thumb {
            // SAFETY: Draws valid cached D2D thumbnail bitmap inside `art_rect`.
            unsafe {
                ID2D1RenderTarget::DrawBitmap(
                    d.ctx,
                    bmp,
                    Some(&art_rect),
                    d.alpha,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        } else {
            draw_text(
                d.ctx,
                &d.text.title_center,
                "♪",
                art_rect,
                with_alpha(d.accent, d.alpha),
            );
        }

        let tx = art_rect.right + 14.0;
        let tr = media_card.right - 14.0;
        draw_text_ellipsis(
            d,
            &d.text.body,
            &d.media.title,
            D2D_RECT_F {
                left: tx,
                top: media_card.top + 14.0,
                right: tr,
                bottom: media_card.top + 34.0,
            },
            text_primary(d.alpha),
        );
        draw_text_ellipsis(
            d,
            &d.text.caption,
            if d.media.artist.is_empty() {
                "Unknown artist"
            } else {
                &d.media.artist
            },
            D2D_RECT_F {
                left: tx,
                top: media_card.top + 36.0,
                right: tr,
                bottom: media_card.top + 54.0,
            },
            text_secondary(d.alpha),
        );

        // Transport controls
        let cy = media_card.top + 77.0;
        transport_btn(d, tx + 18.0, cy, 18.0, Icon::Prev, Action::MediaPrev, hits);
        let icon = if d.media.playing {
            Icon::Pause
        } else {
            Icon::Play
        };
        transport_btn(d, tx + 74.0, cy, 22.0, icon, Action::MediaPlayPause, hits);
        transport_btn(d, tx + 130.0, cy, 18.0, Icon::Next, Action::MediaNext, hits);

        // Progress bar + timestamps (clickable to seek)
        let bar_y = media_card.bottom - 22.0;
        let bar_rect = D2D_RECT_F {
            left: media_card.left + 14.0,
            top: bar_y,
            right: media_card.right - 14.0,
            bottom: bar_y + 5.0,
        };
        let seek_hit = D2D_RECT_F {
            left: bar_rect.left,
            top: bar_y - 8.0,
            right: bar_rect.right,
            bottom: bar_y + 12.0,
        };
        fill_rounded(d.ctx, bar_rect, 2.5, rgba(1.0, 1.0, 1.0, 0.10 * d.alpha));
        if d.media.duration_secs > 0 {
            hits.regions.push(HitRegion {
                rect: seek_hit,
                action: Action::MediaSeek(bar_rect.left, bar_rect.right, d.media.duration_secs),
            });
            let frac =
                (d.media.position_secs as f32 / d.media.duration_secs as f32).clamp(0.0, 1.0);
            let fw = (bar_rect.right - bar_rect.left) * frac;
            if fw > 2.0 {
                fill_rounded(
                    d.ctx,
                    D2D_RECT_F {
                        left: bar_rect.left,
                        top: bar_rect.top,
                        right: bar_rect.left + fw,
                        bottom: bar_rect.bottom,
                    },
                    2.5,
                    crate::theme::yellow(d.alpha),
                );
                // Bolt-shaped progress head
                let hx = bar_rect.left + fw;
                let hy = (bar_rect.top + bar_rect.bottom) * 0.5;
                if let Some(hb) = super::solid(d.ctx, crate::theme::bolt(d.alpha)) {
                    // SAFETY: Draws bolt-shaped progress head at `hx, hy` on valid D2D context.
                    unsafe {
                        d.ctx.DrawLine(
                            crate::d2d_pt!(hx + 2.0, hy - 5.0),
                            crate::d2d_pt!(hx - 1.5, hy),
                            &hb,
                            1.8,
                            None,
                        );
                        d.ctx.DrawLine(
                            crate::d2d_pt!(hx - 1.5, hy),
                            crate::d2d_pt!(hx + 1.5, hy),
                            &hb,
                            1.8,
                            None,
                        );
                        d.ctx.DrawLine(
                            crate::d2d_pt!(hx + 1.5, hy),
                            crate::d2d_pt!(hx - 2.0, hy + 5.0),
                            &hb,
                            1.8,
                            None,
                        );
                    }
                }
            }
            let pos_str = fmt_mmss(d.media.position_secs);
            let dur_str = fmt_mmss(d.media.duration_secs);
            draw_text(
                d.ctx,
                &d.text.caption,
                &pos_str,
                D2D_RECT_F {
                    left: bar_rect.left,
                    top: bar_y - 16.0,
                    right: bar_rect.left + 60.0,
                    bottom: bar_y - 1.0,
                },
                text_muted(d.alpha),
            );
            draw_text(
                d.ctx,
                &d.text.caption_right,
                &dur_str,
                D2D_RECT_F {
                    left: bar_rect.right - 60.0,
                    top: bar_y - 16.0,
                    right: bar_rect.right,
                    bottom: bar_y - 1.0,
                },
                text_muted(d.alpha),
            );
        }
    }

    // === RIGHT: SYSTEM VOLUME ===
    draw_glass_card(d.ctx, vol_card, 14.0, d.alpha);
    draw_text(
        d.ctx,
        &d.text.label,
        "SYSTEM VOLUME",
        D2D_RECT_F {
            left: vol_card.left + 14.0,
            top: vol_card.top + 12.0,
            right: vol_card.right - 14.0,
            bottom: vol_card.top + 28.0,
        },
        text_muted(d.alpha),
    );

    if !d.media.audio_available {
        let msg = d
            .media
            .audio_error
            .as_deref()
            .unwrap_or("Audio device unavailable");
        draw_text_ellipsis(
            d,
            &d.text.caption,
            msg,
            D2D_RECT_F {
                left: vol_card.left + 14.0,
                top: vol_card.top + 42.0,
                right: vol_card.right - 14.0,
                bottom: vol_card.bottom - 14.0,
            },
            rgba(0.96, 0.45, 0.55, d.alpha),
        );
        return;
    }

    let pct = (d.media.volume_scalar * 100.0).round() as u32;
    let vol_lbl = if d.media.muted {
        "Muted".to_string()
    } else {
        format!("{pct}%")
    };
    draw_text(
        d.ctx,
        &d.text.title,
        &vol_lbl,
        D2D_RECT_F {
            left: vol_card.left + 14.0,
            top: vol_card.top + 32.0,
            right: vol_card.right - 14.0,
            bottom: vol_card.top + 60.0,
        },
        if d.media.muted {
            text_muted(d.alpha)
        } else {
            with_alpha(d.accent, d.alpha)
        },
    );

    // Volume slider hit box + track
    let slider_box = D2D_RECT_F {
        left: vol_card.left + 14.0,
        top: vol_card.top + 66.0,
        right: vol_card.right - 14.0,
        bottom: vol_card.top + 96.0,
    };
    let track = D2D_RECT_F {
        left: slider_box.left,
        top: slider_box.top + 11.0,
        right: slider_box.right,
        bottom: slider_box.top + 19.0,
    };
    fill_rounded(d.ctx, track, 4.0, rgba(1.0, 1.0, 1.0, 0.10 * d.alpha));
    let fill_w = (track.right - track.left) * d.media.volume_scalar.clamp(0.0, 1.0);
    if fill_w > 2.0 {
        fill_rounded(
            d.ctx,
            D2D_RECT_F {
                left: track.left,
                top: track.top,
                right: track.left + fill_w,
                bottom: track.bottom,
            },
            4.0,
            if d.media.muted {
                text_muted(d.alpha)
            } else {
                with_alpha(d.accent, d.alpha)
            },
        );
    }
    let hov_slider = is_hovered(d.hover, slider_box);
    let knob_x = track.left + fill_w;
    let knob_y = (track.top + track.bottom) * 0.5;
    if !d.reduce_effects {
        super::fill_circle(
            d.ctx,
            knob_x,
            knob_y,
            if hov_slider { 10.5 } else { 8.5 },
            crate::theme::yellow(0.28 * d.alpha),
        );
    }
    super::fill_circle(
        d.ctx,
        knob_x,
        knob_y,
        if hov_slider { 6.5 } else { 5.2 },
        crate::theme::bolt(d.alpha),
    );
    hits.regions.push(HitRegion {
        rect: slider_box,
        action: Action::VolumeSlider(track.left, track.right),
    });

    // Active audio output device chip (click to cycle if multiple devices exist)
    let dev_chip = D2D_RECT_F {
        left: vol_card.left + 14.0,
        top: vol_card.bottom - 66.0,
        right: vol_card.right - 14.0,
        bottom: vol_card.bottom - 44.0,
    };
    let dev_hov = d.media.device_count > 1 && is_hovered(d.hover, dev_chip);
    fill_rounded(
        d.ctx,
        dev_chip,
        7.0,
        if dev_hov {
            with_alpha(d.accent, 0.22 * d.alpha)
        } else {
            rgba(1.0, 1.0, 1.0, 0.06 * d.alpha)
        },
    );
    if dev_hov {
        stroke_rounded(
            d.ctx,
            dev_chip,
            7.0,
            with_alpha(d.accent, 0.55 * d.alpha),
            1.0,
        );
    }
    let dev_label = if d.media.device_name.is_empty() {
        "Default Output".to_string()
    } else if d.media.device_count > 1 {
        format!("⇄ {}", d.media.device_name)
    } else {
        d.media.device_name.clone()
    };
    draw_text_ellipsis(
        d,
        &d.text.caption,
        &dev_label,
        D2D_RECT_F {
            left: dev_chip.left + 8.0,
            top: dev_chip.top,
            right: dev_chip.right - 8.0,
            bottom: dev_chip.bottom,
        },
        if dev_hov {
            text_primary(d.alpha)
        } else {
            text_secondary(d.alpha)
        },
    );
    if d.media.device_count > 1 {
        hits.regions.push(HitRegion {
            rect: dev_chip,
            action: Action::CycleAudioDevice,
        });
    }

    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: vol_card.left + 14.0,
            top: vol_card.bottom - 38.0,
            right: vol_card.right - 14.0,
            bottom: vol_card.bottom - 10.0,
        },
        if d.media.muted { "Unmute" } else { "Mute" },
        d.media.muted,
        Action::ToggleMute,
        hits,
    );
}

fn fmt_mmss(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}
