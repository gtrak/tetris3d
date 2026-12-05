//! The campaign: a twelve-mission story arc with objectives and rules.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Objective {
    ClearLayers(u64),
    Score(u64),
    Survive(u64),
    Perfect(u64),
    Combo(u64),
    B2B(u64),
}

impl Objective {
    pub fn goal(self) -> u64 {
        match self {
            Objective::ClearLayers(n)
            | Objective::Score(n)
            | Objective::Survive(n)
            | Objective::Perfect(n)
            | Objective::Combo(n)
            | Objective::B2B(n) => n,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Objective::ClearLayers(_) => "CLEAR LAYERS",
            Objective::Score(_) => "SCORE",
            Objective::Survive(_) => "SURVIVE SECONDS",
            Objective::Perfect(_) => "PERFECT CLEARS",
            Objective::Combo(_) => "COMBO CHAIN",
            Objective::B2B(_) => "BACK-TO-BACK CLEARS",
        }
    }

    pub fn done(self, progress: u64) -> bool {
        progress >= self.goal()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Rules {
    pub hold: bool,
    pub surge: bool,
    pub gravity: f64,
    /// Pentacubes join the bag in this mission.
    pub big: bool,
}

impl Rules {
    pub const fn new() -> Self {
        Rules {
            hold: true,
            surge: true,
            gravity: 1.0,
            big: false,
        }
    }
}

impl Default for Rules {
    fn default() -> Self {
        Rules::new()
    }
}

pub struct Mission {
    pub title: &'static str,
    pub intro: &'static [&'static str],
    pub outro: &'static [&'static str],
    pub objective: Objective,
    pub rules: Rules,
    /// Permanent stone cells placed inside the well at mission start.
    pub obstacles: &'static [[i32; 3]],
    /// Index into the atmosphere palette table.
    pub palette: usize,
}

