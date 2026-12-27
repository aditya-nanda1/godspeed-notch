use super::{
    draw_glass_card, draw_pill_btn, draw_text, draw_text_ellipsis, fill_rounded, is_hovered, rgba,
    stroke_rounded, text_muted, text_primary, text_secondary, with_alpha, Action, DrawCtx,
    HitRegion, SlideHitMap,
};
use crate::input::TextTarget;
use crate::persistence::ReminderKind;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F, hits: &mut SlideHitMap) {
    // Left column (220 px): Create custom reminder form (in-app only)
    let form = D2D_RECT_F {
        left: area.left + 6.0,
        top: area.top + 6.0,
        right: area.left + 218.0,
        bottom: area.bottom - 6.0,
    };
    draw_glass_card(d.ctx, form, 14.0, d.alpha);
    draw_text(
        d.ctx,
        &d.text.label,
        "NEW REMINDER",
        D2D_RECT_F {
            left: form.left + 12.0,
            top: form.top + 10.0,
            right: form.right - 12.0,
            bottom: form.top + 24.0,
        },
        with_alpha(d.accent, d.alpha),
    );

    let input_rect = D2D_RECT_F {
        left: form.left + 12.0,
        top: form.top + 30.0,
        right: form.right - 12.0,
        bottom: form.top + 58.0,
    };
    let typing = d.active_input == Some(TextTarget::CustomReminderTitle);
    fill_rounded(d.ctx, input_rect, 8.0, rgba(0.0, 0.0, 0.0, 0.28 * d.alpha));
    stroke_rounded(
        d.ctx,
        input_rect,
        8.0,
        if typing {
            with_alpha(d.accent, 0.75 * d.alpha)
        } else {
            rgba(1.0, 1.0, 1.0, 0.14 * d.alpha)
        },
        1.0,
    );
    let display_txt = if typing {
        if d.input_text.is_empty() {
            "Type reminder title..."
        } else {
            d.input_text
        }
    } else {
        "Click to type reminder..."
    };
    draw_text_ellipsis(
        d,
        &d.text.caption,
        display_txt,
        D2D_RECT_F {
            left: input_rect.left + 8.0,
            top: input_rect.top,
            right: input_rect.right - 8.0,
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
            left: form.left + 12.0,
            top: form.top + 66.0,
            right: form.left + 106.0,
            bottom: form.top + 94.0,
        },
        &format!("Every {}m", d.custom_interval_mins),
        false,
        Action::CycleCustomInterval,
        hits,
    );
    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: form.left + 112.0,
            top: form.top + 66.0,
            right: form.right - 12.0,
            bottom: form.top + 94.0,
        },
        "Add",
        true,
        Action::AddCustomReminder,
        hits,
    );
    draw_text(
        d.ctx,
        &d.text.caption,
        "In-app cards (click × to dismiss)",
        D2D_RECT_F {
            left: form.left + 12.0,
            top: form.bottom - 24.0,
            right: form.right - 12.0,
            bottom: form.bottom - 6.0,
        },
        text_muted(d.alpha),
    );

    // Right column: Reminder cards
    let list_l = form.right + 12.0;
    let list_r = area.right - 6.0;
    if d.data.reminders.is_empty() {
        let empty = D2D_RECT_F {
            left: list_l,
            top: area.top + 6.0,
            right: list_r,
            bottom: area.bottom - 6.0,
        };
        draw_glass_card(d.ctx, empty, 14.0, d.alpha);
        draw_text(
            d.ctx,
            &d.text.body,
            "All caught up — no active reminders",
            D2D_RECT_F {
                left: empty.left + 20.0,
                top: empty.top,
                right: empty.right - 20.0,
                bottom: empty.bottom,
            },
            text_secondary(d.alpha),
        );
        return;
    }

    let card_h = 38.0;
    for (i, rem) in d.data.reminders.iter().take(3).enumerate() {
        let cy = area.top + 6.0 + i as f32 * (card_h + 6.0);
        let card = D2D_RECT_F {
            left: list_l,
            top: cy,
            right: list_r,
            bottom: cy + card_h,
        };
        let hov = is_hovered(d.hover, card);
        fill_rounded(
            d.ctx,
            card,
            11.0,
            rgba(1.0, 1.0, 1.0, if hov { 0.08 } else { 0.05 } * d.alpha),
        );
        let badge_col = match rem.kind {
            ReminderKind::Water => d.accent,
            ReminderKind::Break => rgba(0.56, 0.38, 0.98, 1.0),
            ReminderKind::Custom => rgba(0.96, 0.45, 0.72, 1.0),
        };
        stroke_rounded(
            d.ctx,
            card,
            11.0,
            with_alpha(badge_col, 0.35 * d.alpha),
            1.0,
        );
        draw_text_ellipsis(
            d,
            &d.text.body,
            &rem.title,
            D2D_RECT_F {
                left: card.left + 12.0,
                top: card.top + 2.0,
                right: card.right - 74.0,
                bottom: card.top + 21.0,
            },
            text_primary(d.alpha),
        );
        draw_text_ellipsis(
            d,
            &d.text.caption,
            &format!("{} · {}", rem.created_hhmm, rem.body),
            D2D_RECT_F {
                left: card.left + 12.0,
                top: card.top + 19.0,
                right: card.right - 74.0,
                bottom: card.bottom - 2.0,
            },
            text_secondary(d.alpha),
        );
        let dismiss = D2D_RECT_F {
            left: card.right - 34.0,
            top: card.top + 7.0,
            right: card.right - 8.0,
            bottom: card.bottom - 7.0,
        };
        fill_rounded(
            d.ctx,
            dismiss,
            8.0,
            rgba(
                1.0,
                1.0,
                1.0,
                if is_hovered(d.hover, dismiss) {
                    0.16
                } else {
                    0.07
                } * d.alpha,
            ),
        );
        draw_text(
            d.ctx,
            &d.text.caption_center,
            "×",
            dismiss,
            text_primary(d.alpha),
        );
        hits.regions.push(HitRegion {
            rect: dismiss,
            action: Action::DismissReminder(rem.id),
        });
    }
}
