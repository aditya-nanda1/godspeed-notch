use super::{
    draw_glass_card, draw_text, draw_text_ellipsis, solid, text_muted, text_primary,
    text_secondary, with_alpha, DrawCtx,
};
use crate::system::{fmt_gb, fmt_uptime};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D_RECT_F,
};

pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F) {
    let half_w = (area.right - area.left - 24.0) * 0.5;
    let graph_bot = area.bottom - 34.0;
    let cpu_card = D2D_RECT_F {
        left: area.left + 6.0,
        top: area.top + 6.0,
        right: area.left + 6.0 + half_w,
        bottom: graph_bot,
    };
    let ram_card = D2D_RECT_F {
        left: cpu_card.right + 12.0,
        top: area.top + 6.0,
        right: area.right - 6.0,
        bottom: graph_bot,
    };

    let cpu_sub = match &d.sys.cpu_pct {
        Ok(pct) => format!("{pct:.0}%"),
        Err(err) => err.clone(),
    };
    let cpu_val = d.sys.cpu_pct.as_ref().ok().map(|v| format!("{v:.0}%"));
    draw_metric_graph(
        d,
        cpu_card,
        "CPU UTILIZATION",
        cpu_val.as_deref().unwrap_or(&cpu_sub),
        d.cpu_samples,
        d.sample_head,
        crate::theme::yellow(1.0),
        d.sys.cpu_pct.is_err(),
    );

    let (ram_val, ram_err) = match &d.sys.ram {
        Ok((used, total, pct)) => (
            format!("{} / {} ({pct:.0}%)", fmt_gb(*used), fmt_gb(*total)),
            false,
        ),
        Err(err) => (err.clone(), true),
    };
    draw_metric_graph(
        d,
        ram_card,
        "MEMORY",
        &ram_val,
        d.ram_samples,
        d.sample_head,
        crate::theme::orange(1.0),
        ram_err,
    );

    // Bottom info strip: Free Disk | Uptime | Battery
    let strip = D2D_RECT_F {
        left: area.left + 6.0,
        top: graph_bot + 6.0,
        right: area.right - 6.0,
        bottom: area.bottom - 2.0,
    };
    draw_glass_card(d.ctx, strip, 9.0, d.alpha);

    let col_w = (strip.right - strip.left) / 3.0;
    let disk_txt = match &d.sys.disk_free_bytes {
        Ok(b) => format!("Disk Free: {}", fmt_gb(*b)),
        Err(e) => format!("Disk: {e}"),
    };
    let uptime_txt = format!("Uptime: {}", fmt_uptime(d.sys.uptime_secs));
    let bat_txt = match &d.sys.battery {
        Ok(b) => {
            if !b.present {
                if b.ac_online {
                    "Power: AC Online".to_string()
                } else {
                    "Battery: None".to_string()
                }
            } else {
                let pct = b.percent.unwrap_or(0);
                if b.charging {
                    format!("Battery: {pct}% (Charging)")
                } else {
                    format!("Battery: {pct}%")
                }
            }
        }
        Err(e) => format!("Battery: {e}"),
    };

    for (i, txt) in [disk_txt, uptime_txt, bat_txt].into_iter().enumerate() {
        let r = D2D_RECT_F {
            left: strip.left + i as f32 * col_w + 10.0,
            top: strip.top,
            right: strip.left + (i + 1) as f32 * col_w - 8.0,
            bottom: strip.bottom,
        };
        draw_text_ellipsis(d, &d.text.caption, &txt, r, text_secondary(d.alpha));
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_metric_graph(
    d: &DrawCtx<'_>,
    card: D2D_RECT_F,
    title: &str,
    right_label: &str,
    samples: &[Option<f32>; 60],
    head: usize,
    color: D2D1_COLOR_F,
    is_error: bool,
) {
    draw_glass_card(d.ctx, card, 14.0, d.alpha);
    draw_text(
        d.ctx,
        &d.text.label,
        title,
        D2D_RECT_F {
            left: card.left + 14.0,
            top: card.top + 8.0,
            right: card.left + 120.0,
            bottom: card.top + 24.0,
        },
        text_muted(d.alpha),
    );

    draw_text_ellipsis(
        d,
        &d.text.caption_right,
        right_label,
        D2D_RECT_F {
            left: card.left + 100.0,
            top: card.top + 8.0,
            right: card.right - 14.0,
            bottom: card.top + 24.0,
        },
        if is_error {
            super::rgba(0.96, 0.45, 0.55, d.alpha)
        } else {
            with_alpha(color, d.alpha)
        },
    );

    let g = D2D_RECT_F {
        left: card.left + 14.0,
        top: card.top + 30.0,
        right: card.right - 14.0,
        bottom: card.bottom - 10.0,
    };
    let gw = (g.right - g.left).max(1.0);
    let gh = (g.bottom - g.top).max(1.0);

    if let Some(base) = solid(d.ctx, super::rgba(1.0, 1.0, 1.0, 0.08 * d.alpha)) {
        // SAFETY: Draws baseline inside valid card rect.
        unsafe {
            d.ctx.DrawLine(
                crate::d2d_pt!(g.left, g.bottom),
                crate::d2d_pt!(g.right, g.bottom),
                &base,
                1.0,
                None,
            );
        }
    }

    let Some(brush) = solid(d.ctx, with_alpha(color, 0.95 * d.alpha)) else {
        return;
    };
    let glow_brush = if !d.reduce_effects {
        solid(d.ctx, with_alpha(color, 0.24 * d.alpha))
    } else {
        None
    };
    let core_brush = solid(d.ctx, crate::theme::bolt(0.85 * d.alpha));
    // SAFETY: Builds a multi-figure path geometry skipping `None` samples.
    unsafe {
        if let Ok(geo) = d.factory.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                let mut open_fig = false;
                for i in 0..60 {
                    let idx = (head + i) % 60;
                    if let Some(val) = samples[idx] {
                        let x = g.left + (i as f32 / 59.0) * gw;
                        let y = g.bottom - (val.clamp(0.0, 100.0) / 100.0) * (gh - 4.0) - 2.0;
                        let p = crate::d2d_pt!(x, y);
                        if !open_fig {
                            sink.BeginFigure(p, D2D1_FIGURE_BEGIN_HOLLOW);
                            open_fig = true;
                        } else {
                            sink.AddLine(p);
                        }
                    } else if open_fig {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        open_fig = false;
                    }
                }
                if open_fig {
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                }
                if sink.Close().is_ok() {
                    if let Some(gb) = glow_brush {
                        d.ctx.DrawGeometry(&geo, &gb, 5.5, None);
                    }
                    d.ctx.DrawGeometry(&geo, &brush, 2.0, None);
                    if let Some(cb) = core_brush {
                        d.ctx.DrawGeometry(&geo, &cb, 0.75, None);
                    }
                }
            }
        }
    }
    let _ = text_primary;
}
