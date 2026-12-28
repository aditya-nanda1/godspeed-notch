use super::{
    draw_glass_card, draw_pill_btn, draw_text, fill_rounded, solid, stroke_rounded, text_muted,
    text_primary, text_secondary, with_alpha, Action, DrawCtx, SlideHitMap,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;

pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F, hits: &mut SlideHitMap) {
    let goal = d.data.settings.water_goal_ml.max(1);
    let consumed = d.data.water.consumed_ml;
    let remaining = goal.saturating_sub(consumed);
    let frac = (consumed as f32 / goal as f32).clamp(0.0, 1.0);
    let pct = ((consumed as f32 / goal as f32) * 100.0).round() as u32;

    // Left: Liquid vessel with animated wave & droplet ripple
    let vessel = D2D_RECT_F {
        left: area.left + 8.0,
        top: area.top + 8.0,
        right: area.left + 104.0,
        bottom: area.bottom - 8.0,
    };
    draw_glass_card(d.ctx, vessel, 16.0, d.alpha);
    draw_liquid_wave(d, vessel, frac);

    if consumed >= goal {
        draw_text(
            d.ctx,
            &d.text.caption_center,
            "GOAL ★",
            D2D_RECT_F {
                left: vessel.left,
                top: vessel.top + 10.0,
                right: vessel.right,
                bottom: vessel.top + 28.0,
            },
            with_alpha(d.accent, d.alpha),
        );
    }
    draw_text(
        d.ctx,
        &d.text.title_center,
        &format!("{pct}%"),
        vessel,
        text_primary(d.alpha),
    );

    // Center: Stats + +250ml, +500ml, Undo
    let cx = vessel.right + 18.0;
    draw_text(
        d.ctx,
        &d.text.label,
        "DAILY HYDRATION",
        D2D_RECT_F {
            left: cx,
            top: area.top + 10.0,
            right: cx + 230.0,
            bottom: area.top + 26.0,
        },
        with_alpha(d.accent, d.alpha),
    );
    draw_text(
        d.ctx,
        &d.text.title,
        &format!("{consumed} / {goal} ml"),
        D2D_RECT_F {
            left: cx,
            top: area.top + 28.0,
            right: cx + 230.0,
            bottom: area.top + 56.0,
        },
        text_primary(d.alpha),
    );
    let rem_txt = if remaining == 0 {
        "Daily goal reached!".to_string()
    } else {
        format!("{remaining} ml remaining")
    };
    let mut streak = 0usize;
    for day in d.data.water.history.iter().rev() {
        if day.consumed_ml >= day.goal_ml {
            streak += 1;
        } else {
            break;
        }
    }
    if consumed >= goal {
        streak += 1;
    }
    draw_text(
        d.ctx,
        &d.text.caption,
        &format!("⚡ {streak}-day streak"),
        D2D_RECT_F {
            left: cx + 120.0,
            top: area.top + 56.0,
            right: cx + 228.0,
            bottom: area.top + 76.0,
        },
        with_alpha(d.accent, d.alpha),
    );
    draw_text(
        d.ctx,
        &d.text.caption,
        &rem_txt,
        D2D_RECT_F {
            left: cx,
            top: area.top + 56.0,
            right: cx + 230.0,
            bottom: area.top + 76.0,
        },
        text_secondary(d.alpha),
    );

    let btn_y = area.top + 86.0;
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: cx,
            top: btn_y,
            right: cx + 76.0,
            bottom: btn_y + 30.0,
        },
        "+250 ml",
        true,
        Action::WaterAdd(250),
        hits,
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: cx + 84.0,
            top: btn_y,
            right: cx + 160.0,
            bottom: btn_y + 30.0,
        },
        "+500 ml",
        true,
        Action::WaterAdd(500),
        hits,
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: cx + 168.0,
            top: btn_y,
            right: cx + 228.0,
            bottom: btn_y + 30.0,
        },
        "Undo",
        false,
        Action::WaterUndo,
        hits,
    );

    // 7-day graph behind a toggle
    if !d.data.settings.water_show_history {
        draw_pill_btn(
            d,
            D2D_RECT_F {
                left: area.right - 148.0,
                top: area.top + 10.0,
                right: area.right - 8.0,
                bottom: area.top + 38.0,
            },
            "Show 7-Day Graph",
            false,
            Action::ToggleWaterHistory,
            hits,
        );
        return;
    }

    // Right: 7-day history bar graph
    let graph = D2D_RECT_F {
        left: area.right - 210.0,
        top: area.top + 8.0,
        right: area.right - 6.0,
        bottom: area.bottom - 8.0,
    };
    draw_glass_card(d.ctx, graph, 14.0, d.alpha);
    draw_text(
        d.ctx,
        &d.text.label,
        "7-DAY HISTORY",
        D2D_RECT_F {
            left: graph.left + 12.0,
            top: graph.top + 8.0,
            right: graph.right - 62.0,
            bottom: graph.top + 24.0,
        },
        text_muted(d.alpha),
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: graph.right - 58.0,
            top: graph.top + 5.0,
            right: graph.right - 8.0,
            bottom: graph.top + 25.0,
        },
        "Hide",
        false,
        Action::ToggleWaterHistory,
        hits,
    );

    let bar_top = graph.top + 32.0;
    let bar_bot = graph.bottom - 22.0;
    let bar_h = (bar_bot - bar_top).max(10.0);
    let slot_w = (graph.right - graph.left - 24.0) / 7.0;

    // Build 7 slots: up to 6 history days + today
    let hist = &d.data.water.history;
    let hist_take = hist.len().min(6);
    let start_idx = hist.len().saturating_sub(hist_take);
    let empty_slots = 6usize.saturating_sub(hist_take);

    for i in 0..7 {
        let bx = graph.left + 12.0 + i as f32 * slot_w + 4.0;
        let bw = (slot_w - 8.0).max(6.0);
        let (val_frac, lbl, is_today) = if i == 6 {
            (frac, "Now".to_string(), true)
        } else if i < empty_slots {
            (0.0, "—".to_string(), false)
        } else {
            let day = &hist[start_idx + (i - empty_slots)];
            let f = (day.consumed_ml as f32 / day.goal_ml.max(1) as f32).clamp(0.0, 1.0);
            let short = day.date.get(8..10).unwrap_or("D").to_string();
            (f, short, false)
        };

        fill_rounded(
            d.ctx,
            D2D_RECT_F {
                left: bx,
                top: bar_top,
                right: bx + bw,
                bottom: bar_bot,
            },
            4.0,
            super::rgba(1.0, 1.0, 1.0, 0.06 * d.alpha),
        );
        if val_frac > 0.01 {
            let fill_h = bar_h * val_frac;
            fill_rounded(
                d.ctx,
                D2D_RECT_F {
                    left: bx,
                    top: bar_bot - fill_h,
                    right: bx + bw,
                    bottom: bar_bot,
                },
                4.0,
                with_alpha(d.accent, if is_today { 0.95 } else { 0.55 } * d.alpha),
            );
        }
        draw_text(
            d.ctx,
            &d.text.caption_center,
            &lbl,
            D2D_RECT_F {
                left: bx - 3.0,
                top: bar_bot + 2.0,
                right: bx + bw + 3.0,
                bottom: graph.bottom - 2.0,
            },
            if is_today {
                with_alpha(d.accent, d.alpha)
            } else {
                text_muted(d.alpha)
            },
        );
    }
}

