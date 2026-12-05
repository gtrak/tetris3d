//! Local achievement tracking: a persisted bitmask plus toast text.

use std::path::PathBuf;

pub const NAMES: [&str; 8] = [
    "FIRST CLEAR",
    "PERFECT MEMORY",
    "CHAIN x5",
    "ECHO x3",
    "HALF REBUILT",
    "THE LATTICE WAKES",
    "FIFTY K",
    "SURF RIDER",
];

pub const COUNT: usize = 8;

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d.as_os_str()).join("tetris3d").join("achievements.txt"))
}

pub fn load() -> u32 {
    path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

pub fn save(mask: u32) {
    if let Some(p) = path() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, mask.to_string());
    }
}

/// Returns true when the achievement was not already unlocked.
pub fn grant(mask: &mut u32, id: usize) -> bool {
    let bit = 1u32 << id;
    if *mask & bit != 0 {
        return false;
    }
    *mask |= bit;
    save(*mask);
    true
}

pub fn count(mask: u32) -> usize {
    (0..COUNT).filter(|&i| mask & (1 << i) != 0).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grant_is_once_only() {
        let mut mask = 0;
        assert!(grant(&mut mask, 0));
        assert!(!grant(&mut mask, 0));
        assert!(grant(&mut mask, 3));
        assert_eq!(count(mask), 2);
        assert!(grant(&mut mask, 7));
        assert_eq!(count(mask), 3);
    }

    #[test]
    fn full_mask_counts_all() {
        let mask = (1 << COUNT) - 1;
        assert_eq!(count(mask), COUNT);
    }
}