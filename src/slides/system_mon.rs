use super::{
    draw_glass_card, draw_text, draw_text_ellipsis, fill_rounded, solid, text_muted,
    text_secondary, with_alpha, DrawCtx,
};
use crate::system::{fmt_gb, fmt_uptime};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

/// Bounds-aware system dashboard showing CPU, memory and system status.
pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F) {
    let pad = 6.0;
    let left = area.left + pad;
    let right = area.right - pad;
    let top = area.top + pad;
    let bottom = area.bottom - pad;
    let width = (right - left).max(30.0);
    let height = (bottom - top).max(30.0);
    let strip_h = 26.0_f32.min(height * 0.25);
    let graph_bottom = (bottom - strip_h - 8.0).max(top + 38.0);
    let card_h = (graph_bottom - top).max(32.0);
    let card_gap = 8.0;

    let card_w = ((width - card_gap) / 2.0).max(30.0);

    let cpu_card = D2D_RECT_F {
        left,
        top,
        right: left + card_w,
        bottom: top + card_h,
    };
    let ram_card = D2D_RECT_F {
        left: cpu_card.right + card_gap,
        top,
        right,
        bottom: top + card_h,
    };

    let cpu_label = d
        .sys
        .cpu_pct
        .as_ref()
        .map(|v| format!("{v:.0}%"))
        .unwrap_or_else(|e| e.clone());
    draw_metric(
        d,
        cpu_card,
        "CPU",
        &cpu_label,
        if d.sys.cpu_pct.is_ok() {
            "Total system load"
        } else {
            ""
        },
        d.sys.cpu_pct.is_err(),
        d.cpu_samples,
        d.sample_head,
        crate::theme::yellow(1.0),
    );

    let (ram_label, ram_detail, ram_error) = match &d.sys.ram {
        Ok((used, total, pct)) => (
            format!("{pct:.0}%"),
            format!(
                "{:.1} GB used of {:.1} GB",
                *used as f64 / 1_073_741_824.0,
                *total as f64 / 1_073_741_824.0,
            ),
            false,
        ),
        Err(e) => (e.clone(), String::new(), true),
    };
    draw_metric(
        d,
        ram_card,
        "MEMORY",
        &ram_label,
        &ram_detail,
        ram_error,
        d.ram_samples,
        d.sample_head,
        crate::theme::orange(1.0),
    );

    let strip = D2D_RECT_F {
        left,
        top: graph_bottom + 6.0,
        right,
        bottom,
    };
    draw_glass_card(d.ctx, strip, 9.0, d.alpha);
    let items = [
        match &d.sys.disk_free_bytes {
            Ok(b) => format!("DISK | {} FREE", fmt_gb(*b)),
            Err(_) => "DISK | N/A".into(),
        },
        format!("UPTIME | {}", fmt_uptime(d.sys.uptime_secs)),
        match &d.sys.battery {
            Ok(b) if b.present => format!(
                "BATTERY | {}%{}",
                b.percent.unwrap_or(0),
                if b.charging { " CHARGING" } else { "" }
            ),
            Ok(b) if b.ac_online => "POWER | AC".into(),
            Ok(_) => "BATTERY | N/A".into(),
            Err(_) => "POWER | N/A".into(),
        },
    ];
    let col_w = (strip.right - strip.left) / 3.0;
    for (i, item) in items.iter().enumerate() {
        let x0 = strip.left + i as f32 * col_w + 7.0;
        let x1 = strip.left + (i + 1) as f32 * col_w - 5.0;
        draw_text_ellipsis(
            d,
            &d.text.caption,
            item,
            D2D_RECT_F {
                left: x0,
                top: strip.top + 4.0,
                right: x1,
                bottom: strip.bottom - 3.0,
            },
            text_secondary(d.alpha),
        );
    }
}

