use kgsl_info::{KgslDevice, get_adreno_info, scan_all_properties, GpuProperty, AsciiProperty};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Adreno GPU Extended Demo ===");
    
    // Open the KGSL device
    let device = KgslDevice::open()?;
    println!("✓ KGSL device opened successfully\n");
    
    // Get Adreno info
    match get_adreno_info(&device)? {
        Some(info) => {
            println!("=== Adreno GPU Hardware Info ===");
            println!("  Device ID: 0x{:08x} ({})", info.device_id, info.device_id);
            println!("  Chip ID: 0x{:08x} ({})", info.chip_id, info.chip_id);
            println!("  MMU Enabled: {}", info.mmu_enabled);
            println!("  GMEM GPU Base Address: 0x{:08x}\n", info.gmem_gpubaseaddr);
        }
        None => println!("✗ No Adreno hardware info available\n"),
    }
    
    // Scan all properties
    println!("=== Scanning All Properties (0x01-0xFF) ===");
    scan_all_properties(&device)?;
    
    // Try to read some specific properties for demonstration
    println!("\n=== Specific Property Examples ===");
    
    let demo_properties = vec![
        (0x1, "Device Info"),
        (0x2, "GPU Model"), 
        (0x3, "Version"),
        (0x5, "Timestamp"),
        (0x6, "GMEM Size"),
    ];
    
    for (id, name) in demo_properties {
        match device.get_property(id) {
            Ok(prop) => {
                println!("\n--- Property 0x{:02x} ({}) ---", id, name);
                println!("Size: {} bytes", prop.data.len());
                
                // Try to interpret as ASCII if possible
                if let Some(ascii_prop) = AsciiProperty::from_gpu_property(&prop) {
                    println!("ASCII String: \"{}\"", ascii_prop.value);
                }
                
                // Try to interpret as numeric values
                if let Some(u32_val) = prop.as_u32() {
                    println!("u32 value: {} (0x{:08x})", u32_val, u32_val);
                }
                
                if let Some(u64_val) = prop.as_u64() {
                    println!("u64 value: {} (0x{:016x})", u64_val, u64_val);
                }
                
                // Show hex preview
                if prop.data.len() <= 32 {
                    println!("Hex: {}", prop.hex_string(false));
                } else {
                    println!("Hex (first 32 bytes): {}", prop.hex_string(true));
                }
            }
            Err(_) => {
                // Property doesn't exist
            }
        }
    }
    
    // Example: Collect all ASCII properties
    println!("\n=== Collecting All ASCII String Properties ===");
    let mut ascii_properties = Vec::new();
    
    // Scan a reasonable range for ASCII properties
    for id in 0x1..=0x3F {
        if let Ok(prop) = device.get_property(id) {
            if let Some(ascii_prop) = AsciiProperty::from_gpu_property(&prop) {
                ascii_properties.push(ascii_prop);
            }
        }
    }
    
    if !ascii_properties.is_empty() {
        println!("Found {} ASCII string properties:", ascii_properties.len());
        for ascii_prop in &ascii_properties {
            println!("  0x{:02x}: \"{}\"", ascii_prop.id, ascii_prop.value);
        }
    } else {
        println!("No ASCII string properties found.");
    }
    
    Ok(())
}
