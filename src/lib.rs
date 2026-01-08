//! # KGSL Driver Interface
//!
//! A safe Rust interface for the Qualcomm KGSL (Kernel Graphics Support Layer) driver.
//!
//! ## Features
//!
//! - **Safe wrapper** for KGSL ioctl operations
//! - **Property scanning** with type inference
//! - **ASCII string detection** and cleaning
//! - **Adreno GPU information** extraction
//! - **Feature-gated serialization** (via `serialization` feature)
//! - **CLI tool** (via `cli` feature)
//!
//! ## Quick Start
//!
//! ```rust
//! use kgsl_driver::{KgslDevice, scan_all_properties};
//!
//! fn main() -> std::io::Result<()> {
//!     let device = KgslDevice::open()?;
//!     
//!     // Get Adreno GPU info
//!     if let Some(info) = kgsl_driver::get_adreno_info(&device)? {
//!         println!("GPU Device ID: {}", info.device_id);
//!         println!("Chip ID: {}", info.chip_id);
//!     }
//!     
//!     // Scan all properties
//!     scan_all_properties(&device)?;
//!     
//!     Ok(())
//! }
//! ```
//!
//! ## Architecture Support
//!
//! This crate is primarily designed for **AArch64** (ARM64) systems running Linux
//! with the KGSL driver. On other architectures, the ioctl operations will return
//! `Unsupported` errors.
//!
//! ## Safety
//!
//! This crate uses `unsafe` code for ioctl system calls but provides safe
//! abstractions. All unsafe operations are documented and validated.


#![warn(missing_docs)]
#![warn(clippy::all)]
#![warn(clippy::pedantic)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::must_use_candidate)]
#![allow(clippy::missing_errors_doc)]

use std::fs::File;
use std::io::{self, ErrorKind};
use std::mem::size_of;
use std::os::unix::io::{AsRawFd, FromRawFd};

// KGSL Constants
const KGSL_IOC_TYPE: u32 = 0x09;
const KGSL_GETPROPERTY_NR: u32 = 0x02;

// KGSL Property IDs
const KGSL_PROP_DEVICE_INFO: u32 = 0x1;
const KGSL_PROP_GPU_MODEL: u32 = 0x2;
const KGSL_PROP_VERSION: u32 = 0x3;

#[repr(C)]
struct KgslDeviceGetProperty {
    type_: u32,
    value: *mut std::ffi::c_void,
    sizebytes: u32,
}

#[repr(C)]
// Serialization only if feature enabled
#[cfg_attr(feature = "serialization", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy)]
pub struct AdrenoInfo {
    /// GPU device ID
    pub device_id: u32,
    /// Chip ID
    pub chip_id: u32,
    /// Whether MMU is enabled (0 = disabled, 1 = enabled)
    pub mmu_enabled: u32,
    /// GPU memory base address
    pub gmem_gpubaseaddr: u32,
}

impl AdrenoInfo {
    /// Safely creates AdrenoInfo from a byte slice (alignment-safe)
    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < size_of::<AdrenoInfo>() {
            return None;
        }
        
        // Manual deserialization for alignment safety
        Some(AdrenoInfo {
            device_id: u32::from_le_bytes([
                data[0], data[1], data[2], data[3]
            ]),
            chip_id: u32::from_le_bytes([
                data[4], data[5], data[6], data[7]
            ]),
            mmu_enabled: u32::from_le_bytes([
                data[8], data[9], data[10], data[11]
            ]),
            gmem_gpubaseaddr: u32::from_le_bytes([
                data[12], data[13], data[14], data[15]
            ]),
        })
    }
}

/// Wrapper for the KGSL device with optimized handle management
#[derive(Debug)]
pub struct KgslDevice {
    file: File,
}

/// Architecture-agnostic ioctl call for KGSL
/// 
/// On AArch64, ioctl expects `libc::c_ulong` for the request parameter.
/// On other architectures, we let Rust infer the type with `as _`.
macro_rules! kgsl_ioctl {
    ($fd:expr, $request:expr, $arg:expr) => {{
        #[cfg(target_arch = "aarch64")]
        let request = $request as libc::c_int;
        #[cfg(not(target_arch = "aarch64"))]
        let request = $request as _;
        
        unsafe { libc::ioctl($fd, request, $arg) }
    }};
}

