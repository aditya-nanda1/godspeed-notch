use super::{draw_glass_card, draw_text, solid, text_muted, text_primary, with_alpha, DrawCtx};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D_RECT_F,
};

pub fn draw(d: &DrawCtx<'_>, area: D2D_RECT_F) {
    let half_w = (area.right - area.left - 24.0) * 0.5;
    let cpu_card = D2D_RECT_F {
        left: area.left + 6.0,
        top: area.top + 8.0,
        right: area.left + 6.0 + half_w,
        bottom: area.bottom - 8.0,
    };
    let ram_card = D2D_RECT_F {
        left: cpu_card.right + 12.0,
        top: area.top + 8.0,
        right: area.right - 6.0,
        bottom: area.bottom - 8.0,
    };

    draw_metric_graph(
        d,
        cpu_card,
        "CPU UTILIZATION",
        d.cpu_samples,
        d.sample_head,
        d.accent,
    );
    draw_metric_graph(
        d,
        ram_card,
        "PHYSICAL MEMORY",
        d.ram_samples,
        d.sample_head,
        super::rgba(0.62, 0.44, 0.98, 1.0),
    );
}

fn draw_metric_graph(
    d: &DrawCtx<'_>,
    card: D2D_RECT_F,
    title: &str,
    samples: &[Option<f32>; 60],
    head: usize,
    color: D2D1_COLOR_F,
) {
    draw_glass_card(d.ctx, card, 14.0, d.alpha);
    draw_text(
        d.ctx,
        &d.text.label,
        title,
        D2D_RECT_F {
            left: card.left + 14.0,
            top: card.top + 10.0,
            right: card.right - 70.0,
            bottom: card.top + 26.0,
        },
        text_muted(d.alpha),
    );

    let latest = samples[(head + 59) % 60];
    let val_str = latest
        .map(|v| format!("{v:.0}%"))
        .unwrap_or_else(|| "—".to_string());
    draw_text(
        d.ctx,
        &d.text.title,
        &val_str,
        D2D_RECT_F {
            left: card.right - 76.0,
            top: card.top + 6.0,
            right: card.right - 14.0,
            bottom: card.top + 32.0,
        },
        with_alpha(color, d.alpha),
    );

    let g = D2D_RECT_F {
        left: card.left + 14.0,
        top: card.top + 36.0,
        right: card.right - 14.0,
        bottom: card.bottom - 14.0,
    };
    let gw = (g.right - g.left).max(1.0);
    let gh = (g.bottom - g.top).max(1.0);

    // Baseline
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

    // Plot connected segments, breaking figure on `None` so gaps stay gaps
    let Some(brush) = solid(d.ctx, with_alpha(color, 0.95 * d.alpha)) else {
        return;
    };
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
                    d.ctx.DrawGeometry(&geo, &brush, 2.0, None);
                }
            }
        }
    }
    let _ = text_primary;
}
