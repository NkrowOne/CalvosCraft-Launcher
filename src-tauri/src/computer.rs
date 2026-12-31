//! Whether the computer is a modest one, to start with the level of graphics that suits it.
//! When something cannot be read, it does not count: nobody gets worse graphics because of a doubt.

use crate::config::total_memory_mb;
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Modest {
    Memory,
    /// Its only graphics cards are inside the processor
    Integrated,
    /// It has its own card, with 2 GB or less
    Card,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Power {
    Integrated,
    Small,
    Enough,
}

/// Sold with 8 GB. It never says more than 8, and often less, because the graphics card keeps a part.
const LITTLE_MEMORY_MB: u64 = 9 * 1024;
/// A card of 2 GB says a little less, or exactly that
const SMALL_CARD_MB: u64 = 2200;

const NVIDIA: u32 = 0x10de;
const AMD: u32 = 0x1002;
const INTEL: u32 = 0x8086;
const QUALCOMM: u32 = 0x4d4f_4351;

/// `vram_mb` is its own memory, or None if it cannot be known. None as an answer: it is not a real card, or who knows.
#[cfg_attr(not(windows), allow(dead_code))]
fn by_name(vendor: u32, name: &str, vram_mb: Option<u64>) -> Option<Power> {
    let name = name.to_lowercase().replace("(tm)", " ").replace("(r)", " ");
    let words: Vec<&str> = name.split_whitespace().collect();
    let own = |vram: Option<u64>| match vram {
        Some(mb) if (1..=SMALL_CARD_MB).contains(&mb) => Power::Small,
        _ => Power::Enough,
    };
    match vendor {
        NVIDIA => Some(own(vram_mb)),
        // The Arc inside the processor are as good as many cards
        INTEL if words.contains(&"arc") => Some(Power::Enough),
        INTEL => Some(Power::Integrated),
        QUALCOMM => Some(Power::Integrated),
        AMD => {
            // "Radeon 780M" is inside the processor; "Radeon RX 6600M" and "Radeon R7 M360" are not
            let inside = words.iter().zip(words.iter().skip(1)).find_map(|(before, word)| {
                let number: u32 = word.strip_suffix('m').or(word.strip_suffix('s'))?.parse().ok()?;
                (*before == "radeon").then_some(number)
            });
            match inside {
                Some(780 | 880 | 890 | 8040..=8060) => Some(Power::Enough),
                Some(_) => Some(Power::Integrated),
                // "Radeon Graphics", "Radeon RX Vega 10 Graphics", "Radeon R5 Graphics"
                None if words.last() == Some(&"graphics") => Some(Power::Integrated),
                None => Some(own(vram_mb)),
            }
        }
        _ => None,
    }
}

/// The best card is the one that counts: the launcher asks Windows to use it.
fn modest_with(memory_mb: u64, cards: &[Power]) -> Option<Modest> {
    if (1..LITTLE_MEMORY_MB).contains(&memory_mb) {
        return Some(Modest::Memory);
    }
    if cards.is_empty() || cards.contains(&Power::Enough) {
        return None;
    }
    Some(if cards.contains(&Power::Small) { Modest::Card } else { Modest::Integrated })
}

#[cfg(windows)]
fn cards() -> Vec<Power> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return Vec::new();
    };
    (0..16)
        .map_while(|i| unsafe { factory.EnumAdapters1(i) }.ok())
        .filter_map(|adapter| unsafe { adapter.GetDesc1() }.ok())
        .filter_map(|card| {
            let end = card.Description.iter().position(|c| *c == 0).unwrap_or(card.Description.len());
            let name = String::from_utf16_lossy(&card.Description[..end]);
            by_name(card.VendorId, &name, Some(card.DedicatedVideoMemory as u64 / (1024 * 1024)))
        })
        .collect()
}

/// Linux gives numbers instead of names.
#[cfg(target_os = "linux")]
fn cards() -> Vec<Power> {
    let Ok(entries) = std::fs::read_dir("/sys/class/drm") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().strip_prefix("card").is_some_and(|n| n.parse::<u32>().is_ok()))
        .filter_map(|e| {
            let read = |file: &str| std::fs::read_to_string(e.path().join("device").join(file)).ok();
            let number = |file: &str| u32::from_str_radix(read(file)?.trim().trim_start_matches("0x"), 16).ok();
            let vram_mb = read("mem_info_vram_total").and_then(|b| b.trim().parse::<u64>().ok()).map(|b| b / (1024 * 1024));
            by_number(number("vendor")?, number("device")?, vram_mb)
        })
        .collect()
}