impl KgslDevice {
    /// Opens the KGSL device (singleton)
    ///
    /// # Errors
    /// Returns `io::Error` if the device cannot be opened (e.g., permissions,
    /// device not found, etc.)
    pub fn open() -> io::Result<Self> {
        let file = File::open("/dev/kgsl-3d0")?;
        Ok(KgslDevice { file })
    }
    
    /// Gets the internal file handle (for advanced usage)
    pub fn file(&self) -> &File {
        &self.file
    }
    
    /// Gets the raw file descriptor (for advanced usage)
    pub fn as_raw_fd(&self) -> i32 {
        self.file.as_raw_fd()
    }
    
    /// Reads a GPU property by ID
    ///
    /// # Note
    /// Uses a fixed buffer size of 1024 bytes. This assumes all KGSL properties
    /// fit within this limit based on empirical scans. If a property exceeds
    /// 1024 bytes, data may be truncated without warning.
    ///
    /// # Errors
    /// Returns `io::Error` if the ioctl fails or the property is not supported.
    pub fn get_property(&self, property_id: u32) -> io::Result<GpuProperty> {
        let mut buffer = vec![0u8; 1024];
        let mut prop = KgslDeviceGetProperty {
            type_: property_id,
            value: buffer.as_mut_ptr() as *mut std::ffi::c_void,
            sizebytes: buffer.len() as u32,
        };
        
        // SAFETY: The buffer is valid for the duration of the ioctl call
        unsafe {
            let result = kgsl_ioctl!(
                self.file.as_raw_fd(),
                IOCTL_KGSL_DEVICE_GETPROPERTY,
                &mut prop as *mut KgslDeviceGetProperty
            );
            
            if result < 0 {
                // Return OS error for unsupported architectures
                #[cfg(not(target_arch = "aarch64"))]
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("KGSL ioctl not supported on this architecture. Result: {}", result)
                ));
                
                // On AArch64, return the actual OS error
                #[cfg(target_arch = "aarch64")]
                return Err(io::Error::last_os_error());
            }
        }
        
        // Truncate buffer to actual size returned
        let actual_size = prop.sizebytes as usize;
        buffer.truncate(actual_size);
        
        Ok(GpuProperty::new(property_id, buffer))
    }
    
    /// Reads raw property data without parsing
    fn get_property_raw(&self, property_id: u32) -> io::Result<Vec<u8>> {
        self.get_property(property_id).map(|prop| prop.data)
    }
    
    /// Scans multiple property IDs and returns only those that contain ASCII strings
    ///
    /// # Example
    /// ```
    /// let device = KgslDevice::open()?;
    /// // Scan specific IDs
    /// let ascii_props = device.scan_ascii_properties(0x1..=0x20)?;
    /// // Scan all IDs from 1 to 255
    /// let all_ascii_props = device.scan_ascii_properties(1..=255)?;
    /// ```
    ///
    /// # Errors
    /// Returns `io::Error` if any non-skippable error occurs during scanning.
    pub fn scan_ascii_properties(
        &self,
        ids: impl IntoIterator<Item = u32>,
    ) -> io::Result<Vec<AsciiProperty>> {
        let mut result = Vec::new();
        
        for id in ids {
            match self.get_property_raw(id) {
                Ok(data) => {
                    if let Some(ascii_prop) = AsciiProperty::from_bytes(id, &data) {
                        result.push(ascii_prop);
                    }
                    // Silently skip non-ASCII properties
                }
                Err(e) => {
                    // Skip unsupported properties (ENODEV, EINVAL, etc.)
                    // but propagate other errors
                    if e.kind() != ErrorKind::Unsupported && 
                       e.raw_os_error() != Some(libc::ENODEV) &&
                       e.raw_os_error() != Some(libc::EINVAL) {
                        return Err(e);
                    }
                }
            }
        }
        
        Ok(result)
    }
    
    /// Scans a range of property IDs and returns all properties (ASCII and non-ASCII)
    ///
    /// This is a convenience method for getting all properties in a range.
    /// For ASCII-only results, use `scan_ascii_properties()`.
    ///
    /// # Errors
    /// Returns `io::Error` if any non-skippable error occurs during scanning.
    pub fn scan_properties_range(&self, start: u32, end: u32) -> io::Result<Vec<GpuProperty>> {
        let mut result = Vec::new();
        
        for id in start..=end {
            match self.get_property(id) {
                Ok(prop) => result.push(prop),
                Err(e) => {
                    // Skip unsupported properties but propagate other errors
                    if e.kind() != ErrorKind::Unsupported && 
                       e.raw_os_error() != Some(libc::ENODEV) &&
                       e.raw_os_error() != Some(libc::EINVAL) {
                        return Err(e);
                    }
                }
            }
        }
        
        Ok(result)
    }
}

