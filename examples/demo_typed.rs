use kgsl_info::{KgslDevice, get_adreno_info, GpuProperty, print_typed_property};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Adreno GPU Typed Properties Demo ===");
    
    // Open the KGSL device
    let device = KgslDevice::open()?;
    println!("✓ KGSL device opened successfully\n");
    
    // Get Adreno info
    match get_adreno_info(&device)? {
        Some(info) => {
            println!("=== Adreno GPU Info ===");
            println!("  device_id: 0x{:08x}", info.device_id);
            println!("  chip_id: 0x{:08x}", info.chip_id);
            println!("  mmu_enabled: {}", info.mmu_enabled);
            println!("  gmem_gpubaseaddr: 0x{:08x}\n", info.gmem_gpubaseaddr);
        }
        None => println!("✗ No Adreno info available\n"),
    }
    
    // Try to read some known properties
    println!("=== Reading Specific Properties ===");
    
    // Property 0x1 (Device Info)
    if let Ok(prop) = device.get_property(0x1) {
        println!("\n=== Property 0x01 (Device Info) ===");
        print_typed_property(&prop);
    }
    
    // Property 0x2 (GPU Model)
    if let Ok(prop) = device.get_property(0x2) {
        println!("\n=== Property 0x02 (GPU Model) ===");
        print_typed_property(&prop);
    }
    
    // Property 0x3 (Version)
    if let Ok(prop) = device.get_property(0x3) {
        println!("\n=== Property 0x03 (Version) ===");
        print_typed_property(&prop);
    }
    
    // Scan a few more properties
    println!("\n=== Scanning Additional Properties (0x10-0x20) ===");
    let mut found_count = 0;
    let mut total_bytes = 0;
    
    for id in 0x10..=0x20 {
        match device.get_property(id) {
            Ok(prop) => {
                found_count += 1;
                total_bytes += prop.data.len();
                println!("\n=== Property 0x{:02x} ===", id);
                print_typed_property(&prop);
            }
            Err(_) => {
                // Property doesn't exist or error - skip silently
            }
        }
    }
    
    println!("\n=== Summary ===");
    if found_count > 0 {
        println!("Found {} properties", found_count);
        println!("Total data size: {} bytes", total_bytes);
        println!("Average size: {:.1} bytes/property", 
                 total_bytes as f32 / found_count as f32);
    } else {
        println!("No additional properties found in range 0x10-0x20");
    }
    
    Ok(())
}
