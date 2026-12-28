use super::{
    draw_glass_card, draw_ring, draw_text, fill_circle, text_muted, text_primary, text_secondary,
    with_alpha, DrawCtx,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::System::SystemInformation::GetLocalTime;

pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F) {
    // SAFETY: `GetLocalTime` writes to a stack `SYSTEMTIME`.
    let lt = unsafe { GetLocalTime() };
    let time_str = format!("{:02}:{:02}", lt.wHour, lt.wMinute);
    let sec_str = format!("{:02}", lt.wSecond);
    let greeting = match lt.wHour {
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        17..=21 => "Good evening",
        _ => "Good night",
    };
    let day = match lt.wDayOfWeek {
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        _ => "Saturday",
    };
    let month = match lt.wMonth {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        _ => "December",
    };
    let date_str = format!("{day}, {month} {}, {}", lt.wDay, lt.wYear);

    // Left: Glowing seconds ring
    let cy = (area.top + area.bottom) * 0.5;
    let ring_cx = area.left + 68.0;
    let ring_r = 46.0;
    let sec_frac = (f32::from(lt.wSecond) + f32::from(lt.wMilliseconds) / 1000.0) / 60.0;
    draw_ring(d, ring_cx, cy, ring_r, 4.5, sec_frac, true);
    if !d.reduce_effects {
        let breathe = 0.08 + 0.05 * ((d.anim_time * 1.4).sin() * 0.5 + 0.5);
        fill_circle(
            d.ctx,
            ring_cx,
            cy - ring_r - 5.0,
            2.0,
            with_alpha(d.accent, breathe * d.alpha),
        );
    }
    draw_text(
        d.ctx,
        &d.text.title_center,
        &sec_str,
        D2D_RECT_F {
            left: ring_cx - 30.0,
            top: cy - 18.0,
            right: ring_cx + 30.0,
            bottom: cy + 12.0,
        },
        with_alpha(d.accent, d.alpha),
    );
    draw_text(
        d.ctx,
        &d.text.caption_center,
        "SEC",
        D2D_RECT_F {
            left: ring_cx - 30.0,
            top: cy + 12.0,
            right: ring_cx + 30.0,
            bottom: cy + 28.0,
        },
        text_muted(d.alpha),
    );

    // Center: Large rolling-style time digits & greeting
    let text_x = area.left + 142.0;
    draw_text(
        d.ctx,
        &d.text.label,
        &greeting.to_uppercase(),
        D2D_RECT_F {
            left: text_x,
            top: area.top + 14.0,
            right: area.right - 160.0,
            bottom: area.top + 30.0,
        },
        with_alpha(d.accent, d.alpha),
    );
    // Vertical snap with gold afterimage in the first 250ms of each minute
    let snap_t = if !d.reduce_effects && lt.wSecond == 0 && lt.wMilliseconds < 250 {
        1.0 - f32::from(lt.wMilliseconds) / 250.0
    } else {
        0.0
    };
    if snap_t > 0.01 {
        draw_text(
            d.ctx,
            &d.text.hero,
            &time_str,
            D2D_RECT_F {
                left: text_x,
                top: area.top + 28.0 - snap_t * 10.0,
                right: area.right - 160.0,
                bottom: area.top + 92.0 - snap_t * 10.0,
            },
            crate::theme::yellow(0.35 * snap_t * d.alpha),
        );
    }
    draw_text(
        d.ctx,
        &d.text.hero,
        &time_str,
        D2D_RECT_F {
            left: text_x,
            top: area.top + 28.0 + snap_t * 4.0,
            right: area.right - 160.0,
            bottom: area.top + 92.0 + snap_t * 4.0,
        },
        text_primary(d.alpha),
    );
    draw_text(
        d.ctx,
        &d.text.body,
        &date_str,
        D2D_RECT_F {
            left: text_x,
            top: area.top + 96.0,
            right: area.right - 160.0,
            bottom: area.top + 120.0,
        },
        text_secondary(d.alpha),
    );

    // Right: Quick status summary card
    let card = D2D_RECT_F {
        left: area.right - 172.0,
        top: area.top + 12.0,
        right: area.right - 6.0,
        bottom: area.bottom - 12.0,
    };
    draw_glass_card(d.ctx, card, 14.0, d.alpha);
    draw_text(
        d.ctx,
        &d.text.label,
        "TODAY",
        D2D_RECT_F {
            left: card.left + 14.0,
            top: card.top + 12.0,
            right: card.right - 14.0,
            bottom: card.top + 28.0,
        },
        text_muted(d.alpha),
    );
    let goal = d.data.settings.water_goal_ml.max(1);
    let water_left = goal.saturating_sub(d.data.water.consumed_ml);
    fill_circle(
        d.ctx,
        card.left + 19.0,
        card.top + 43.0,
        3.5,
        with_alpha(d.accent, d.alpha),
    );
    draw_text(
        d.ctx,
        &d.text.caption,
        &format!("Water left: {water_left} ml"),
        D2D_RECT_F {
            left: card.left + 28.0,
            top: card.top + 33.0,
            right: card.right - 12.0,
            bottom: card.top + 53.0,
        },
        text_primary(d.alpha),
    );
    let next_task = d
        .data
        .todos
        .iter()
        .find(|t| !t.completed)
        .map(|t| format!("Next: {}", t.text))
        .unwrap_or_else(|| "No pending tasks".to_string());
    super::draw_text_ellipsis(
        d,
        &d.text.caption,
        &next_task,
        D2D_RECT_F {
            left: card.left + 14.0,
            top: card.top + 56.0,
            right: card.right - 12.0,
            bottom: card.top + 76.0,
        },
        text_secondary(d.alpha),
    );
    let rem_secs = d.data.focus.effective_remaining_secs(d.now_ms);
    let timer_txt = if d.data.focus.running {
        format!("Timer: {:02}:{:02}", rem_secs / 60, rem_secs % 60)
    } else if d.data.focus.sessions_today > 0 {
        format!("Focus: {} done today", d.data.focus.sessions_today)
    } else {
        "Timer: Ready".to_string()
    };
    draw_text(
        d.ctx,
        &d.text.caption,
        &timer_txt,
        D2D_RECT_F {
            left: card.left + 14.0,
            top: card.top + 80.0,
            right: card.right - 12.0,
            bottom: card.top + 100.0,
        },
        if d.data.focus.running {
            with_alpha(d.accent, d.alpha)
        } else {
            text_secondary(d.alpha)
        },
    );
}