fn draw_metric(
    d: &DrawCtx<'_>,
    card: D2D_RECT_F,
    title: &str,
    value: &str,
    detail: &str,
    is_error: bool,
    samples: &[Option<f32>; 60],
    head: usize,
    color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    draw_glass_card(d.ctx, card, 12.0, d.alpha);
    draw_text_ellipsis(
        d,
        &d.text.label,
        title,
        D2D_RECT_F {
            left: card.left + 10.0,
            top: card.top + 8.0,
            right: card.right - 8.0,
            bottom: card.top + 23.0,
        },
        text_muted(d.alpha),
    );
    draw_text(
        d.ctx,
        &d.text.hero,
        value,
        D2D_RECT_F {
            left: card.left + 12.0,
            top: card.top + 24.0,
            right: card.right - 12.0,
            bottom: card.top + 78.0,
        },
        if is_error {
            super::rgba(0.96, 0.45, 0.55, d.alpha)
        } else {
            with_alpha(color, d.alpha)
        },
    );
    if !detail.is_empty() {
        draw_text_ellipsis(
            d,
            &d.text.caption,
            detail,
            D2D_RECT_F {
                left: card.left + 14.0,
                top: card.top + 76.0,
                right: card.right - 12.0,
                bottom: card.top + 96.0,
            },
            text_secondary(d.alpha),
        );
    }

    let graph = graph_rect(card, (card.bottom - card.top - 17.0).max(98.0), 8.0);
    let gw = (graph.right - graph.left).max(1.0);
    let gh = (graph.bottom - graph.top).max(1.0);
    if let Some(base) = solid(d.ctx, super::rgba(1.0, 1.0, 1.0, 0.07 * d.alpha)) {
        // SAFETY: Draws a baseline within the graph rectangle.
        unsafe {
            d.ctx.DrawLine(
                crate::d2d_pt!(graph.left, graph.bottom),
                crate::d2d_pt!(graph.right, graph.bottom),
                &base,
                1.0,
                None,
            );
        }
    }
    if let Some(brush) = solid(d.ctx, with_alpha(color, 0.95 * d.alpha)) {
        // SAFETY: Creates a transient path and adds only finite points inside the graph bounds.
        unsafe {
            if let Ok(geo) = d.factory.CreatePathGeometry() {
                if let Ok(sink) = geo.Open() {
                    let mut open = false;
                    for i in 0..60 {
                        let idx = (head + i) % 60;
                        if let Some(v) = samples[idx] {
                            let p = crate::d2d_pt!(
                                graph.left + i as f32 / 59.0 * gw,
                                graph.bottom - v.clamp(0.0, 100.0) / 100.0 * (gh - 2.0)
                            );
                            if !open {
                                sink.BeginFigure(p, windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_HOLLOW);
                                open = true;
                            } else {
                                sink.AddLine(p);
                            }
                        } else if open {
                            sink.EndFigure(
                                windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_OPEN,
                            );
                            open = false;
                        }
                    }
                    if open {
                        sink.EndFigure(
                            windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_OPEN,
                        );
                    }
                    if sink.Close().is_ok() {
                        d.ctx.DrawGeometry(&geo, &brush, 1.6, None);
                    }
                }
            }
        }
    }
    // A compact utilization rail remains visible before enough history has accumulated.
    let latest = samples[(head + 59) % 60].unwrap_or(0.0).clamp(0.0, 100.0);
    let rail = D2D_RECT_F {
        left: card.left + 10.0,
        top: card.bottom - 8.0,
        right: card.right - 10.0,
        bottom: card.bottom - 5.0,
    };
    fill_rounded(d.ctx, rail, 1.5, super::rgba(1.0, 1.0, 1.0, 0.06 * d.alpha));
    if latest > 0.0 {
        fill_rounded(
            d.ctx,
            D2D_RECT_F {
                right: rail.left + (rail.right - rail.left) * latest / 100.0,
                ..rail
            },
            1.5,
            with_alpha(color, d.alpha),
        );
    }
}

fn graph_rect(card: D2D_RECT_F, top_offset: f32, bottom_offset: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: card.left + 10.0,
        top: card.top + top_offset,
        right: card.right - 10.0,
        bottom: (card.bottom - bottom_offset).max(card.top + top_offset + 2.0),
    }
}
