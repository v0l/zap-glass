use std::sync::Arc;

use anyhow::Result;
use glass_bench::Gpu;
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct AdapterReport {
    pub name: String,
    pub backend: String,
    pub device_type: String,
    pub driver: String,
    pub chosen: bool,
}

pub fn report(instance: &wgpu::Instance, chosen: &wgpu::AdapterInfo) -> Vec<AdapterReport> {
    pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()))
        .into_iter()
        .map(|a| {
            let i = a.get_info();
            AdapterReport {
                chosen: i.name == chosen.name
                    && i.backend == chosen.backend
                    && i.device_type == chosen.device_type,
                name: i.name,
                backend: format!("{:?}", i.backend),
                device_type: format!("{:?}", i.device_type),
                driver: i.driver,
            }
        })
        .collect()
}

pub fn open(software: bool) -> Result<(Arc<Gpu>, Vec<AdapterReport>)> {
    let gpu = if software {
        Gpu::software()?
    } else {
        Gpu::headless()?
    };
    let adapters = report(&gpu.instance, &gpu.adapter.get_info());
    Ok((Arc::new(gpu), adapters))
}

pub fn log_adapters(chosen: &str, adapters: &[AdapterReport]) {
    tracing::info!(chosen, count = adapters.len(), "gpu adapter chosen");
    for a in adapters.iter().filter(|a| !a.chosen) {
        tracing::info!(
            name = %a.name,
            backend = %a.backend,
            device_type = %a.device_type,
            "gpu adapter not used, the library picks the one that can present"
        );
    }
}
