use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuEngineInfo {
    pub available: bool,
    pub adapter_name: String,
    pub backend: String,
    pub device_type: String,
    pub driver: String,
    pub driver_info: String,
    pub max_texture_dim: u32,
    pub error: Option<String>,
}

/// Probes DirectX 12 primary (only instantiating Vulkan / GL fallback if DX12 is unavailable).
pub fn probe_gpu_engine() -> GpuEngineInfo {
    let dx12_instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..Default::default()
    });

    let adapter = pollster::block_on(dx12_instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))
    .ok()
    .or_else(|| {
        let fallback_instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..Default::default()
        });
        pollster::block_on(fallback_instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .ok()
    })
    .or_else(|| {
        pollster::block_on(dx12_instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: true,
        }))
        .ok()
    });

    match adapter {
        Some(ad) => {
            let info = ad.get_info();
            let limits = ad.limits();
            GpuEngineInfo {
                available: true,
                adapter_name: info.name,
                backend: format!("{:?}", info.backend),
                device_type: format!("{:?}", info.device_type),
                driver: info.driver,
                driver_info: info.driver_info,
                max_texture_dim: limits.max_texture_dimension_2d,
                error: None,
            }
        }
        None => GpuEngineInfo {
            available: false,
            adapter_name: "CPU Fallback".to_string(),
            backend: "None".to_string(),
            device_type: "Cpu".to_string(),
            driver: String::new(),
            driver_info: String::new(),
            max_texture_dim: 4096,
            error: Some("No DirectX 12 / Vulkan GPU adapter detected".to_string()),
        },
    }
}