#[repr(C)]
union IoBuffer {
    raw: [u8; 1024],
    _align: u64,
}

// IOCTL Helper
const fn _ioc(dir: u32, ty: u32, nr: u32, size: u32) -> u32 {
    ((dir & 0x03) << 30) | ((ty & 0xFF) << 8) | (nr & 0xFF) | ((size & 0x3FFF) << 16)
}

const fn _iowr(ty: u32, nr: u32, size: u32) -> u32 {
    _ioc(3, ty, nr, size)
}

const IOCTL_KGSL_DEVICE_GETPROPERTY: u32 = _iowr(
    KGSL_IOC_TYPE,
    KGSL_GETPROPERTY_NR,
    size_of::<KgslDeviceGetProperty>() as u32,
);

/// Heuristic type detection for GPU property data
#[cfg_attr(feature = "serialization", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serialization", serde(tag = "kind", content = "value"))]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PropertyType {
    /// Single unsigned 8-bit integer
    U8,
    /// Single unsigned 16-bit integer
    U16,
    /// Boolean value (0 or 1) as u32
    Bool,
    /// Single unsigned 32-bit integer
    U32,
    /// Single unsigned 64-bit integer
    U64,
    /// Array of u32 values with specified length
    U32Array(usize),
    /// 32-bit flags value
    Flags32,
    /// Null-terminated C string
    CString,
    /// 32-bit GPU memory address
    GpuAddress32,
    /// 64-bit GPU memory address
    GpuAddress64,
    /// Structured data with word count
    Struct { words: usize },
    /// Unstructured binary data
    Blob,
}

/// ASCII string property with cleaned up value
#[cfg_attr(feature = "serialization", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsciiProperty {
    /// Property ID
    pub id: u32,
    /// Clean string value (without trailing nulls)
    pub value: String,
}

impl AsciiProperty {
    /// Creates a new AsciiProperty from raw bytes
    /// Accepts: Printable ASCII strings with optional trailing NULs (kernel convention)
    /// Rejects: Embedded NULs, non-ASCII bytes
    pub fn from_bytes(id: u32, data: &[u8]) -> Option<Self> {
        if !is_printable_string(data) {
            return None;
        }
        
        // Find first NUL terminator if present
        let null_pos = data.iter().position(|&b| b == 0);
        let slice = if let Some(pos) = null_pos {
            &data[..pos] // Take everything before first NUL
        } else {
            &data[..]    // No NUL, take entire slice
        };
        
        // Convert to string - guaranteed to succeed since is_printable_string() passed
        // (all bytes in slice are printable ASCII, which is valid UTF-8)
        String::from_utf8(slice.to_vec()).ok().map(|value| AsciiProperty { id, value })
    }
    
    /// Creates from a GpuProperty
    pub fn from_gpu_property(prop: &GpuProperty) -> Option<Self> {
        Self::from_bytes(prop.id, &prop.data)
    }
}

/// Represents a single GPU property
#[cfg_attr(feature = "serialization", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone)]
pub struct GpuProperty {
    /// Property ID
    pub id: u32,
    /// Raw property data
    #[cfg_attr(feature = "serialization", serde(skip))]
    pub data: Vec<u8>,
}

