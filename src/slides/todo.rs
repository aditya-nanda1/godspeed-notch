use super::{
    draw_glass_card, draw_pill_btn, draw_text, draw_text_ellipsis, fill_rounded, is_hovered, rgba,
    stroke_rounded, text_muted, text_primary, text_secondary, with_alpha, Action, DrawCtx,
    HitRegion, SlideHitMap,
};
use crate::input::TextTarget;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F, hits: &mut SlideHitMap) {
    // Top input bar: IME text field + Add button
    let input_rect = D2D_RECT_F {
        left: area.left + 8.0,
        top: area.top + 6.0,
        right: area.right - 84.0,
        bottom: area.top + 34.0,
    };
    let typing = d.active_input == Some(TextTarget::Todo);
    fill_rounded(d.ctx, input_rect, 9.0, rgba(0.0, 0.0, 0.0, 0.28 * d.alpha));
    stroke_rounded(
        d.ctx,
        input_rect,
        9.0,
        if typing {
            with_alpha(d.accent, 0.75 * d.alpha)
        } else {
            rgba(1.0, 1.0, 1.0, 0.14 * d.alpha)
        },
        1.0,
    );
    let prompt = if typing {
        if d.input_text.is_empty() {
            "Type a task and press Enter..."
        } else {
            d.input_text
        }
    } else {
        "Click to add a to-do..."
    };
    draw_text_ellipsis(
        d,
        &d.text.caption,
        prompt,
        D2D_RECT_F {
            left: input_rect.left + 10.0,
            top: input_rect.top,
            right: input_rect.right - 10.0,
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
        action: Action::FocusTodoInput,
    });

    draw_pill_btn(
        d,
        D2D_RECT_F {
            left: area.right - 76.0,
            top: area.top + 6.0,
            right: area.right - 8.0,
            bottom: area.top + 34.0,
        },
        "Add",
        true,
        Action::AddTodo,
        hits,
    );

    // Scrollable list box
    let list_rect = D2D_RECT_F {
        left: area.left + 8.0,
        top: area.top + 42.0,
        right: area.right - 8.0,
        bottom: area.bottom - 4.0,
    };
    hits.todo_list_rect = Some(list_rect);
    draw_glass_card(d.ctx, list_rect, 12.0, d.alpha);

    if d.data.todos.is_empty() {
        draw_text(
            d.ctx,
            &d.text.caption_center,
            "No tasks yet — add your first to-do above",
            list_rect,
            text_secondary(d.alpha),
        );
        return;
    }

    // Clip rows to list_rect
    // SAFETY: Pushes an axis-aligned clip rect onto the valid D2D context and pops it after drawing.
    unsafe {
        d.ctx.PushAxisAlignedClip(
            &list_rect,
            windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );
    }

    let row_h = 28.0;
    for (i, item) in d.data.todos.iter().enumerate() {
        let ry = list_rect.top + 6.0 + i as f32 * row_h - d.todo_scroll;
        if ry + row_h < list_rect.top || ry > list_rect.bottom {
            continue;
        }
        let row = D2D_RECT_F {
            left: list_rect.left + 6.0,
            top: ry,
            right: list_rect.right - 6.0,
            bottom: ry + row_h - 2.0,
        };
        if is_hovered(d.hover, row) {
            fill_rounded(d.ctx, row, 7.0, rgba(1.0, 1.0, 1.0, 0.06 * d.alpha));
        }

        let check_rect = D2D_RECT_F {
            left: row.left + 6.0,
            top: row.top + 5.0,
            right: row.left + 22.0,
            bottom: row.top + 21.0,
        };
        if item.completed {
            fill_rounded(d.ctx, check_rect, 5.0, with_alpha(d.accent, 0.85 * d.alpha));
            draw_text(
                d.ctx,
                &d.text.caption_center,
                "✓",
                check_rect,
                rgba(0.04, 0.06, 0.12, d.alpha),
            );
        } else {
            stroke_rounded(
                d.ctx,
                check_rect,
                5.0,
                rgba(1.0, 1.0, 1.0, 0.35 * d.alpha),
                1.2,
            );
        }

        let toggle_zone = D2D_RECT_F {
            left: row.left,
            top: row.top,
            right: row.right - 34.0,
            bottom: row.bottom,
        };
        hits.regions.push(HitRegion {
            rect: toggle_zone,
            action: Action::ToggleTodo(item.id),
        });

        draw_text_ellipsis(
            d,
            &d.text.caption,
            &item.text,
            D2D_RECT_F {
                left: check_rect.right + 10.0,
                top: row.top,
                right: row.right - 36.0,
                bottom: row.bottom,
            },
            if item.completed {
                text_muted(d.alpha)
            } else {
                text_primary(d.alpha)
            },
        );
        // Lightning strike-through for completed tasks
        if item.completed {
            if let Some(sb) = super::solid(d.ctx, crate::theme::yellow(0.70 * d.alpha)) {
                let sy = (row.top + row.bottom) * 0.5;
                let sx0 = check_rect.right + 10.0;
                let sx1 = row.right - 40.0;
                let sm = (sx0 + sx1) * 0.5;
                // SAFETY: Draws lightning strike-through across completed task text.
                unsafe {
                    d.ctx.DrawLine(
                        crate::d2d_pt!(sx0, sy + 1.0),
                        crate::d2d_pt!(sm - 4.0, sy - 2.0),
                        &sb,
                        1.2,
                        None,
                    );
                    d.ctx.DrawLine(
                        crate::d2d_pt!(sm - 4.0, sy - 2.0),
                        crate::d2d_pt!(sm + 4.0, sy + 2.0),
                        &sb,
                        1.2,
                        None,
                    );
                    d.ctx.DrawLine(
                        crate::d2d_pt!(sm + 4.0, sy + 2.0),
                        crate::d2d_pt!(sx1, sy - 1.0),
                        &sb,
                        1.2,
                        None,
                    );
                }
            }
        }

        let del = D2D_RECT_F {
            left: row.right - 28.0,
            top: row.top + 3.0,
            right: row.right - 4.0,
            bottom: row.bottom - 3.0,
        };
        if is_hovered(d.hover, del) {
            fill_rounded(d.ctx, del, 6.0, rgba(0.96, 0.35, 0.45, 0.25 * d.alpha));
        }
        draw_text(
            d.ctx,
            &d.text.caption_center,
            "×",
            del,
            text_secondary(d.alpha),
        );
        hits.regions.push(HitRegion {
            rect: del,
            action: Action::DeleteTodo(item.id),
        });
    }

    // SAFETY: Pops the axis-aligned clip pushed above.
    unsafe {
        d.ctx.PopAxisAlignedClip();
    }
}
