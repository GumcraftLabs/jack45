//! Slint proof of concept for ADR 0001. Not part of the product.
#[path = "../../common/motion.rs"]
mod motion;

use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let app = App::new()?;
    let rows: Vec<TrackRow> = (0..10_000)
        .map(|i| TrackRow {
            title: SharedString::from(format!("Canción de prueba número {i}")),
            artist: SharedString::from(format!("Artista {}", i % 97)),
            duration: SharedString::from(format!("{}:{:02}", 2 + i % 4, i % 60)),
        })
        .collect();
    let model = Rc::new(VecModel::from(rows));
    let _ = model.row_count();
    app.set_tracks(ModelRc::from(model));

    let timer = Rc::new(Timer::default());
    let start = |app: &App, timer: &Timer| {
        let weak = app.as_weak();
        let started = Instant::now();
        timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
            if let Some(app) = weak.upgrade() {
                let pose = motion::pose(started.elapsed().as_secs_f32());
                app.set_moustache_angle(pose.moustache_deg);
                app.set_hat_angle(pose.hat_deg);
                app.set_hat_ty(pose.hat_ty);
            }
        });
    };
    if std::env::var_os("POC_LOADER").is_some() {
        app.set_loader_on(true);
        start(&app, &timer);
    }
    {
        let weak = app.as_weak();
        let timer = timer.clone();
        app.on_toggle_loader(move || {
            if let Some(app) = weak.upgrade() {
                let on = !app.get_loader_on();
                app.set_loader_on(on);
                if on {
                    start(&app, &timer);
                } else {
                    timer.stop();
                }
            }
        });
    }
    app.run()
}
