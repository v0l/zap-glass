use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct Pictures {
    pub missing: u32,
    pub decoded: u32,
    pub decode_ms: f32,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Report {
    pub page: &'static str,
    pub via: &'static str,
    pub first_ms: f32,
    pub full_ms: f32,
    pub frames: u32,
    pub decoded: u32,
    pub ui_decode_ms: f32,
}

pub struct Arrival {
    at: Instant,
    report: Report,
    built: bool,
}

impl Arrival {
    pub fn start(page: &'static str, via: &'static str) -> Arrival {
        Arrival {
            built: false,
            at: Instant::now(),
            report: Report {
                page,
                via,
                first_ms: 0.0,
                full_ms: 0.0,
                frames: 0,
                decoded: 0,
                ui_decode_ms: 0.0,
            },
        }
    }

    pub fn build(&mut self) {
        self.built = true;
    }

    pub fn so_far(&self) -> Report {
        self.report.clone()
    }

    pub fn painted(&mut self, loading: bool, pictures: Pictures) -> Option<Report> {
        if !self.built {
            return None;
        }
        let ms = self.at.elapsed().as_secs_f32() * 1000.0;
        let r = &mut self.report;
        r.frames += 1;
        r.decoded += pictures.decoded;
        r.ui_decode_ms += pictures.decode_ms;
        if r.frames == 1 {
            r.first_ms = ms;
            tracing::info!(
                page = r.page,
                via = r.via,
                ms,
                decoded = pictures.decoded,
                ui_decode_ms = pictures.decode_ms,
                missing = pictures.missing,
                "page first frame"
            );
        }
        if loading || pictures.missing > 0 {
            return None;
        }
        r.full_ms = ms;
        tracing::info!(
            page = r.page,
            via = r.via,
            ms,
            frames = r.frames,
            decoded = r.decoded,
            ui_decode_ms = r.ui_decode_ms,
            "page complete"
        );
        Some(r.clone())
    }
}
