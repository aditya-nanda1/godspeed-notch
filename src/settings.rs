use crate::persistence::AccentMode;
use crate::slides::{
    draw_glass_card, draw_pill_btn, draw_text, text_primary, text_secondary, with_alpha, Action,
    DrawCtx, SlideHitMap,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F, hits: &mut SlideHitMap) {
    let col_w = (area.right - area.left - 24.0) * 0.5;
    let left_card = D2D_RECT_F {
        left: area.left + 6.0,
        top: area.top + 6.0,
        right: area.left + 6.0 + col_w,
        bottom: area.bottom - 6.0,
    };
    let right_card = D2D_RECT_F {
        left: left_card.right + 12.0,
        top: area.top + 6.0,
        right: area.right - 6.0,
        bottom: area.bottom - 6.0,
    };

    draw_glass_card(d.ctx, left_card, 14.0, d.alpha);
    draw_glass_card(d.ctx, right_card, 14.0, d.alpha);

    // Left column: Water goal, Water reminder, Break reminder
    draw_stepper_row(
        d,
        left_card.left + 12.0,
        left_card.right - 12.0,
        left_card.top + 12.0,
        "Water Goal",
        &format!("{} ml", d.data.settings.water_goal_ml),
        Action::AdjustWaterGoal(-250),
        Action::AdjustWaterGoal(250),
        hits,
    );
    draw_stepper_row(
        d,
        left_card.left + 12.0,
        left_card.right - 12.0,
        left_card.top + 50.0,
        "Water Alert",
        &format!("{} min", d.data.settings.water_interval_mins),
        Action::AdjustWaterInterval(-5),
        Action::AdjustWaterInterval(5),
        hits,
    );
    draw_stepper_row(
        d,
        left_card.left + 12.0,
        left_card.right - 12.0,
        left_card.top + 88.0,
        "Break Alert",
        &format!("{} min", d.data.settings.break_interval_mins),
        Action::AdjustBreakInterval(-5),
        Action::AdjustBreakInterval(5),
        hits,
    );

    // Right column: Reduce Effects, Accent, Monitor, Start with Windows
    let rx0 = right_card.left + 12.0;
    let rx1 = right_card.right - 12.0;
    let half_btn = (rx1 - rx0 - 8.0) * 0.5;

    let eff_lbl = if d.data.settings.reduce_effects {
        "Reduce Effects: On"
    } else {
        "Reduce Effects: Off"
    };
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: rx0,
            top: right_card.top + 12.0,
            right: rx0 + half_btn,
            bottom: right_card.top + 42.0,
        },
        eff_lbl,
        d.data.settings.reduce_effects,
        Action::ToggleReduceEffects,
        hits,
    );

    let acc_lbl = match d.data.settings.accent_mode {
        AccentMode::Auto => "Accent: Auto",
        AccentMode::Cyan => "Accent: Cyan",
        AccentMode::Violet => "Accent: Violet",
        AccentMode::Pink => "Accent: Pink",
    };
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: rx0 + half_btn + 8.0,
            top: right_card.top + 12.0,
            right: rx1,
            bottom: right_card.top + 42.0,
        },
        acc_lbl,
        false,
        Action::CycleAccent,
        hits,
    );

    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: rx0,
            top: right_card.top + 52.0,
            right: rx1,
            bottom: right_card.top + 82.0,
        },
        &format!("Monitor: {}", d.monitor_label),
        false,
        Action::CycleMonitor,
        hits,
    );

    let start_lbl = if d.data.settings.start_with_windows {
        "Start with Windows: On"
    } else {
        "Start with Windows: Off"
    };
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: rx0,
            top: right_card.top + 92.0,
            right: rx1,
            bottom: right_card.top + 122.0,
        },
        start_lbl,
        d.data.settings.start_with_windows,
        Action::ToggleStartWithWindows,
        hits,
    );
    let _ = with_alpha;
}

#[allow(clippy::too_many_arguments)]
fn draw_stepper_row(
    d: &DrawCtx<'_>,
    left: f32,
    right: f32,
    top: f32,
    label: &str,
    val: &str,
    dec: Action,
    inc: Action,
    hits: &mut SlideHitMap,
) {
    let bot = top + 28.0;
    draw_text(
        d.ctx,
        &d.text.caption,
        label,
        D2D_RECT_F {
            left,
            top,
            right: left + 100.0,
            bottom: bot,
        },
        text_secondary(d.alpha),
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: right - 128.0,
            top,
            right: right - 100.0,
            bottom: bot,
        },
        "−",
        false,
        dec,
        hits,
    );
    draw_text(
        d.ctx,
        &d.text.caption_center,
        val,
        D2D_RECT_F {
            left: right - 98.0,
            top,
            right: right - 30.0,
            bottom: bot,
        },
        text_primary(d.alpha),
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: right - 28.0,
            top,
            right,
            bottom: bot,
        },
        "+",
        false,
        inc,
        hits,
    );
}
