//! `--benchmark <file>`: drives resizing, sidebar dragging, and scrolling, then writes frame times.

use std::{f32::consts::TAU, fmt::Write as _, path::PathBuf, time::Instant};

use gpui_kit::{Context, Window};

use crate::{Hyve, shell::Side};

const WARM_UP: f32 = 4.0;
const PHASE: f32 = 6.0;
const PHASES: [&str; 3] = ["size", "sidebar", "scroll"];

pub(crate) struct Benchmark {
    output: PathBuf,
    started: Instant,
    last: Option<(Instant, usize)>,
    /// Milliseconds between frames, per phase.
    frames: [Vec<f32>; 3],
    /// Milliseconds spent building and painting a frame, per phase.
    work: [Vec<f32>; 3],
    size_step: u32,
}

impl Hyve {
    pub(crate) fn start_benchmark(&mut self, output: PathBuf, cx: &mut Context<Self>) {
        let (frames, work) = Default::default();
        self.benchmark = Some(Benchmark { output, started: Instant::now(), last: None, frames, work, size_step: 0 });
        cx.notify();
    }

    /// Called at the start of every render.
    pub(crate) fn benchmark_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut benchmark) = self.benchmark.take() else { return };
        window.request_animation_frame();
        let now = Instant::now();
        let seconds = now.duration_since(benchmark.started).as_secs_f32() - WARM_UP;
        if seconds < 0.0 {
            self.benchmark = Some(benchmark);
            return;
        }
        let phase = (seconds / PHASE) as usize;
        if let Some((last, last_phase)) = benchmark.last
            && last_phase == phase
            && phase < PHASES.len()
        {
            benchmark.frames[phase].push(now.duration_since(last).as_secs_f32() * 1000.0);
        }
        benchmark.last = Some((now, phase));
        if phase < PHASES.len() {
            // Deferred work runs once the frame has been drawn.
            cx.defer_in(window, move |this, _, _| {
                if let Some(benchmark) = &mut this.benchmark {
                    benchmark.work[phase].push(now.elapsed().as_secs_f32() * 1000.0);
                }
            });
        }
        let into = seconds - phase as f32 * PHASE;
        self.resizing = None;
        match phase {
            0 => {
                let step = (into / 0.6) as u32 + 1;
                if step != benchmark.size_step {
                    benchmark.size_step = step;
                    self.save(cx, |settings| settings.size = if step.is_multiple_of(2) { 220.0 } else { 320.0 });
                }
            }
            1 => {
                self.resizing = Some(Side::Left);
                self.left_width = 260.0 + 70.0 * (TAU * into / 2.0).sin();
            }
            2 => self.gallery.scroll_to(into * 2500.0, false),
            _ => {
                if let Err(error) = std::fs::write(&benchmark.output, report(&benchmark, self.order.len())) {
                    log::error!(target: "hyve", "could not write the benchmark: {error}");
                }
                cx.quit();
                return;
            }
        }
        self.benchmark = Some(benchmark);
    }
}

fn report(benchmark: &Benchmark, items: usize) -> String {
    let mut text = format!("items {items}\nphase kind frames p50_ms p95_ms p99_ms max_ms over_16.7ms\n");
    for (index, name) in PHASES.iter().enumerate() {
        for (kind, values) in [("interval", &benchmark.frames[index]), ("work", &benchmark.work[index])] {
            let mut sorted = values.clone();
            sorted.sort_by(f32::total_cmp);
            let at = |part: f32| {
                let last = sorted.len().saturating_sub(1);
                sorted.get(((sorted.len() as f32 * part) as usize).min(last)).copied().unwrap_or(0.0)
            };
            let slow = sorted.iter().filter(|value| **value > 16.7).count();
            let _ = writeln!(
                text,
                "{name} {kind} {} {:.1} {:.1} {:.1} {:.1} {slow}",
                sorted.len(),
                at(0.5),
                at(0.95),
                at(0.99),
                at(1.0)
            );
        }
    }
    text
}
