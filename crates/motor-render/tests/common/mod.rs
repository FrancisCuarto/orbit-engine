use std::sync::{LazyLock, Mutex};

use motor_render::{MotorRenderer, RenderError};

/// A renderer for one test. With Vulkan, all the tests of the program share one instance and their
/// devices stay open until it ends: in debug builds wgpu names every Vulkan object, and the Vulkan
/// loader (seen with 1.4.341) can crash if another thread is opening an instance or closing a device.
pub fn headless() -> Option<MotorRenderer> {
    // Only Vulkan: tests that share an OpenGL instance cannot draw at the same time.
    static VULKAN: LazyLock<Option<wgpu::Instance>> = LazyLock::new(|| {
        let backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        (!instance.enumerate_adapters(backends).is_empty()).then_some(instance)
    });
    static DEVICES: Mutex<Vec<wgpu::Device>> = Mutex::new(Vec::new());
    let renderer = match &*VULKAN {
        Some(instance) => MotorRenderer::new_headless_on(instance),
        None => MotorRenderer::new_headless(),
    };
    match renderer {
        Ok(r) => {
            if VULKAN.is_some() {
                DEVICES.lock().unwrap().push(r.device().clone());
            }
            Some(r)
        }
        Err(RenderError::NoAdapter) => {
            eprintln!("Skipping GPU test: no GPU/software adapter found");
            None
        }
        Err(e) => panic!("Unexpected error creating headless renderer: {e}"),
    }
}
