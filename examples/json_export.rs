use kgsl_info::*;
use std::path::Path;
use std::collections::HashMap;

#[cfg(feature = "serialization")]
fn main() -> std::io::Result<()> {
    println!("=== Adreno GPU JSON Export ===\n");
    
    // Einmal das Device öffnen
    let device = match KgslDevice::open() {
        Ok(dev) => {
            println!("✓ GPU device opened successfully");
            dev
        }
        Err(e) => {
            println!("✗ Failed to open GPU device: {}", e);
            return Ok(());
        }
    };
    
    // 1. Basis-Info exportieren
    match get_adreno_info(&device) {
        Ok(Some(info)) => {
            // Create a simple JSON structure since we don't have serialization module
            let json_data = serde_json::json!({
                "adreno_info": {
                    "device_id": format!("0x{:08x}", info.device_id),
                    "chip_id": format!("0x{:08x}", info.chip_id),
                    "mmu_enabled": info.mmu_enabled,
                    "gmem_gpubaseaddr": format!("0x{:08x}", info.gmem_gpubaseaddr)
                }
            });
            
            let path = Path::new("gpu_info.json");
            std::fs::write(path, serde_json::to_string_pretty(&json_data)?)?;
            println!("✓ Basic GPU info saved to: {:?}", path);
            println!("   Chip ID: 0x{:08x}", info.chip_id);
            println!("   Device ID: 0x{:08x}", info.device_id);
        }
        Ok(None) => println!("✗ No Adreno info available"),
        Err(e) => println!("✗ Failed to get basic info: {}", e),
    }
    
    // 2. Eigene Daten serialisieren - scan properties and save them
    println!("\nPerforming property scan (0x01-0xFF)...");
    let mut all_properties = Vec::new();
    
    // Scan properties
    for id in 0x1..=0xFF {
        match device.get_property(id) {
            Ok(prop) => {
                all_properties.push(prop);
            }
            Err(_) => {
                // Skip unsupported properties
            }
        }
    }
    
    if !all_properties.is_empty() {
        // Create JSON structure for properties
        let mut props_json = Vec::new();
        
        for prop in &all_properties {
            let prop_type = prop.infer_type();
            let ascii_value = prop.as_ascii_property()
                .map(|a| a.value)
                .unwrap_or_default();
            
            let mut prop_json = serde_json::json!({
                "id": format!("0x{:02x}", prop.id),
                "size_bytes": prop.data.len(),
                "type": format!("{:?}", prop_type),
                "ascii_value": ascii_value,
                "hex_preview": prop.hex_string(true)
            });
            
            // Add numeric values if available
            if let Some(u8_val) = prop.as_u8() {
                prop_json["u8_value"] = serde_json::json!(u8_val);
            }
            if let Some(u16_val) = prop.as_u16() {
                prop_json["u16_value"] = serde_json::json!(u16_val);
            }
            if let Some(u32_val) = prop.as_u32() {
                prop_json["u32_value"] = serde_json::json!(u32_val);
            }
            if let Some(u64_val) = prop.as_u64() {
                prop_json["u64_value"] = serde_json::json!(u64_val);
            }
            
            props_json.push(prop_json);
        }
        
        let full_json = serde_json::json!({
            "scan_summary": {
                "total_properties": all_properties.len(),
                "scan_range": "0x01-0xFF"
            },
            "properties": props_json
        });
        
        let path = Path::new("full_gpu_scan.json");
        std::fs::write(path, serde_json::to_string_pretty(&full_json)?)?;
        println!("✓ Full scan saved to: {:?}", path);
        
        // Also save a metadata-only version
        let mut type_counts = HashMap::new();
        let mut total_bytes = 0;
        
        for prop in &all_properties {
            let type_str = format!("{:?}", prop.infer_type());
            *type_counts.entry(type_str).or_insert(0) += 1;
            total_bytes += prop.data.len();
        }
        
        let mut type_distribution = Vec::new();
        for (typ, count) in type_counts {
            type_distribution.push(serde_json::json!({
                "type": typ,
                "count": count
            }));
        }
        
        let metadata_json = serde_json::json!({
            "scan_metadata": {
                "total_properties": all_properties.len(),
                "total_bytes": total_bytes,
                "average_bytes_per_property": (total_bytes as f32 / all_properties.len() as f32),
                "type_distribution": type_distribution
            },
            "example_properties": all_properties.iter().take(3).map(|prop| {
                serde_json::json!({
                    "id": format!("0x{:02x}", prop.id),
                    "size_bytes": prop.data.len(),
                    "type": format!("{:?}", prop.infer_type())
                })
            }).collect::<Vec<_>>()
        });
        
        let metadata_path = Path::new("gpu_properties_metadata.json");
        std::fs::write(metadata_path, serde_json::to_string_pretty(&metadata_json)?)?;
        println!("✓ Metadata saved to: {:?}", metadata_path);
        
        // Zusammenfassung ausgeben
        println!("\n=== Scan Summary ===");
        println!("Total properties: {}", all_properties.len());
        println!("Total bytes: {}", total_bytes);
        println!("Average bytes/property: {:.1}", total_bytes as f32 / all_properties.len() as f32);
        
        // Zeige die ersten 3 Eigenschaften
        println!("\n=== First 3 Properties ===");
        for prop in all_properties.iter().take(3) {
            println!("Property 0x{:02x}: {} bytes, Type: {:?}", 
                   prop.id, prop.data.len(), prop.infer_type());
            
            // Versuche als ASCII anzuzeigen
            if let Some(ascii_prop) = prop.as_ascii_property() {
                println!("  ASCII: \"{}\"", ascii_prop.value);
            }
            
            // Versuche als Zahl anzuzeigen
            if let Some(u32_val) = prop.as_u32() {
                println!("  u32: {} (0x{:08x})", u32_val, u32_val);
            }
        }
    } else {
        println!("✗ No properties found in scan range");
    }
    
    println!("\n=== Export complete ===");
    Ok(())
}

#[cfg(not(feature = "serialization"))]
fn main() {
    println!("=== Adreno GPU JSON Export ===\n");
    println!("Serialization feature is required!");
    println!("\nTo run with serialization enabled:");
    println!("  cargo run --example json_export --features serialization");
    println!("\nOr build with:");
    println!("  cargo build --examples --features serialization");
    println!("\nNote: This example requires the 'serialization' feature");
    println!("      and serde_json dependency in Cargo.toml");
}
