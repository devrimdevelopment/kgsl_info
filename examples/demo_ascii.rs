use kgsl_info::{KgslDevice, AsciiProperty, GpuProperty};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Adreno ASCII Property Demo ===");
    
    // Open the KGSL device
    let device = KgslDevice::open()?;
    println!("✓ KGSL device opened successfully\n");
    
    // Example 1: Direct ASCII property creation
    println!("=== Example 1: Direct ASCII Property Creation ===");
    let test_data = [
        b"Adreno 650\x00".to_vec(),
        b"KGSL\x00\x00\x00".to_vec(),  // With padding
        b"NoNullHere".to_vec(),        // Without null terminator
        b"\x00\x00\x00".to_vec(),      // Empty string with padding
        b"Embedded\x00NotAllowed".to_vec(), // Should fail
    ];
    
    for (i, data) in test_data.iter().enumerate() {
        match AsciiProperty::from_bytes(0x99 + i as u32, data) {
            Some(prop) => println!("  Test {}: Success -> \"{}\"", i, prop.value),
            None => println!("  Test {}: Failed (not a printable string)", i),
        }
    }
    
    // Example 2: Reading GPU properties and converting to ASCII
    println!("\n=== Example 2: GPU Properties to ASCII ===");
    
    // Try to get GPU model (often property 0x2)
    if let Ok(gpu_prop) = device.get_property(0x2) {
        println!("Property 0x02 (GPU Model):");
        println!("  Raw data size: {} bytes", gpu_prop.data.len());
        
        match gpu_prop.as_ascii_property() {
            Some(ascii_prop) => {
                println!("  ASCII conversion successful:");
                println!("    Value: \"{}\"", ascii_prop.value);
                println!("    Length: {} characters", ascii_prop.value.len());
            }
            None => {
                println!("  Not an ASCII string");
                println!("  Hex preview: {}", gpu_prop.hex_string(true));
            }
        }
    } else {
        println!("Property 0x02 not available");
    }
    
    // Example 3: Scan for all ASCII properties
    println!("\n=== Example 3: Scanning for ASCII Properties ===");
    let mut found_ascii = Vec::new();
    
    for id in 0x1..=0xFF {
        if let Ok(prop) = device.get_property(id) {
            if let Some(ascii_prop) = prop.as_ascii_property() {
                found_ascii.push(ascii_prop);
            }
        }
    }
    
    println!("Found {} ASCII properties:", found_ascii.len());
    for ascii_prop in found_ascii {
        println!("  0x{:02x}: \"{}\" ({} chars)", 
                 ascii_prop.id, ascii_prop.value, ascii_prop.value.len());
    }
    
    Ok(())
}
