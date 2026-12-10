//! Phrase 23/31: "The kernel should name its CPU."
//!
//! Reads the CPUID instruction: vendor string, brand string, and the
//! feature flags the kernel actually runs on (virtualization, AVX, RDRAND
//! and friends). Every real kernel asks the CPU who it is.

use core::arch::x86_64::__cpuid_count;
use alloc::string::String;
use alloc::vec::Vec;

/// What the CPU told us about itself.
pub struct CpuInfo {
    pub vendor: String,
    pub brand: String,
    pub features: Vec<&'static str>,
}

/// Reads vendor, brand and selected feature flags via CPUID.
pub fn info() -> CpuInfo {
    // leaf 0: max input + vendor string in ebx/edx/ecx
    let max_basic = unsafe { __cpuid_count(0, 0) };
    let max_leaf = max_basic.eax;
    let vendor_bytes = [
        max_basic.ebx.to_le_bytes(),
        max_basic.edx.to_le_bytes(),
        max_basic.ecx.to_le_bytes(),
    ]
    .concat();
    let vendor = {
        let cow = String::from_utf8_lossy(&vendor_bytes);
        String::from(cow.trim_end_matches('\0'))
    };

    // extended leaves for the human-readable brand string
    let max_ext = unsafe { __cpuid_count(0x8000_0000, 0) }.eax;
    let mut brand = String::new();
    if max_ext >= 0x8000_0004 {
        let mut brand_bytes = Vec::new();
        for leaf in 0x8000_0002..=0x8000_0004 {
            let r = unsafe { __cpuid_count(leaf, 0) };
            brand_bytes.extend_from_slice(&r.eax.to_le_bytes());
            brand_bytes.extend_from_slice(&r.ebx.to_le_bytes());
            brand_bytes.extend_from_slice(&r.ecx.to_le_bytes());
            brand_bytes.extend_from_slice(&r.edx.to_le_bytes());
        }
        brand = String::from_utf8_lossy(&brand_bytes)
            .trim()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
    }

    // leaf 1: feature bits (edx/ecx)
    let mut features = Vec::new();
    if max_leaf >= 1 {
        let r = unsafe { __cpuid_count(1, 0) };
        if r.edx & (1 << 0) != 0 {
            features.push("fpu");
        }
        if r.edx & (1 << 9) != 0 {
            features.push("apic");
        }
        if r.edx & (1 << 26) != 0 {
            features.push("sse2");
        }
        if r.ecx & (1 << 20) != 0 {
            features.push("sse4_2");
        }
        if r.ecx & (1 << 21) != 0 {
            features.push("x2apic");
        }
        if r.ecx & (1 << 28) != 0 {
            features.push("avx");
        }
        if r.ecx & (1 << 30) != 0 {
            features.push("rdrand");
        }
        if r.ecx & (1 << 31) != 0 {
            features.push("hypervisor");
        }
    }

    CpuInfo {
        vendor,
        brand,
        features,
    }
}

#[test_case]
fn test_cpuinfo_reports_a_vendor() {
    let info = info();
    assert!(!info.vendor.is_empty(), "CPUID vendor must not be empty");
    assert!(info.vendor.len() == 12, "vendor string is always 12 bytes");
}
