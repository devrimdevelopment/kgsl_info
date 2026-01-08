use kgsl_info::{KgslDevice, get_adreno_info, get_gpu_model, get_gpu_version};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Adreno GPU Info Demo ===");
    
    // Open the KGSL device
    let device = KgslDevice::open()?;
    println!("✓ KGSL device opened successfully");
    
    // Get Adreno info
    match get_adreno_info(&device)? {
        Some(info) => {
            println!("✓ Adreno GPU Info:");
            println!("  device_id: 0x{:08x}", info.device_id);
            println!("  chip_id: 0x{:08x}", info.chip_id);
            println!("  mmu_enabled: {}", info.mmu_enabled);
            println!("  gmem_gpubaseaddr: 0x{:08x}", info.gmem_gpubaseaddr);
        }
        None => println!("✗ No Adreno info available"),
    }
    
    // Get GPU model
    match get_gpu_model(&device)? {
        Some(model) => {
            println!("✓ GPU Model: \"{}\"", model.value);
        }
        None => println!("✗ No GPU model available"),
    }
    
    // Get GPU version
    match get_gpu_version(&device)? {
        Some(version) => {
            println!("✓ GPU Version property retrieved");
            println!("  Size: {} bytes", version.data.len());
        }
        None => println!("✗ No GPU version available"),
    }
    
    Ok(())
}
