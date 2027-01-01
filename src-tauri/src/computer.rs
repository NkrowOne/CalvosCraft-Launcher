//! Whether the computer is a modest or a powerful one, to start with the level of graphics that suits it.
//! When something cannot be read, it does not count: with a doubt, everybody starts with the usual graphics.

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Computer {
    pub modest: Option<Modest>,
    /// It can start with the shaders
    pub powerful: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Power {
    Integrated,
    Small,
    Enough,
    /// Fluid with the shaders, up to 2560 x 1600
    Strong,
    /// Also on a 4K screen
    Top,
}

/// Sold with 8 GB. It never says more than 8, and often less, because the graphics card keeps a part.
const LITTLE_MEMORY_MB: u64 = 9 * 1024;
/// A card of 2 GB says a little less, or exactly that
const SMALL_CARD_MB: u64 = 2200;
/// Sold with 16 GB, as in `recommended_memory`
const PLENTY_MEMORY_MB: u64 = 14_000;
/// Cards of 6 GB and of 12 GB, which also say a little less
const STRONG_CARD_MB: u64 = 5_500;
const TOP_CARD_MB: u64 = 11_500;
/// The game also needs the processor, and more so with a long view
const MANY_THREADS: usize = 8;
const USUAL_PIXELS: u64 = 2560 * 1600;

const NVIDIA: u32 = 0x10de;
const AMD: u32 = 0x1002;
const INTEL: u32 = 0x8086;
const QUALCOMM: u32 = 0x4d4f_4351;

/// What the number of the card says: "RTX 4070" is a 70 of its year, and "RX 6800S", a 800. Only the series whose
/// numbers are clear: a GTX, a Quadro or a Vega stay with the usual graphics.
fn model(vendor: u32, words: &[&str]) -> Option<Power> {
    let (_, word) = words.iter().zip(words.iter().skip(1)).find(|(series, _)| match vendor {
        NVIDIA => **series == "rtx",
        AMD => **series == "rx",
        INTEL => **series == "arc",
        _ => false,
    })?;
    let letters = |c: char| c.is_ascii_alphabetic();
    let (year, tier) = match vendor {
        INTEL => (word.chars().next()? as u32, word.get(1..)?.trim_end_matches(letters).parse::<u32>().ok()?),
        _ => {
            let number: u32 = word.trim_end_matches(letters).parse().ok()?;
            (number / 1000, number % 1000)
        }
    };
    let (strong, top) = match (vendor, year) {
        (NVIDIA, 2 | 3) => (60, 70),
        (NVIDIA, 4..=9) => (50, 70),
        (AMD, 5) => (700, 1000),
        (AMD, 6..=8) => (600, 700),
        (AMD, 9) => (60, 70),
        // "A750" and "B580". The "140V" and the like are inside the processor
        (INTEL, 0x61) => (700, 1000),
        (INTEL, 0x62) => (500, 1000),
        _ => return None,
    };
    match tier {
        t if t >= top => Some(Power::Top),
        t if t >= strong => Some(Power::Strong),
        _ => None,
    }
}

/// `vram_mb` is its own memory, or None if it cannot be known. None as an answer: it is not a real card, or who knows.
#[cfg_attr(not(windows), allow(dead_code))]
fn by_name(vendor: u32, name: &str, vram_mb: Option<u64>) -> Option<Power> {
    let name = name.to_lowercase().replace("(tm)", " ").replace("(r)", " ");
    let words: Vec<&str> = name.split_whitespace().collect();
    let own = |vram: Option<u64>| match (vram, model(vendor, &words)) {
        (Some(1..=SMALL_CARD_MB), _) => Power::Small,
        (Some(TOP_CARD_MB..), Some(Power::Top)) => Power::Top,
        (Some(STRONG_CARD_MB..), Some(_)) => Power::Strong,
        _ => Power::Enough,
    };
    match vendor {
        NVIDIA => Some(own(vram_mb)),
        // The Arc inside the processor are as good as many cards
        INTEL if words.contains(&"arc") => Some(own(vram_mb).max(Power::Enough)),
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
    match cards.iter().max()? {
        Power::Integrated => Some(Modest::Integrated),
        Power::Small => Some(Modest::Card),
        _ => None,
    }
}

fn powerful_with(memory_mb: u64, cards: &[Power], threads: usize, pixels: Option<u64>) -> bool {
    let needed = match pixels {
        None | Some(0) => return false,
        Some(1..=USUAL_PIXELS) => Power::Strong,
        Some(_) => Power::Top,
    };
    memory_mb >= PLENTY_MEMORY_MB && threads >= MANY_THREADS && cards.iter().max().is_some_and(|best| *best >= needed)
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

/// Linux gives numbers instead of names: enough to know the modest ones, not the powerful ones.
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

/// `pixels`: the ones of the screen, or None if they cannot be known.
pub fn this(pixels: Option<u64>) -> Computer {
    static PARTS: OnceLock<(u64, Vec<Power>)> = OnceLock::new();
    let (memory, cards) = PARTS.get_or_init(|| (total_memory_mb(), cards()));
    let threads = std::thread::available_parallelism().map_or(0, |n| n.get());
    Computer { modest: modest_with(*memory, cards), powerful: powerful_with(*memory, cards, threads, pixels) }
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
            (INTEL, "Intel(R) Arc(TM) Graphics", 128, Enough),
            (INTEL, "Intel(R) Arc(TM) A380 Graphics", 6000, Enough),
            (INTEL, "Intel(R) Arc(TM) A750 Graphics", 8000, Strong),
            (INTEL, "Intel(R) Arc(TM) B580 Graphics", 12100, Strong),
            (AMD, "AMD Radeon(TM) Graphics", 512, Integrated),
            (AMD, "AMD Radeon(TM) Graphics", 4096, Integrated),
            (AMD, "AMD Radeon(TM) RX Vega 10 Graphics", 2048, Integrated),
            (AMD, "AMD Radeon(TM) R5 Graphics", 1024, Integrated),
            (AMD, "AMD Radeon(TM) 610M", 512, Integrated),
            (AMD, "AMD Radeon(TM) 680M", 512, Integrated),
            (AMD, "AMD Radeon 780M Graphics", 512, Enough),
            (AMD, "AMD Radeon(TM) 890M Graphics", 512, Enough),
            (AMD, "AMD Radeon(TM) 8060S Graphics", 512, Enough),
            (AMD, "AMD Radeon RX 6500 XT", 4080, Enough),
            (AMD, "AMD Radeon RX 6550M", 4080, Enough),
            (AMD, "AMD Radeon RX 5700 XT", 8176, Strong),
            (AMD, "AMD Radeon RX 6600M", 8176, Strong),
            (AMD, "AMD Radeon(TM) RX 7700S", 8176, Strong),
            (AMD, "AMD Radeon RX 7600 XT", 16368, Strong),
            (AMD, "AMD Radeon RX 9060 XT", 16304, Strong),
            (AMD, "AMD Radeon RX 6800 XT", 16368, Top),
            (AMD, "AMD Radeon RX 9070 XT", 16304, Top),
            (AMD, "AMD Radeon RX 580 2048SP", 8176, Enough),
            (AMD, "Radeon RX Vega", 8176, Enough),
            (AMD, "AMD Radeon R7 M360", 2030, Small),
            (NVIDIA, "NVIDIA GeForce MX150", 1980, Small),
            (NVIDIA, "NVIDIA GeForce GT 710", 2010, Small),
            (NVIDIA, "NVIDIA GeForce GTX 1050", 4018, Enough),
            (NVIDIA, "NVIDIA GeForce GTX 1080 Ti", 11127, Enough),
            (NVIDIA, "NVIDIA GeForce GTX 1660 SUPER", 5980, Enough),
            (NVIDIA, "NVIDIA GeForce RTX 3050 Laptop GPU", 3964, Enough),
            (NVIDIA, "NVIDIA GeForce RTX 3050", 8018, Enough),
            (NVIDIA, "NVIDIA RTX 2000 Ada Generation", 16000, Enough),
            (NVIDIA, "NVIDIA RTX A2000", 6000, Enough),
            (NVIDIA, "Quadro RTX 4000", 8000, Enough),
            (NVIDIA, "NVIDIA GeForce RTX 2060", 5955, Strong),
            (NVIDIA, "NVIDIA GeForce RTX 4050 Laptop GPU", 5921, Strong),
            (NVIDIA, "NVIDIA GeForce RTX 3060", 12115, Strong),
            (NVIDIA, "NVIDIA GeForce RTX 3080", 10053, Strong),
            (NVIDIA, "NVIDIA GeForce RTX 5060 Ti", 15900, Strong),
            (NVIDIA, "NVIDIA GeForce RTX 4070 SUPER", 11994, Top),
            (NVIDIA, "NVIDIA GeForce RTX 5080", 15979, Top),
            // Without its memory, a doubt: neither modest nor powerful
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
        assert_eq!(modest_with(15 * GB, &[Strong, Integrated]), None);
        // A Mac with more than 8 GB, a virtual machine or a computer that does not say anything
        assert_eq!(modest_with(16 * GB, &[]), None);
        assert_eq!(modest_with(0, &[]), None);
    }

    #[test]
    fn a_powerful_computer_is_so_in_everything() {
        const MEMORY: u64 = 15_800;
        let (full_hd, wide, four_k) = (Some(1920 * 1080), Some(3440 * 1440), Some(3840 * 2160));
        assert!(powerful_with(MEMORY, &[Integrated, Strong], 12, full_hd));
        assert!(powerful_with(MEMORY, &[Strong], 8, Some(2560 * 1440)));
        assert!(!powerful_with(MEMORY, &[Strong], 16, wide));
        assert!(!powerful_with(MEMORY, &[Strong], 16, four_k));
        assert!(powerful_with(MEMORY, &[Top], 16, four_k));
        // Something falls short, or is not known
        assert!(!powerful_with(MEMORY, &[Enough], 16, full_hd));
        assert!(!powerful_with(12_000, &[Top], 16, full_hd));
        assert!(!powerful_with(MEMORY, &[Top], 6, full_hd));
        assert!(!powerful_with(0, &[Top], 16, full_hd));
        assert!(!powerful_with(MEMORY, &[], 16, full_hd));
        assert!(!powerful_with(MEMORY, &[Top], 0, full_hd));
        assert!(!powerful_with(MEMORY, &[Top], 16, Some(0)));
        assert!(!powerful_with(MEMORY, &[Top], 16, None));
    }

    #[test]
    fn this_computer_answers() {
        println!("{:?} {:?} {:?}", total_memory_mb(), cards(), this(Some(1920 * 1080)));
    }
}
