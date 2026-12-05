use std::path::PathBuf;

pub fn app_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d.as_os_str()).join("tetris3d"))
}

fn path(name: &str) -> Option<PathBuf> {
    app_dir().map(|d| d.join(name))
}

fn ensure_dir() {
    if let Some(d) = app_dir() {
        let _ = std::fs::create_dir_all(d);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub shake: bool,
    pub music: bool,
    pub sfx_vol: u8,
    pub surge: bool,
    pub contrast: bool,
    pub reduce_motion: bool,
    /// Ghost opacity step: 0 off, 1..3 fainter..stronger.
    pub ghost: u8,
    /// Flip left/right stick vertical axis for controllers that report Y
    /// with the opposite sign.
    pub stick_y_invert: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            shake: true,
            music: true,
            sfx_vol: 70,
            surge: true,
            contrast: false,
            reduce_motion: false,
            ghost: 2,
            stick_y_invert: false,
        }
    }
}

fn parse_bool(s: &str) -> bool {
    s == "1" || s.eq_ignore_ascii_case("true")
}

pub fn load_settings() -> Settings {
    let mut s = Settings::default();
    if let Some(p) = path("settings.txt") {
        if let Ok(txt) = std::fs::read_to_string(p) {
            for line in txt.lines() {
                let Some((k, v)) = line.split_once('=') else {
                    continue;
                };
                match k {
                    "shake" => s.shake = parse_bool(v),
                    "music" => s.music = parse_bool(v),
                    "surge" => s.surge = parse_bool(v),
                    "contrast" => s.contrast = parse_bool(v),
                    "reduce_motion" => s.reduce_motion = parse_bool(v),
                    "ghost" => s.ghost = v.trim().parse().unwrap_or(s.ghost).min(3),
                    "stick_y_invert" => s.stick_y_invert = parse_bool(v),
                    "sfx_vol" => s.sfx_vol = v.trim().parse().unwrap_or(s.sfx_vol),
                    _ => {}
                }
            }
        }
    }
    s
}