impl GpuProperty {
    /// Creates a new GPU property
    pub fn new(id: u32, data: Vec<u8>) -> Self {
        GpuProperty { id, data }
    }

    /// Format data as hex string (with smart truncation for display only)
    pub fn hex_string(&self, truncate_zeros: bool) -> String {
        let data_to_display = if truncate_zeros {
            smart_truncate_for_preview(&self.data)
        } else {
            &self.data[..]
        };
        
        data_to_display.iter()
            .enumerate()
            .map(|(i, b)| {
                if i > 0 && i % 16 == 0 {
                    format!("\n                 {:02x}", b)
                } else {
                    format!("{:02x}", b)
                }
            })
            .collect::<Vec<String>>()
            .join(" ")
    }
    
    /// Infers the likely data type
    ///
    /// # Warning
    /// This is a heuristic and may misclassify data (e.g., flags as addresses).
    /// Verify results manually, especially for unknown property IDs.
    pub fn infer_type(&self) -> PropertyType {
        infer_property_type(self.id, &self.data)
    }
    
    /// Try to convert to AsciiProperty if it's a string
    pub fn as_ascii_property(&self) -> Option<AsciiProperty> {
        AsciiProperty::from_gpu_property(self)
    }
    
    /// Safely read u8 (always aligned)
    pub fn as_u8(&self) -> Option<u8> {
        if self.data.len() == 1 {
            Some(self.data[0])
        } else {
            None
        }
    }
    
    /// Safely read u16 (alignment safe)
    pub fn as_u16(&self) -> Option<u16> {
        if self.data.len() == 2 {
            Some(u16::from_le_bytes([self.data[0], self.data[1]]))
        } else {
            None
        }
    }
    
    /// Safely read u32 (alignment safe)
    pub fn as_u32(&self) -> Option<u32> {
        if self.data.len() == 4 {
            Some(u32::from_le_bytes([
                self.data[0], self.data[1], self.data[2], self.data[3]
            ]))
        } else {
            None
        }
    }
    
    /// Safely read u64 (alignment safe)
    pub fn as_u64(&self) -> Option<u64> {
        if self.data.len() == 8 {
            Some(u64::from_le_bytes([
                self.data[0], self.data[1], self.data[2], self.data[3],
                self.data[4], self.data[5], self.data[6], self.data[7]
            ]))
        } else {
            None
        }
    }
    
    /// Safely read as u32 array (alignment safe)
    pub fn as_u32_array(&self) -> Option<Vec<u32>> {
        if self.data.len() % 4 != 0 || self.data.len() < 4 {
            return None;
        }
        
        let mut result = Vec::with_capacity(self.data.len() / 4);
        for chunk in self.data.chunks_exact(4) {
            result.push(u32::from_le_bytes([
                chunk[0], chunk[1], chunk[2], chunk[3]
            ]));
        }
        
        Some(result)
    }
}

/// Checks if data is a printable ASCII string (with or without null terminator)
/// Allows one or more NULs at the end (for kernel strings), but no embedded NULs
pub fn is_printable_string(data: &[u8]) -> bool {
    if data.is_empty() { 
        return false; 
    }
    
    let mut seen_nul = false;
    
    for &b in data {
        match b {
            // NUL character
            0 => {
                seen_nul = true;
                // Once we see a NUL, all following bytes must also be NUL
            }
            // Printable ASCII (only allowed before any NUL)
            32..=126 if !seen_nul => {
                // Printable character before NUL - OK
            }
            // Anything else is invalid
            _ => return false,
        }
    }
    
    // Accept even if all bytes are NUL (empty string with padding)
    true
}

