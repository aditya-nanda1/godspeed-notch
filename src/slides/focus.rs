use super::{
    draw_glass_card, draw_pill_btn, draw_ring, draw_text, fill_rounded, stroke_rounded,
    text_primary, text_secondary, with_alpha, Action, DrawCtx, SlideHitMap,
};
use crate::persistence::FocusPhase;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F, hits: &mut SlideHitMap) {
    let f = &d.data.focus;
    let total = f.current_phase_duration_secs().max(1);
    let rem = f.effective_remaining_secs(d.now_ms);
    let frac = (rem as f32 / total as f32).clamp(0.0, 1.0);
    let mins = rem / 60;
    let secs = rem % 60;

    let cy = (area.top + area.bottom) * 0.5;
    let ring_cx = area.left + 72.0;
    let pulse = if f.running && !d.reduce_effects {
        1.0 + 0.025 * (d.anim_time * 3.2).sin()
    } else {
        1.0
    };
    draw_ring(d, ring_cx, cy, 48.0 * pulse, 5.0, frac, f.running);
    draw_text(
        d.ctx,
        &d.text.title_center,
        &format!("{mins:02}:{secs:02}"),
        D2D_RECT_F {
            left: ring_cx - 42.0,
            top: cy - 16.0,
            right: ring_cx + 42.0,
            bottom: cy + 16.0,
        },
        text_primary(d.alpha),
    );

    let x0 = area.left + 148.0;
    let phase_lbl = match f.phase {
        FocusPhase::Work => format!("FOCUS SESSION · {} MIN", f.preset.work_mins()),
        FocusPhase::Break => format!("SHORT BREAK · {} MIN", f.preset.break_mins()),
    };
    draw_text(
        d.ctx,
        &d.text.label,
        &phase_lbl,
        D2D_RECT_F {
            left: x0,
            top: area.top + 14.0,
            right: area.right - 92.0,
            bottom: area.top + 30.0,
        },
        with_alpha(d.accent, d.alpha),
    );
    if !f.running {
        draw_pill_btn(
            d,
            D2D_RECT_F {
                left: area.right - 84.0,
                top: area.top + 10.0,
                right: area.right - 12.0,
                bottom: area.top + 32.0,
            },
            &format!("{} ↻", f.preset.label()),
            false,
            Action::FocusCyclePreset,
            hits,
        );
    }

    let status_txt = if f.completed_alert_pending {
        "Session complete!"
    } else if f.running {
        "In progress — survives sleep & restart"
    } else if rem < total && rem > 0 {
        "Paused"
    } else {
        "Ready to start"
    };
    draw_text(
        d.ctx,
        &d.text.body,
        status_txt,
        D2D_RECT_F {
            left: x0,
            top: area.top + 34.0,
            right: area.right - 12.0,
            bottom: area.top + 58.0,
        },
        text_secondary(d.alpha),
    );

    let btn_y = area.top + 68.0;
    let primary_lbl = if f.running {
        "Pause"
    } else if rem < total && rem > 0 {
        "Resume"
    } else {
        "Start"
    };
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: x0,
            top: btn_y,
            right: x0 + 96.0,
            bottom: btn_y + 32.0,
        },
        primary_lbl,
        true,
        Action::FocusStartPause,
        hits,
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: x0 + 106.0,
            top: btn_y,
            right: x0 + 190.0,
            bottom: btn_y + 32.0,
        },
        "Reset",
        false,
        Action::FocusReset,
        hits,
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: x0 + 200.0,
            top: btn_y,
            right: x0 + 284.0,
            bottom: btn_y + 32.0,
        },
        "Skip",
        false,
        Action::FocusSkip,
        hits,
    );

    if f.completed_alert_pending {
        let alert = D2D_RECT_F {
            left: x0,
            top: btn_y + 40.0,
            right: area.right - 12.0,
            bottom: area.bottom - 8.0,
        };
        fill_rounded(d.ctx, alert, 10.0, with_alpha(d.accent, 0.16 * d.alpha));
        stroke_rounded(
            d.ctx,
            alert,
            10.0,
            with_alpha(d.accent, 0.50 * d.alpha),
            1.0,
        );
        draw_text(
            d.ctx,
            &d.text.caption,
            "Timer finished — click to dismiss alert",
            D2D_RECT_F {
                left: alert.left + 12.0,
                top: alert.top,
                right: alert.right - 12.0,
                bottom: alert.bottom,
            },
            text_primary(d.alpha),
        );
        hits.regions.push(super::HitRegion {
            rect: alert,
            action: Action::DismissFocusAlert,
        });
    } else {
        let stats_txt = if f.sessions_today == 0 {
            "Today: 0 sessions completed".to_string()
        } else if f.sessions_today == 1 {
            format!("Today: 1 session · {} min focused", f.minutes_today)
        } else {
            format!(
                "Today: {} sessions · {} min focused",
                f.sessions_today, f.minutes_today
            )
        };
        draw_text(
            d.ctx,
            &d.text.caption,
            &stats_txt,
            D2D_RECT_F {
                left: x0,
                top: btn_y + 42.0,
                right: area.right - 12.0,
                bottom: area.bottom - 10.0,
            },
            super::text_muted(d.alpha),
        );
        let _ = draw_glass_card;
    }
}