pub fn save_settings(s: &Settings) {
    if let Some(p) = path("settings.txt") {
        ensure_dir();
        let _ = std::fs::write(
            p,
            format!(
                "shake={}\nmusic={}\nsurge={}\ncontrast={}\nreduce_motion={}\nghost={}\nstick_y_invert={}\nsfx_vol={}\n",
                if s.shake { 1 } else { 0 },
                if s.music { 1 } else { 0 },
                if s.surge { 1 } else { 0 },
                if s.contrast { 1 } else { 0 },
                if s.reduce_motion { 1 } else { 0 },
                s.ghost,
                if s.stick_y_invert { 1 } else { 0 },
                s.sfx_vol
            ),
        );
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Career {
    pub runs: u64,
    pub lines: u64,
    pub perfects: u64,
    pub surges: u64,
    pub seconds: u64,
}

pub fn load_career() -> Career {
    let mut c = Career::default();
    if let Some(p) = path("career.txt") {
        if let Ok(txt) = std::fs::read_to_string(p) {
            for line in txt.lines() {
                let Some((k, v)) = line.split_once('=') else {
                    continue;
                };
                let n: u64 = v.trim().parse().unwrap_or(0);
                match k {
                    "runs" => c.runs = n,
                    "lines" => c.lines = n,
                    "perfects" => c.perfects = n,
                    "surges" => c.surges = n,
                    "seconds" => c.seconds = n,
                    _ => {}
                }
            }
        }
    }
    c
}

pub fn save_career(c: &Career) {
    if let Some(p) = path("career.txt") {
        ensure_dir();
        let _ = std::fs::write(
            p,
            format!(
                "runs={}\nlines={}\nperfects={}\nsurges={}\nseconds={}\n",
                c.runs, c.lines, c.perfects, c.surges, c.seconds
            ),
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScoreEntry {
    pub score: u64,
    pub level: u32,
    pub when: u64,
}

pub fn load_top5() -> Vec<ScoreEntry> {
    let mut out = Vec::new();
    if let Some(p) = path("top5.txt") {
        if let Ok(txt) = std::fs::read_to_string(p) {
            for line in txt.lines() {
                let parts: Vec<&str> = line.split(',').collect();
                if parts.len() == 3 {
                    if let (Ok(score), Ok(level), Ok(when)) = (
                        parts[0].trim().parse(),
                        parts[1].trim().parse(),
                        parts[2].trim().parse(),
                    ) {
                        out.push(ScoreEntry { score, level, when });
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.score.cmp(&a.score));
    out.truncate(5);
    out
}

pub fn save_top5(entries: &[ScoreEntry]) {
    if let Some(p) = path("top5.txt") {
        ensure_dir();
        let mut list: Vec<String> = entries
            .iter()
            .map(|e| format!("{},{},{}", e.score, e.level, e.when))
            .collect();
        list.sort();
        let _ = std::fs::write(p, list.join("\n") + "\n");
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CampaignProgress {
    pub unlocked: usize,
    pub cleared_mask: u32,
    /// New Game+ loops completed; raises gravity on replays.
    pub loops: u32,
}

impl Default for CampaignProgress {
    fn default() -> Self {
        CampaignProgress {
            unlocked: 1,
            cleared_mask: 0,
            loops: 0,
        }
    }
}

impl CampaignProgress {
    pub fn cleared(&self, i: usize) -> bool {
        self.cleared_mask & (1 << i) != 0
    }

    pub fn mark_cleared(&mut self, i: usize) {
        self.cleared_mask |= 1 << i;
        if i + 2 > self.unlocked {
            self.unlocked = (i + 2).min(12);
        }
    }

    /// First unlocked mission not yet cleared; wraps to the start if all are.
    pub fn next_mission(&self) -> usize {
        for i in 0..12 {
            if i < self.unlocked && !self.cleared(i) {
                return i;
            }
        }
        0
    }
}

pub fn parse_campaign(txt: &str) -> CampaignProgress {
    let mut p = CampaignProgress::default();
    for line in txt.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k {
            "unlocked" => p.unlocked = v.trim().parse().unwrap_or(0).min(12),
            "cleared" => p.cleared_mask = v.trim().parse().unwrap_or(0),
            "loop" => p.loops = v.trim().parse().unwrap_or(0).min(99),
            _ => {}
        }
    }
    p
}

pub fn serialize_campaign(p: &CampaignProgress) -> String {
    format!(
        "unlocked={}\ncleared={}\nloop={}\n",
        p.unlocked, p.cleared_mask, p.loops
    )
}

pub fn load_campaign() -> CampaignProgress {
    path("campaign.txt")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| parse_campaign(&t))
        .unwrap_or_default()
}

pub fn save_campaign(p: &CampaignProgress) {
    if let Some(file) = path("campaign.txt") {
        ensure_dir();
        let _ = std::fs::write(file, serialize_campaign(p));
    }
}

/// Insert `e` into the top-5 list, keeping best-first order.
pub fn push_top5(entries: &mut Vec<ScoreEntry>, e: ScoreEntry) {
    entries.push(e);
    entries.sort_by(|a, b| b.score.cmp(&a.score));
    entries.truncate(5);
}

fn daily_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| {
        PathBuf::from(d.as_os_str())
            .join("tetris3d")
            .join("daily.txt")
    })
}

pub fn parse_daily_best(txt: &str, day: u64) -> u64 {
    txt.lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(k, _)| *k == day.to_string())
        .filter_map(|(_, v)| v.trim().parse().ok())
        .max()
        .unwrap_or(0)
}

pub fn load_daily_best(day: u64) -> u64 {
    daily_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| parse_daily_best(&t, day))
        .unwrap_or(0)
}

pub fn save_daily_best(day: u64, score: u64) {
    let Some(p) = daily_path() else { return };
    ensure_dir();
    let mut lines: Vec<(u64, u64)> = Vec::new();
    if let Ok(txt) = std::fs::read_to_string(&p) {
        for l in txt.lines() {
            if let Some((k, v)) = l.split_once('=') {
                if let (Ok(d), Ok(s)) = (k.trim().parse::<u64>(), v.trim().parse::<u64>()) {
                    lines.push((d, s));
                }
            }
        }
    }
    match lines.iter_mut().find(|(d, _)| *d == day) {
        Some(e) => e.1 = e.1.max(score),
        None => lines.push((day, score)),
    }
    lines.sort();
    if lines.len() > 64 {
        lines.drain(..lines.len() - 64);
    }
    let out: Vec<String> = lines.iter().map(|(d, s)| format!("{d}={s}")).collect();
    let _ = std::fs::write(p, out.join("\n") + "\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip() {
        let s = Settings {
            shake: false,
            music: true,
            sfx_vol: 42,
            surge: false,
            contrast: true,
            reduce_motion: true,
            ghost: 3,
            stick_y_invert: true,
        };
        let txt = format!(
            "shake={}\nmusic={}\nsurge={}\ncontrast={}\nreduce_motion={}\nghost={}\nstick_y_invert={}\nsfx_vol={}\n",
            if s.shake { 1 } else { 0 },
            if s.music { 1 } else { 0 },
            if s.surge { 1 } else { 0 },
            if s.contrast { 1 } else { 0 },
            if s.reduce_motion { 1 } else { 0 },
            s.ghost,
            if s.stick_y_invert { 1 } else { 0 },
            s.sfx_vol
        );
        let mut back = Settings::default();
        for line in txt.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k {
                "shake" => back.shake = parse_bool(v),
                "music" => back.music = parse_bool(v),
                "surge" => back.surge = parse_bool(v),
                "contrast" => back.contrast = parse_bool(v),
                "reduce_motion" => back.reduce_motion = parse_bool(v),
                "ghost" => back.ghost = v.trim().parse().unwrap_or(back.ghost),
                "stick_y_invert" => back.stick_y_invert = parse_bool(v),
                "sfx_vol" => back.sfx_vol = v.trim().parse().unwrap_or(back.sfx_vol),
                _ => {}
            }
        }
        assert_eq!(back, s);
    }

    #[test]
    fn campaign_progress_marks_and_unlocks() {
        let mut p = CampaignProgress::default();
        assert_eq!(p.next_mission(), 0);
        p.mark_cleared(0);
        assert!(p.cleared(0));
        assert_eq!(p.unlocked, 2);
        assert_eq!(p.next_mission(), 1);
        for i in 1..12 {
            p.mark_cleared(i);
        }
        assert_eq!(p.unlocked, 12);
        assert_eq!(p.next_mission(), 0);
    }

    #[test]
    fn daily_best_roundtrip() {
        let txt = "19700=0\n19723=4200\n19723=99\n";
        assert_eq!(parse_daily_best(txt, 19723), 4200);
        assert_eq!(parse_daily_best(txt, 0), 0);
        assert_eq!(parse_daily_best("", 5), 0);
    }

    #[test]
    fn campaign_roundtrip() {
        let mut p = CampaignProgress::default();
        p.mark_cleared(0);
        p.mark_cleared(2);
        let txt = serialize_campaign(&p);
        assert_eq!(parse_campaign(&txt), p);
    }

    #[test]
    fn top5_keeps_best_five() {
        let mut list = Vec::new();
        for i in 0..9u64 {
            push_top5(
                &mut list,
                ScoreEntry {
                    score: i * 10,
                    level: 1,
                    when: i,
                },
            );
        }
        assert_eq!(list.len(), 5);
        assert_eq!(list[0].score, 80);
        assert_eq!(list[4].score, 40);
        for w in list.windows(2) {
            assert!(w[0].score >= w[1].score);
        }
    }

    #[test]
    fn career_defaults_are_zero() {
        let c = Career::default();
        assert_eq!((c.runs, c.lines, c.perfects, c.surges, c.seconds), (0, 0, 0, 0, 0));
    }
}