#[cfg(any(target_os = "linux", test))]
fn by_number(vendor: u32, device: u32, vram_mb: Option<u64>) -> Option<Power> {
    match vendor {
        NVIDIA => Some(Power::Enough),
        // The Arc, on their own (56, e2) or inside the processor (7d, 64, b0)
        INTEL if matches!(device >> 8, 0x56 | 0xe2 | 0x7d | 0x64 | 0xb0) => Some(Power::Enough),
        INTEL => Some(Power::Integrated),
        AMD => vram_mb.map(|mb| if mb <= SMALL_CARD_MB { Power::Small } else { Power::Enough }),
        _ => None,
    }
}

/// The ones of Apple are enough with memory to spare.
#[cfg(not(any(windows, target_os = "linux")))]
fn cards() -> Vec<Power> {
    Vec::new()
}

pub fn modest() -> Option<Modest> {
    static ANSWER: OnceLock<Option<Modest>> = OnceLock::new();
    *ANSWER.get_or_init(|| modest_with(total_memory_mb(), &cards()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Power::*;

    #[test]
    fn each_card_is_what_it_is() {
        for (vendor, name, vram, power) in [
            (INTEL, "Intel(R) UHD Graphics 620", 128, Integrated),
            (INTEL, "Intel(R) Iris(R) Xe Graphics", 128, Integrated),
            (INTEL, "Intel(R) Arc(TM) 140V GPU (16GB)", 128, Enough),
            (INTEL, "Intel(R) Arc(TM) A750 Graphics", 8000, Enough),
            (AMD, "AMD Radeon(TM) Graphics", 512, Integrated),
            (AMD, "AMD Radeon(TM) Graphics", 4096, Integrated),
            (AMD, "AMD Radeon(TM) RX Vega 10 Graphics", 2048, Integrated),
            (AMD, "AMD Radeon(TM) R5 Graphics", 1024, Integrated),
            (AMD, "AMD Radeon(TM) 610M", 512, Integrated),
            (AMD, "AMD Radeon(TM) 680M", 512, Integrated),
            (AMD, "AMD Radeon 780M Graphics", 512, Enough),
            (AMD, "AMD Radeon(TM) 890M Graphics", 512, Enough),
            (AMD, "AMD Radeon(TM) 8060S Graphics", 512, Enough),
            (AMD, "AMD Radeon RX 6600M", 8176, Enough),
            (AMD, "AMD Radeon RX 580 2048SP", 8176, Enough),
            (AMD, "Radeon RX Vega", 8176, Enough),
            (AMD, "AMD Radeon R7 M360", 2030, Small),
            (NVIDIA, "NVIDIA GeForce MX150", 1980, Small),
            (NVIDIA, "NVIDIA GeForce GT 710", 2010, Small),
            (NVIDIA, "NVIDIA GeForce GTX 1050", 4018, Enough),
            (NVIDIA, "NVIDIA GeForce RTX 3060", 12115, Enough),
            // Without a number there is no doubt that counts against it
            (NVIDIA, "NVIDIA GeForce RTX 3060", 0, Enough),
            (QUALCOMM, "Qualcomm(R) Adreno(TM) X1-85 GPU", 0, Integrated),
        ] {
            assert_eq!(by_name(vendor, name, Some(vram)), Some(power), "{name}");
        }
        assert_eq!(by_name(0x1414, "Microsoft Basic Render Driver", Some(0)), None);
        assert_eq!(by_number(INTEL, 0x5917, None), Some(Integrated));
        assert_eq!(by_number(INTEL, 0x7d55, None), Some(Enough));
        assert_eq!(by_number(AMD, 0x1638, Some(512)), Some(Small));
        assert_eq!(by_number(AMD, 0x1638, None), None);
    }

    #[test]
    fn the_best_card_and_the_memory_decide() {
        const GB: u64 = 1024;
        assert_eq!(modest_with(8 * GB, &[Enough]), Some(Modest::Memory));
        assert_eq!(modest_with(7_800, &[]), Some(Modest::Memory));
        assert_eq!(modest_with(15 * GB, &[Integrated]), Some(Modest::Integrated));
        assert_eq!(modest_with(15 * GB, &[Integrated, Small]), Some(Modest::Card));
        assert_eq!(modest_with(15 * GB, &[Integrated, Enough]), None);
        // A Mac with more than 8 GB, a virtual machine or a computer that does not say anything
        assert_eq!(modest_with(16 * GB, &[]), None);
        assert_eq!(modest_with(0, &[]), None);
    }

    #[test]
    fn this_computer_answers() {
        println!("{:?} {:?} {:?}", total_memory_mb(), cards(), modest());
    }
}