/// Smart truncation only for hex preview display
fn smart_truncate_for_preview(data: &[u8]) -> &[u8] {
    const MAX_PREVIEW_LEN: usize = 32;
    
    // 1. Limit to maximum preview length
    let mut slice = &data[..data.len().min(MAX_PREVIEW_LEN)];
    
    // 2. Special handling for strings
    if is_printable_string(slice) {
        // For strings: Find the first null terminator
        if let Some(null_pos) = slice.iter().position(|&b| b == 0) {
            // Keep the null terminator (+1) but not more than needed
            let end = (null_pos + 1).min(slice.len());
            return &slice[..end];
        }
        return slice;
    }
    
    // 3. For binary data: Remove trailing zeros, but conservatively
    // Count trailing zeros
    let trailing_zeros = slice.iter().rev().take_while(|&&b| b == 0).count();
    
    // Remove only trailing zeros if:
    // - Not all bytes are zero
    // - We keep at least 4 meaningful bytes
    if trailing_zeros > 0 && slice.len() - trailing_zeros >= 4 {
        slice = &slice[..slice.len() - trailing_zeros];
    }
    
    // 4. Show at least 4 bytes (for potential u32 values)
    if slice.len() < 4 && data.len() >= 4 {
        // Check if the first 4 bytes are not all zero
        if data[0] != 0 || data[1] != 0 || data[2] != 0 || data[3] != 0 {
            return &data[..4];
        }
    }
    
    slice
}

/// Checks if data is a boolean u32 value (0 or 1)
pub fn is_bool_u32(data: &[u8]) -> bool {
    if data.len() != 4 {
        return false;
    }
    
    let value = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    value == 0 || value == 1
}

/// Checks if data is an array of u32 values (improved heuristic)
pub fn is_u32_array(data: &[u8]) -> Option<usize> {
    // At least 1 u32 (4 bytes) and divisible by 4
    if data.len() < 4 || data.len() % 4 != 0 {
        return None;
    }
    
    let words = data.len() / 4;
    
    // For small arrays (≤ 8 words), check if values are plausible
    if words <= 8 {
        let mut plausible_count = 0;
        
        for chunk in data.chunks_exact(4) {
            let value = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            
            // Plausibility check for GPU values:
            // - Not extremely large (≤ 0xFFFFF for typical GPU registers)
            // - Or typical magic values
            // - Or zero (valid for initialized arrays)
            if value <= 0xFFFFF || 
               value == 0xFFFFFFFF || 
               value == 0xDEADBEEF ||
               value == 0xCAFEBABE ||
               value == 0 {
                plausible_count += 1;
            }
        }
        
        // At least 50% of values should be plausible
        if plausible_count * 2 < words {
            return None;
        }
    }
    
    Some(words)
}

/// Checks if a u32 value looks like flags
pub fn looks_like_flags(value: u32) -> bool {
    // 0 can be valid (no flags set)
    if value == 0 {
        return true;
    }
    
    // 0xFFFFFFFF is often "all bits set" or invalid
    if value == 0xFFFFFFFF {
        return true;
    }
    
    // Powers of 2 (single bit set)
    if (value & (value - 1)) == 0 {
        return true;
    }
    
    // Common small flag combinations
    let common_flags = [
        0x3,    // 0b11
        0x5,    // 0b101
        0x6,    // 0b110
        0x7,    // 0b111
        0x9,    // 0b1001
        0xA,    // 0b1010
        0xB,    // 0b1011
        0xC,    // 0b1100
        0xD,    // 0b1101
        0xE,    // 0b1110
        0xF,    // 0b1111
    ];
    
    common_flags.contains(&value)
}

/// Checks if a u32 value looks like a GPU address
pub fn looks_like_addr32(value: u32) -> bool {
    if value == 0 {
        return false;
    }
    
    // Typical alignment values
    let alignments = [
        4096,      // 4KB page
        65536,     // 64KB
        1048576,   // 1MB
        16777216,  // 16MB
    ];
    
    // Check for alignment
    let is_aligned = alignments.iter().any(|&align| value % align == 0);
    
    // Addresses are often in the upper range (upper 2GB)
    let is_high_address = value > 0x80000000;
    
    is_aligned || is_high_address
}

/// Checks if a u64 value looks like a GPU address (64-bit)
pub fn looks_like_addr64(value: u64) -> bool {
    if value == 0 {
        return false;
    }
    
    // Typical alignment values (64-bit)
    let alignments = [
        4096,           // 4KB
        65536,          // 64KB  
        1048576,        // 1MB
        16777216,       // 16MB
        1073741824,     // 1GB
    ];
    
    // Check for alignment
    let is_aligned = alignments.iter().any(|&align| value % align == 0);
    
    // Typical 64-bit GPU address ranges
    // Upper half of 64-bit space or specific ranges
    let is_gpu_range = value > 0xFFFF00000000 || 
                      (value >= 0x1_0000_0000 && value <= 0x1_FFFF_FFFF) ||
                      (value >= 0xFE00_0000 && value <= 0xFEFF_FFFF);
    
    is_aligned || is_gpu_range
}

