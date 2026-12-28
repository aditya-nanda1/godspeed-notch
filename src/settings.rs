use crate::input::TextTarget;
use crate::slides::{
    draw_glass_card, draw_pill_btn, draw_text, draw_text_ellipsis, fill_rounded, rgba,
    stroke_rounded, text_muted, text_primary, text_secondary, with_alpha, Action, DrawCtx,
    HitRegion, SlideHitMap,
};
use crate::theme;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1RenderTarget, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
};

pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F, logo: Option<&ID2D1Bitmap>, hits: &mut SlideHitMap) {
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

    // Left column: Water goal, Water alert, Break alert + Custom Reminder creator
    draw_stepper_row(
        d,
        left_card.left + 10.0,
        left_card.right - 10.0,
        left_card.top + 8.0,
        "Water Goal",
        &format!("{} ml", d.data.settings.water_goal_ml),
        Action::AdjustWaterGoal(-250),
        Action::AdjustWaterGoal(250),
        hits,
    );
    draw_stepper_row(
        d,
        left_card.left + 10.0,
        left_card.right - 10.0,
        left_card.top + 38.0,
        "Water Alert",
        &format!("{} min", d.data.settings.water_interval_mins),
        Action::AdjustWaterInterval(-5),
        Action::AdjustWaterInterval(5),
        hits,
    );
    draw_stepper_row(
        d,
        left_card.left + 10.0,
        left_card.right - 10.0,
        left_card.top + 68.0,
        "Break Alert",
        &format!("{} min", d.data.settings.break_interval_mins),
        Action::AdjustBreakInterval(-5),
        Action::AdjustBreakInterval(5),
        hits,
    );

    // Custom Reminder creation row at bottom of left card
    let input_rect = D2D_RECT_F {
        left: left_card.left + 10.0,
        top: left_card.top + 102.0,
        right: left_card.right - 110.0,
        bottom: left_card.top + 128.0,
    };
    let typing = d.active_input == Some(TextTarget::CustomReminderTitle);
    fill_rounded(d.ctx, input_rect, 7.0, rgba(0.0, 0.0, 0.0, 0.28 * d.alpha));
    stroke_rounded(
        d.ctx,
        input_rect,
        7.0,
        if typing {
            with_alpha(d.accent, 0.75 * d.alpha)
        } else {
            rgba(1.0, 1.0, 1.0, 0.14 * d.alpha)
        },
        1.0,
    );
    let hint = if typing {
        if d.input_text.is_empty() {
            "Reminder title..."
        } else {
            d.input_text
        }
    } else {
        "New reminder..."
    };
    draw_text_ellipsis(
        d,
        &d.text.caption,
        hint,
        D2D_RECT_F {
            left: input_rect.left + 7.0,
            top: input_rect.top,
            right: input_rect.right - 7.0,
            bottom: input_rect.bottom,
        },
        if typing && !d.input_text.is_empty() {
            text_primary(d.alpha)
        } else {
            text_muted(d.alpha)
        },
    );
    hits.regions.push(HitRegion {
        rect: input_rect,
        action: Action::FocusCustomReminderInput,
    });
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: left_card.right - 104.0,
            top: left_card.top + 102.0,
            right: left_card.right - 56.0,
            bottom: left_card.top + 128.0,
        },
        &format!("{}m", d.custom_interval_mins),
        false,
        Action::CycleCustomInterval,
        hits,
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: left_card.right - 50.0,
            top: left_card.top + 102.0,
            right: left_card.right - 10.0,
            bottom: left_card.top + 128.0,
        },
        "Add",
        true,
        Action::AddCustomReminder,
        hits,
    );

    // Right column: Logo + "GODSPEED ⚡" wordmark, Update, Reduce Effects, Monitor, Start with Windows
    let rx0 = right_card.left + 10.0;
    let rx1 = right_card.right - 10.0;
    let half_btn = (rx1 - rx0 - 8.0) * 0.5;

    if let Some(bmp) = logo {
        let logo_r = D2D_RECT_F {
            left: rx0,
            top: right_card.top + 8.0,
            right: rx0 + 22.0,
            bottom: right_card.top + 30.0,
        };
        // SAFETY: Draws cached 32x32 app logo bitmap inside `logo_r`.
        unsafe {
            ID2D1RenderTarget::DrawBitmap(
                d.ctx,
                bmp,
                Some(&logo_r),
                d.alpha,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }
    draw_text(
        d.ctx,
        &d.text.label,
        "GODSPEED",
        D2D_RECT_F {
            left: rx0 + 28.0,
            top: right_card.top + 8.0,
            right: rx0 + 115.0,
            bottom: right_card.top + 30.0,
        },
        theme::bolt(d.alpha),
    );
    let upd_lbl = d.update_msg.unwrap_or("Check Update");
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: rx0 + 118.0,
            top: right_card.top + 8.0,
            right: rx1,
            bottom: right_card.top + 30.0,
        },
        upd_lbl,
        false,
        Action::CheckForUpdates,
        hits,
    );

    let eff_lbl = if d.data.settings.reduce_effects {
        "Reduce Effects: On"
    } else {
        "Reduce Effects: Off"
    };
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: rx0,
            top: right_card.top + 36.0,
            right: rx0 + half_btn,
            bottom: right_card.top + 60.0,
        },
        eff_lbl,
        d.data.settings.reduce_effects,
        Action::ToggleReduceEffects,
        hits,
    );

    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: rx0 + half_btn + 8.0,
            top: right_card.top + 36.0,
            right: rx1,
            bottom: right_card.top + 60.0,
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
            top: right_card.top + 68.0,
            right: rx1,
            bottom: right_card.top + 94.0,
        },
        start_lbl,
        d.data.settings.start_with_windows,
        Action::ToggleStartWithWindows,
        hits,
    );

    draw_text(
        d.ctx,
        &d.text.label,
        "SIGNATURE THEMES",
        D2D_RECT_F {
            left: rx0,
            top: right_card.top + 102.0,
            right: rx1,
            bottom: right_card.top + 118.0,
        },
        text_muted(d.alpha),
    );
    let themes = [
        ("GOLD", 0u8),
        ("CAP", 1),
        ("DOOM", 2),
        ("CYCLOPS", 3),
        ("PANTHER", 4),
    ];
    let gap = 4.0;
    let bw = ((rx1 - rx0) - gap * 4.0) / 5.0;
    for (i, (label, id)) in themes.iter().enumerate() {
        let l = rx0 + i as f32 * (bw + gap);
        draw_pill_btn(
            d,
            D2D_RECT_F {
                left: l,
                top: right_card.top + 122.0,
                right: l + bw,
                bottom: right_card.top + 148.0,
            },
            label,
            d.data.settings.theme_id == *id,
            Action::SelectTheme(*id),
            hits,
        );
    }

    // Keep the theme selector visually isolated. The old reminder-count line
    // occupied the same vertical band as the theme buttons on compact panels,
    // causing the text and buttons to overlap. Reminder creation remains in
    // the left column; active reminders are surfaced through the alert UI.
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
    let bot = top + 24.0;
    draw_text(
        d.ctx,
        &d.text.caption,
        label,
        D2D_RECT_F {
            left,
            top,
            right: left + 90.0,
            bottom: bot,
        },
        text_secondary(d.alpha),
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: right - 122.0,
            top,
            right: right - 96.0,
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
            left: right - 94.0,
            top,
            right: right - 28.0,
            bottom: bot,
        },
        text_primary(d.alpha),
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: right - 26.0,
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
