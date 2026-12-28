use super::{
    draw_glass_card, draw_text, draw_text_ellipsis, fill_rounded, text_muted, text_primary,
    text_secondary, with_alpha, DrawCtx,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

/// Compact, bounds-aware weekly overview. Every text block is clipped to its own region.
pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F) {
    let pad = 8.0;
    let gap = 10.0;
    let left = area.left + pad;
    let top = area.top + pad;
    let right = area.right - pad;
    let bottom = area.bottom - pad;
    let available_w = (right - left).max(40.0);
    let available_h = (bottom - top).max(40.0);
    let col = ((available_w - gap) * 0.5).max(20.0);
    let water = D2D_RECT_F {
        left,
        top,
        right: left + col,
        bottom,
    };
    let focus = D2D_RECT_F {
        left: water.right + gap,
        top,
        right,
        bottom,
    };
    draw_glass_card(d.ctx, water, 13.0, d.alpha);
    draw_glass_card(d.ctx, focus, 13.0, d.alpha);

    let title_h = 18.0;
    let title_top = top + 10.0;
    draw_text_ellipsis(
        d,
        &d.text.label,
        "HYDRATION · 7 DAYS",
        D2D_RECT_F {
            left: water.left + 12.0,
            top: title_top,
            right: water.right - 10.0,
            bottom: title_top + title_h,
        },
        with_alpha(d.accent, d.alpha),
    );

    let goal = d.data.settings.water_goal_ml.max(1) as f32;
    let mut days: Vec<f32> = d
        .data
        .water
        .history
        .iter()
        .rev()
        .take(6)
        .rev()
        .map(|day| (day.consumed_ml as f32 / day.goal_ml.max(1) as f32).clamp(0.0, 1.0))
        .collect();
    days.push((d.data.water.consumed_ml as f32 / goal).clamp(0.0, 1.0));

    let graph_top = (top + 38.0).min(bottom - 42.0);
    let graph_bottom = (bottom - 32.0).max(graph_top + 8.0);
    let graph_h = (graph_bottom - graph_top).max(8.0);
    let slot = ((water.right - water.left - 24.0) / 7.0).max(4.0);
    for i in 0..7 {
        let frac = days.get(i).copied().unwrap_or(0.0);
        let x = water.left + 12.0 + i as f32 * slot + 2.0;
        let w = (slot - 4.0).max(2.0);
        let track = D2D_RECT_F {
            left: x,
            top: graph_top,
            right: x + w,
            bottom: graph_bottom,
        };
        fill_rounded(
            d.ctx,
            track,
            4.0,
            super::rgba(1.0, 1.0, 1.0, 0.065 * d.alpha),
        );
        if frac > 0.0 {
            let h = (graph_h * frac).max(3.0);
            fill_rounded(
                d.ctx,
                D2D_RECT_F {
                    left: x,
                    top: graph_bottom - h,
                    right: x + w,
                    bottom: graph_bottom,
                },
                4.0,
                with_alpha(d.accent, (0.48 + frac * 0.45) * d.alpha),
            );
        }
    }
    let current_pct = (d.data.water.consumed_ml as f32 / goal * 100.0).round() as u32;
    draw_text_ellipsis(
        d,
        &d.text.caption,
        &format!(
            "TODAY  ·  {} ml  ·  {}%",
            d.data.water.consumed_ml, current_pct
        ),
        D2D_RECT_F {
            left: water.left + 12.0,
            top: bottom - 25.0,
            right: water.right - 10.0,
            bottom: bottom - 8.0,
        },
        text_secondary(d.alpha),
    );

    draw_text_ellipsis(
        d,
        &d.text.label,
        "FOCUS PERFORMANCE",
        D2D_RECT_F {
            left: focus.left + 12.0,
            top: title_top,
            right: focus.right - 10.0,
            bottom: title_top + title_h,
        },
        with_alpha(d.accent, d.alpha),
    );

    // Scale the hero typography and vertical slots to the actual panel height.
    let hero_top = top + 34.0;
    let hero_bottom = (hero_top + (available_h * 0.38).clamp(32.0, 54.0)).min(bottom - 42.0);
    draw_text_ellipsis(
        d,
        &d.text.hero,
        &format!("{}m", d.data.focus.minutes_today),
        D2D_RECT_F {
            left: focus.left + 12.0,
            top: hero_top,
            right: focus.right - 10.0,
            bottom: hero_bottom,
        },
        text_primary(d.alpha),
    );
    let focused_y = (hero_bottom + 1.0).min(bottom - 36.0);
    draw_text_ellipsis(
        d,
        &d.text.caption,
        "FOCUSED TODAY",
        D2D_RECT_F {
            left: focus.left + 14.0,
            top: focused_y,
            right: focus.right - 10.0,
            bottom: focused_y + 16.0,
        },
        text_muted(d.alpha),
    );
    let sessions = d.data.focus.sessions_today;
    let status = if d.data.focus.running {
        let remain = d.data.focus.effective_remaining_secs(d.now_ms);
        format!("ACTIVE · {:02}:{:02} LEFT", remain / 60, remain % 60)
    } else {
        format!(
            "{sessions} SESSION{} COMPLETED",
            if sessions == 1 { "" } else { "S" }
        )
    };
    draw_text_ellipsis(
        d,
        &d.text.caption,
        &status,
        D2D_RECT_F {
            left: focus.left + 12.0,
            top: bottom - 25.0,
            right: focus.right - 10.0,
            bottom: bottom - 8.0,
        },
        text_secondary(d.alpha),
    );
}