/// Heuristic type detection for GPU property data
/// `id`: The 32-bit property ID (for future extended inference)
/// `data`: The raw property data
///
/// # Warning
/// Heuristics may lead to misclassifications. Use with caution and verify outputs.
pub fn infer_property_type(id: u32, data: &[u8]) -> PropertyType {
    // Note: ID is currently not used, available for future extensions
    let _ = id;
    
    let len = data.len();
    
    // 1. Strings (flexible, with or without null terminator)
    if is_printable_string(data) && len >= 2 {
        // Small strings (≤ 16 bytes) classify as CString
        if len <= 16 {
            return PropertyType::CString;
        }
    }
    
    // 2. Single bytes/values
    match len {
        1 => return PropertyType::U8,
        2 => {
            // Could be u16
            let value = u16::from_le_bytes([data[0], data[1]]);
            // Check typical u16 values
            if value <= 0xFFF || value == 0xFFFF {
                return PropertyType::U16;
            }
        }
        _ => {}
    }
    
    // 3. Bool (4 bytes, 0 or 1)?
    if is_bool_u32(data) {
        return PropertyType::Bool;
    }
    
    // 4. Single 4-byte value?
    if len == 4 {
        let value = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        
        // 32-bit GPU address?
        if looks_like_addr32(value) {
            return PropertyType::GpuAddress32;
        }
        
        // Flags? (max 4 bits set)
        if value.count_ones() <= 4 && looks_like_flags(value) {
            return PropertyType::Flags32;
        }
        
        // Simple u32
        return PropertyType::U32;
    }
    
    // 5. 8-byte value?
    if len == 8 {
        let value = u64::from_le_bytes([
            data[0], data[1], data[2], data[3],
            data[4], data[5], data[6], data[7]
        ]);
        
        let lo = value as u32;
        let hi = (value >> 32) as u32;
        
        // 64-bit GPU address? (highest priority)
        if looks_like_addr64(value) {
            return PropertyType::GpuAddress64;
        }
        
        // If high word not zero → u64
        if hi != 0 {
            return PropertyType::U64;
        } else {
            // High word zero, could be padded u32
            // Check if lo looks like a normal u32
            let looks_like_normal_u32 = !looks_like_addr32(lo) && 
                                      (lo == 0 || lo.count_ones() > 2 || !looks_like_flags(lo));
            
            if looks_like_normal_u32 {
                return PropertyType::U32;
            } else {
                return PropertyType::U64;
            }
        }
    }
    
    // 6. u32 array?
    if let Some(count) = is_u32_array(data) {
        // Small arrays as U32Array, large as Struct
        if count <= 16 {
            return PropertyType::U32Array(count);
        } else {
            return PropertyType::Struct { words: count };
        }
    }
    
    // 7. Known struct lengths (not divisible by 4)
    if len > 8 && len % 4 != 0 {
        // Round up to next 4-byte boundary
        let words = (len + 3) / 4;
        return PropertyType::Struct { words };
    }
    
    // 8. Fallback: Blob
    PropertyType::Blob
}