fn draw_liquid_wave(d: &DrawCtx<'_>, vessel: D2D_RECT_F, frac: f32) {
    if frac <= 0.005 {
        return;
    }
    let inner_l = vessel.left + 2.0;
    let inner_r = vessel.right - 2.0;
    let inner_b = vessel.bottom - 2.0;
    let inner_h = (vessel.bottom - vessel.top - 4.0).max(1.0);
    let surface_y = inner_b - inner_h * frac;
    let amp = if d.reduce_effects { 0.0 } else { 3.5 };
    let phase = d.anim_time * 3.2;

    // SAFETY: Creates a path geometry for the liquid wave inside the vessel bounds.
    unsafe {
        if let Ok(geo) = d.factory.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(crate::d2d_pt!(inner_l, inner_b), D2D1_FIGURE_BEGIN_FILLED);
                let steps = 16;
                for i in 0..=steps {
                    let t = i as f32 / steps as f32;
                    let x = inner_l + (inner_r - inner_l) * t;
                    let y = (surface_y + (t * std::f32::consts::TAU + phase).sin() * amp)
                        .clamp(vessel.top + 2.0, inner_b);
                    sink.AddLine(crate::d2d_pt!(x, y));
                }
                sink.AddLine(crate::d2d_pt!(inner_r, inner_b));
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                if sink.Close().is_ok() {
                    if let Some(b) = solid(d.ctx, crate::theme::orange(0.28 * d.alpha)) {
                        d.ctx.FillGeometry(&geo, &b, None);
                    }
                    if let Some(crest) = solid(d.ctx, crate::theme::yellow(0.85 * d.alpha)) {
                        d.ctx.DrawGeometry(&geo, &crest, 1.5, None);
                    }
                }
            }
        }
    }

    // Droplet ripple on +250/+500 ml
    if !d.reduce_effects {
        if let Some(age) = d.droplet_age {
            if age < 0.7 {
                let t = age / 0.7;
                let rx = 8.0 + t * 28.0;
                let ry = 3.0 + t * 7.0;
                if let Some(b) = solid(d.ctx, with_alpha(d.accent, (1.0 - t) * 0.65 * d.alpha)) {
                    // SAFETY: Strokes droplet ripple ellipse at the water surface.
                    unsafe {
                        d.ctx.DrawEllipse(
                            &D2D1_ELLIPSE {
                                point: crate::d2d_pt!((inner_l + inner_r) * 0.5, surface_y),
                                radiusX: rx,
                                radiusY: ry,
                            },
                            &b,
                            1.5,
                            None,
                        );
                    }
                }
            }
        }
    }
    let _ = stroke_rounded;
}