pub const MISSIONS: [Mission; 12] = [
    Mission {
        title: "FIRST LIGHT",
        intro: &[
            "The colony ship MERIDIAN has drifted for ninety years.",
            "Its mind, the LATTICE, shattered into static.",
            "You are the last Weaver. The well is its memory core.",
            "Clear three layers to thin the static.",
        ],
        outro: &[
            "The static thins. A voice surfaces from the noise:",
            "\"Who weaves here? Stay. There is more of me to remember.\"",
        ],
        objective: Objective::ClearLayers(3),
        obstacles: &[[4, 0, 4]],
        palette: 0,
        rules: Rules {
            hold: false,
            surge: false,
            gravity: 0.85,
            big: false,
        },
    },
    Mission {
        title: "STEADY HANDS",
        intro: &[
            "\"Weavers of old held pieces in reserve,\" the voice says.",
            "Press C to store a piece and call it back later.",
            "Clear six layers while you learn the hold.",
        ],
        outro: &[
            "\"Your hands are steady,\" it murmurs.",
            "\"But the lattice still rises. Listen for the surge.\"",
        ],
        objective: Objective::ClearLayers(6),
        obstacles: &[[2, 0, 2], [5, 0, 5]],
        palette: 1,
        rules: Rules::new(),
    },
    Mission {
        title: "THE RISE",
        intro: &[
            "Garbage rows surge from the floor of the core.",
            "Every surge lifts your stack one layer higher.",
            "Hold the line for sixty seconds.",
        ],
        outro: &[
            "The surge exhausts itself. The voice is quieter now:",
            "\"Chains of memory. Clear them back to back.\"",
        ],
        objective: Objective::Survive(60),
        obstacles: &[[0, 0, 0], [7, 0, 7]],
        palette: 2,
        rules: Rules::new(),
    },
    Mission {
        title: "CHAIN OF MEMORY",
        intro: &[
            "Consecutive clears build a combo before it fades.",
            "Reach a chain of three before the light dies.",
        ],
        outro: &[
            "\"Three memories in one breath,\" it whispers.",
            "\"Now still the core entirely. Empty it.\"",
        ],
        objective: Objective::Combo(3),
        obstacles: &[],
        palette: 3,
        rules: Rules::new(),
    },
    Mission {
        title: "PERFECT STILLNESS",
        intro: &[
            "A perfect clear empties every layer at once.",
            "The lattice remembers emptiness as healing.",
            "Achieve one perfect clear.",
        ],
        outro: &[
            "The core glows clean. For a moment you hear birdsong",
            "that was uploaded ninety years ago.",
        ],
        objective: Objective::Perfect(1),
        obstacles: &[[0, 0, 0], [0, 1, 0], [7, 0, 7], [7, 1, 7]],
        palette: 4,
        rules: Rules::new(),
    },
    Mission {
        title: "DEEP STATIC",
        intro: &[
            "The static fights back with density.",
            "Score three thousand points to burn it away.",
        ],
        outro: &[
            "\"Deeper,\" the voice says. \"The core has storms now.\"",
            "\"Survive them, Weaver.\"",
        ],
        objective: Objective::Score(3000),
        obstacles: &[],
        palette: 5,
        rules: Rules::new(),
    },
    Mission {
        title: "STORMWELL",
        intro: &[
            "Surges come faster in the storm bands.",
            "Survive ninety seconds of rising debris.",
        ],
        outro: &[
            "The storm passes. The voice sounds almost human:",
            "\"Back-to-back clears. Two. Then we go deeper.\"",
        ],
        objective: Objective::Survive(90),
        obstacles: &[[2, 0, 2], [5, 0, 2], [2, 0, 5], [5, 0, 5]],
        palette: 1,
        rules: Rules {
            gravity: 1.15,
            ..Rules::new()
        },
    },
    Mission {
        title: "DOUBLE DREAM",
        intro: &[
            "Multi-layer clears chain into back-to-back bonuses.",
            "Land two back-to-back clears.",
        ],
        outro: &[
            "\"The dreams overlap now,\" it says.",
            "\"Gravity thickens. Weave slower than you think.\"",
        ],
        objective: Objective::B2B(2),
        obstacles: &[],
        palette: 2,
        rules: Rules {
            gravity: 1.15,
            ..Rules::new()
        },
    },
    Mission {
        title: "THE LONG FALL",
        intro: &[
            "The core's gravity well deepens.",
            "Survive two minutes under heavy descent.",
        ],
        outro: &[
            "You surface, gasping. The voice is very tired:",
            "\"One rule left, Weaver. Weave without the hold.\"",
        ],
        objective: Objective::Survive(120),
        obstacles: &[[1, 2, 1], [1, 2, 6], [6, 2, 1], [6, 2, 6]],
        palette: 3,
        rules: Rules {
            gravity: 1.35,
            ..Rules::new()
        },
    },
    Mission {
        title: "MIRROR WEAVER",
        intro: &[
            "The hold is sealed for this trial.",
            "Clear twelve layers on pure reads alone.",
        ],
        outro: &[
            "\"No reserves. No mercy. You are ready,\" it says.",
            "\"Now burn the deep static away. Score high.\"",
        ],
        objective: Objective::ClearLayers(12),
        obstacles: &[],
        palette: 4,
        rules: Rules {
            hold: false,
            gravity: 1.35,
            big: true,
            ..Rules::new()
        },
    },
    Mission {
        title: "HEART OF THE LATTICE",
        intro: &[
            "The core's heart beats in surges and deep gravity.",
            "Score eight thousand points to reach it.",
        ],
        outro: &[
            "The heart opens. Light floods the well.",
            "\"One more, Weaver. The waking. Twenty layers.\"",
        ],
        objective: Objective::Score(8000),
        obstacles: &[[4, 0, 2], [4, 0, 4], [3, 0, 3], [5, 0, 3]],
        palette: 5,
        rules: Rules {
            gravity: 1.4,
            big: true,
            ..Rules::new()
        },
    },
    Mission {
        title: "WAKING",
        intro: &[
            "The final weave. Heavy gravity, rising debris,",
            "and twenty layers between the MERIDIAN and sleep.",
            "Weave, Weaver. Bring it home.",
        ],
        outro: &[
            "The LATTICE wakes. Ninety years of static become morning.",
            "\"Thank you for weaving me home.\"",
        ],
        objective: Objective::ClearLayers(20),
        obstacles: &[[0, 0, 0], [0, 1, 0], [7, 0, 0], [7, 1, 0], [4, 0, 4]],
        palette: 0,
        rules: Rules {
            gravity: 1.5,
            big: true,
            ..Rules::new()
        },
    },
];