/// Extended demo with type detection
pub fn print_typed_property(prop: &GpuProperty) {
    println!("[Property 0x{:02x}]", prop.id);
    println!("  Size: {} bytes", prop.data.len());
    println!("  Inferred type: {:?}", prop.infer_type());
    
    match prop.infer_type() {
        PropertyType::U8 => {
            if let Some(val) = prop.as_u8() {
                println!("  u8: {} (0x{:02x})", val, val);
            }
        }
        PropertyType::U16 => {
            if let Some(val) = prop.as_u16() {
                println!("  u16: {} (0x{:04x})", val, val);
            }
        }
        PropertyType::Bool => {
            if let Some(val) = prop.as_u32() {
                println!("  Boolean: {}", val != 0);
            }
        }
        PropertyType::U32 => {
            if let Some(val) = prop.as_u32() {
                print!("  u32: {} (0x{:08x})", val, val);
                
                if val == 0 {
                    print!(" [ZERO]");
                } else if val == 0xFFFFFFFF {
                    print!(" [ALL_BITS_SET]");
                } else if looks_like_flags(val) && val.count_ones() <= 4 {
                    print!(" [FLAGS_LIKE]");
                } else if looks_like_addr32(val) {
                    print!(" [32BIT_ADDR_LIKE]");
                }
                println!();
            }
        }
        PropertyType::U64 => {
            if let Some(val) = prop.as_u64() {
                let lo = (val & 0xFFFFFFFF) as u32;
                let hi = (val >> 32) as u32;
                println!("  u64: {} (0x{:016x})", val, val);
                
                if looks_like_addr64(val) {
                    println!("    Looks like: 64-bit GPU address");
                }
                if hi == 0 {
                    println!("    Note: High word is zero");
                }
            }
        }
        PropertyType::U32Array(count) => {
            println!("  u32[{}]:", count);
            if let Some(arr) = prop.as_u32_array() {
                let show_count = count.min(4);
                for i in 0..show_count {
                    let val = arr[i];
                    print!("    [{}]: 0x{:08x} ({})", i, val, val);
                    
                    if val == 0 {
                        print!(" [ZERO]");
                    } else if looks_like_flags(val) && val.count_ones() <= 4 {
                        print!(" [FLAGS]");
                    } else if looks_like_addr32(val) {
                        print!(" [ADDR]");
                    }
                    println!();
                }
                if count > show_count {
                    println!("    ... ({} more)", count - show_count);
                }
                
                // Statistics for zero values
                let zeros = arr.iter().filter(|&&v| v == 0).count();
                if zeros > 0 {
                    println!("    Contains {} zero value(s)", zeros);
                }
            }
        }
        PropertyType::Flags32 => {
            if let Some(val) = prop.as_u32() {
                println!("  Flags: 0x{:08x} (0b{:032b})", val, val);
                println!("  Bits set: {}", val.count_ones());
                if val != 0 {
                    print!("  Positions: ");
                    for bit in 0..32 {
                        if (val >> bit) & 1 == 1 {
                            print!("{} ", bit);
                        }
                    }
                    println!();
                }
            }
        }
        PropertyType::CString => {
            if let Some(ascii_prop) = prop.as_ascii_property() {
                println!("  ASCII String: \"{}\" ({} chars)", ascii_prop.value, ascii_prop.value.len());
            } else {
                println!("  Not a printable ASCII string");
            }
        }
        PropertyType::GpuAddress32 => {
            if let Some(addr) = prop.as_u32() {
                println!("  32-bit GPU Addr: 0x{:08x} ({})", addr, addr);
                for &align in &[4096, 65536, 1048576] {
                    if addr % align == 0 {
                        println!("    Aligned to {} bytes", align);
                    }
                }
            }
        }
        PropertyType::GpuAddress64 => {
            if let Some(addr) = prop.as_u64() {
                println!("  64-bit GPU Addr: 0x{:016x} ({})", addr, addr);
                for &align in &[4096, 65536, 1048576, 1073741824] {
                    if addr % align == 0 {
                        println!("    Aligned to {} bytes", align);
                    }
                }
            }
        }
        PropertyType::Struct { words } => {
            println!("  Struct ({} words, {} bytes)", words, words * 4);
            if let Some(arr) = prop.as_u32_array() {
                let show_count = words.min(4);
                for i in 0..show_count {
                    let val = arr[i];
                    print!("    word[{}]: 0x{:08x}", i, val);
                    
                    if val == 0 {
                        print!(" [ZERO]");
                    } else if looks_like_flags(val) && val.count_ones() <= 4 {
                        print!(" [FLAGS]");
                    } else if looks_like_addr32(val) {
                        print!(" [ADDR]");
                    }
                    println!();
                }
                if words > show_count {
                    println!("    ... ({} more words)", words - show_count);
                }
            }
        }
        PropertyType::Blob => {
            println!("  Binary data ({} bytes):", prop.data.len());
            if prop.data.len() <= 32 {
                println!("    {}", prop.hex_string(false));
            } else {
                println!("    {}", prop.hex_string(true));
            }
        }
    }
}

/// Gets Adreno GPU information from the device
///
/// # Errors
/// Returns `io::Error` if the device cannot be accessed or an unexpected error occurs.
pub fn get_adreno_info(device: &KgslDevice) -> io::Result<Option<AdrenoInfo>> {
    match device.get_property(KGSL_PROP_DEVICE_INFO) {
        Ok(prop) => {
            // The property data should contain AdrenoInfo struct
            Ok(AdrenoInfo::from_bytes(&prop.data))
        }
        Err(e) => {
            // Property might not exist or error occurred
            if e.kind() == ErrorKind::Unsupported || e.raw_os_error() == Some(libc::ENODEV) {
                Ok(None)
            } else {
                Err(e)
            }
        }
    }
}

/// Gets GPU model string
///
/// # Errors
/// Returns `io::Error` if the device cannot be accessed or an unexpected error occurs.
pub fn get_gpu_model(device: &KgslDevice) -> io::Result<Option<AsciiProperty>> {
    match device.get_property(KGSL_PROP_GPU_MODEL) {
        Ok(prop) => Ok(prop.as_ascii_property()),
        Err(e) => {
            if e.kind() == ErrorKind::Unsupported {
                Ok(None)
            } else {
                Err(e)
            }
        }
    }
}

/// Gets GPU version
///
/// # Errors
/// Returns `io::Error` if the device cannot be accessed or an unexpected error occurs.
pub fn get_gpu_version(device: &KgslDevice) -> io::Result<Option<GpuProperty>> {
    match device.get_property(KGSL_PROP_VERSION) {
        Ok(prop) => Ok(Some(prop)),
        Err(e) => {
            if e.kind() == ErrorKind::Unsupported {
                Ok(None)
            } else {
                Err(e)
            }
        }
    }
}

/// Scans and prints all available properties (demo function)
///
/// # Errors
/// Returns `io::Error` if the device cannot be accessed or an unexpected error occurs.
pub fn scan_all_properties(device: &KgslDevice) -> io::Result<()> {
    println!("Scanning GPU properties (0x01-0xFF)...");
    
    let mut found = 0;
    for id in 0x1..=0xFF {
        match device.get_property(id) {
            Ok(prop) => {
                found += 1;
                println!("\n=== Property 0x{:02x} ===", id);
                print_typed_property(&prop);
            }
            Err(_) => {
                // Skip unsupported properties quietly
            }
        }
    }
    
    println!("\nScan complete. Found {} properties.", found);
    Ok(())
}

/// Example usage function for demonstration
pub fn example_ascii_property_usage() {
    // Example 1: Create AsciiProperty from bytes
    let ascii_bytes = b"Hello GPU\x00";
    if let Some(ascii_prop) = AsciiProperty::from_bytes(0x42, ascii_bytes) {
        println!("AsciiProperty created: id=0x{:x}, value='{}'", 
                 ascii_prop.id, ascii_prop.value);
    }
    
    // Example 2: Convert GpuProperty to AsciiProperty
    let gpu_prop = GpuProperty::new(0x42, ascii_bytes.to_vec());
    if let Some(ascii_prop) = gpu_prop.as_ascii_property() {
        println!("Converted to AsciiProperty: '{}'", ascii_prop.value);
    }
    
    // Example 3: New ASCII-only scanning API
    println!("\nExample: ASCII-only property scanning");
    let device = match KgslDevice::open() {
        Ok(dev) => dev,
        Err(_) => return,
    };
    
    match device.scan_ascii_properties(0x1..=0x20) {
        Ok(ascii_props) => {
            println!("Found {} ASCII properties in range 0x01-0x20:", ascii_props.len());
            for prop in ascii_props {
                println!("  0x{:02x}: \"{}\"", prop.id, prop.value);
            }
        }
        Err(e) => println!("Error scanning: {}", e),
    }
}