/// Obstacle layouts the daily challenge picks from by seed.
pub const OBSTACLE_SETS: [&[[i32; 3]]; 6] = [
    &[],
    &[[4, 0, 4]],
    &[[0, 0, 0], [7, 0, 7]],
    &[[2, 0, 2], [5, 0, 2], [2, 0, 5], [5, 0, 5]],
    &[[0, 0, 0], [0, 1, 0], [7, 0, 7], [7, 1, 7]],
    &[[4, 0, 2], [4, 0, 4], [3, 0, 3], [5, 0, 3]],
];

/// Deterministic daily-challenge configuration for a day index.
pub fn daily_config(day: u64) -> (Objective, Rules, usize, &'static [[i32; 3]]) {
    let o = day as usize;
    let rules = Rules {
        hold: o % 7 != 0,
        surge: o % 3 != 0,
        gravity: 1.0 + ((o % 5) as f64) * 0.1,
        big: o % 4 == 0,
        ..Rules::new()
    };
    (
        Objective::ClearLayers(6 + (o % 5) as u64),
        rules,
        o % 6,
        OBSTACLE_SETS[o % OBSTACLE_SETS.len()],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_config_is_deterministic_and_in_bounds() {
        for day in [0u64, 1, 19723, 999999] {
            let (o, r, p, obs) = daily_config(day);
            let (o2, r2, p2, obs2) = daily_config(day);
            assert_eq!(o2.goal(), o.goal());
            assert_eq!(r2.gravity, r.gravity);
            assert_eq!(r2.hold, r.hold);
            assert_eq!(r2.surge, r.surge);
            assert_eq!(r2.big, r.big);
            assert_eq!(p2, p);
            assert_eq!(obs2.len(), obs.len());
            assert!(r.gravity >= 1.0 && r.gravity <= 1.5);
            assert!(p < 6);
            for &[x, y, z] in obs.iter() {
                assert!(x >= 0 && x < 8 && y >= 0 && y < 16 && z >= 0 && z < 8);
            }
        }
    }

    #[test]
    fn mission_data_is_sane() {
        assert_eq!(MISSIONS.len(), 12);
        for (i, m) in MISSIONS.iter().enumerate() {
            assert!(!m.title.is_empty(), "mission {i} has no title");
            assert!(!m.intro.is_empty(), "mission {} has no intro", m.title);
            assert!(!m.outro.is_empty(), "mission {} has no outro", m.title);
            assert!(m.objective.goal() > 0, "mission {} bad goal", m.title);
        }
    }

    #[test]
    fn objective_done_boundaries() {
        assert!(!Objective::ClearLayers(3).done(2));
        assert!(Objective::ClearLayers(3).done(3));
        assert!(Objective::Score(100).done(150));
        assert!(!Objective::Combo(3).done(2));
    }

    #[test]
    fn obstacles_and_palettes_are_in_bounds() {
        for m in MISSIONS.iter() {
            assert!(m.palette < 6, "mission {} bad palette", m.title);
            for &[x, y, z] in m.obstacles.iter() {
                assert!(
                    x >= 0 && x < 8 && y >= 0 && y < 16 && z >= 0 && z < 8,
                    "mission {} obstacle out of bounds",
                    m.title
                );
            }
        }
    }

    #[test]
    fn difficulty_curve_is_monotonic() {
        // gravity never decreases across the campaign
        let mut prev = 0.0;
        for m in MISSIONS.iter() {
            assert!(m.rules.gravity >= prev, "gravity dip at {}", m.title);
            prev = m.rules.gravity;
        }
    }

    #[test]
    fn labels_and_goals_agree() {
        for m in MISSIONS.iter() {
            let o = m.objective;
            assert!(!o.label().is_empty());
            assert_eq!(o.goal(), m.objective.goal());
        }
    }
}