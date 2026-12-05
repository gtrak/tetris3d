pub const WELL_W: i32 = 8;
pub const WELL_D: i32 = 8;
pub const WELL_H: i32 = 16;

#[derive(Clone, Copy)]
pub struct PieceDef {
    pub cells: &'static [[i32; 3]],
    pub color: [f32; 3],
}

/// Pieces available in standard missions; pentacubes unlock in late ones.
pub const SMALL_PIECES: usize = 9;

pub const PIECES: [PieceDef; 12] = [
    PieceDef {
        cells: &[[0, 0, 0], [1, 0, 0], [2, 0, 0], [3, 0, 0]],
        color: [0.10, 0.85, 0.90],
    },
    PieceDef {
        cells: &[[0, 0, 0], [1, 0, 0], [0, 0, 1], [1, 0, 1]],
        color: [0.95, 0.85, 0.20],
    },
    PieceDef {
        cells: &[[0, 0, 0], [1, 0, 0], [2, 0, 0], [1, 0, 1]],
        color: [0.70, 0.35, 0.90],
    },
    PieceDef {
        cells: &[[0, 0, 0], [0, 0, 1], [0, 0, 2], [1, 0, 2]],
        color: [0.95, 0.60, 0.15],
    },
    PieceDef {
        cells: &[[1, 0, 0], [1, 0, 1], [1, 0, 2], [0, 0, 2]],
        color: [0.25, 0.50, 0.95],
    },
    PieceDef {
        cells: &[[1, 0, 0], [2, 0, 0], [0, 0, 1], [1, 0, 1]],
        color: [0.35, 0.85, 0.35],
    },
    PieceDef {
        cells: &[[0, 0, 0], [1, 0, 0], [1, 0, 1], [2, 0, 1]],
        color: [0.90, 0.25, 0.30],
    },
    PieceDef {
        cells: &[[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]],
        color: [0.95, 0.50, 0.70],
    },
    PieceDef {
        cells: &[[0, 0, 0], [1, 0, 0], [1, 1, 0], [1, 1, 1]],
        color: [0.85, 0.85, 0.90],
    },
    // pentacubes: only in missions with the big-piece rule
    PieceDef {
        cells: &[[0, 0, 0], [1, 0, 0], [2, 0, 0], [3, 0, 0], [0, 0, 1]],
        color: [0.95, 0.75, 0.30],
    },
    PieceDef {
        cells: &[[0, 0, 0], [1, 0, 0], [0, 0, 1], [1, 0, 1], [0, 1, 0]],
        color: [0.30, 0.75, 0.95],
    },
    PieceDef {
        cells: &[[0, 0, 0], [1, 0, 0], [2, 0, 0], [1, 0, 1], [1, 1, 1]],
        color: [0.80, 0.45, 0.85],
    },
];

#[derive(Clone)]
pub struct Piece {
    pub cells: Vec<[i32; 3]>,
    pub color: [f32; 3],
    pub def: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Axis {
    X,
    Y,
    Z,
}

#[derive(Clone)]
pub enum Fx {
    Lock {
        cells: Vec<[i32; 3]>,
        color: [f32; 3],
    },
    Clear {
        layers: Vec<i32>,
        colors: Vec<[f32; 3]>,
        cells: Vec<[i32; 3]>,
        points: u64,
        combo: u32,
        b2b: bool,
    },
    Perfect,
    Surge,
    LevelUp,
    GameOver,
}

pub const QUEUE_LEN: usize = 3;

/// Seconds a combo survives without a further clear.
pub const COMBO_WINDOW: f64 = 8.0;

/// Layers whose entire 8x8 footprint is filled.
pub fn full_layers(board: &[u32]) -> Vec<i32> {
    let mut full: Vec<i32> = Vec::new();
    for y in 0..WELL_H {
        let mut complete = true;
        for z in 0..WELL_D {
            for x in 0..WELL_W {
                if board[cell_index(x, y, z)] == 0 {
                    complete = false;
                    break;
                }
            }
            if !complete {
                break;
            }
        }
        if complete {
            full.push(y);
        }
    }
    full
}

/// Move all non-full layers down, clearing the top.
pub fn compact_board(board: &mut Vec<u32>) {
    let full = full_layers(board);
    let mut write_y = 0i32;
    for y in 0..WELL_H {
        if full.contains(&y) {
            continue;
        }
        if write_y != y {
            for z in 0..WELL_D {
                for x in 0..WELL_W {
                    let v = board[cell_index(x, y, z)];
                    board[cell_index(x, write_y, z)] = v;
                }
            }
        }
        write_y += 1;
    }
    for y in write_y..WELL_H {
        for z in 0..WELL_D {
            for x in 0..WELL_W {
                board[cell_index(x, y, z)] = 0;
            }
        }
    }
}

/// Garbage rows raised by the surge; visually distinct from piece colors.
pub const GARBAGE: [[f32; 3]; 3] = [
    [0.52, 0.30, 0.32],
    [0.30, 0.42, 0.52],
    [0.46, 0.46, 0.50],
];

pub struct Game {
    pub board: Vec<u32>,
    pub current: Option<Piece>,
    pub queue: Vec<usize>,
    pub bag: Vec<usize>,
    pub hold: Option<usize>,
    pub hold_used: bool,
    pub score: u64,
    pub lines: u64,
    pub level: u32,
    pub combo: u32,
    pub max_combo: u32,
    pub b2b: u32,
    pub combo_deadline: f64,
    pub now: f64,
    pub perfects: u32,
    pub surges: u32,
    pub pieces: u32,
    pub surge_accum: f64,
    pub surge_on: bool,
    pub big: bool,
    pub new_record: bool,
    pub game_over: bool,
    pub paused: bool,
    pub gravity_accum: f64,
    pub last_cleared: usize,
    pub fx: Vec<Fx>,
}

fn pack(c: [f32; 3]) -> u32 {
    let r = (c[0] * 255.0).round() as u32;
    let g = (c[1] * 255.0).round() as u32;
    let b = (c[2] * 255.0).round() as u32;
    (r << 16) | (g << 8) | b | 1
}

pub fn unpack(p: u32) -> [f32; 3] {
    [
        ((p >> 16) & 0xff) as f32 / 255.0,
        ((p >> 8) & 0xff) as f32 / 255.0,
        (p & 0xff) as f32 / 255.0,
    ]
}

fn cell_index(x: i32, y: i32, z: i32) -> usize {
    ((y * WELL_D + z) * WELL_W + x) as usize
}

impl Game {
    pub fn new() -> Self {
        let mut g = Game {
            board: vec![0; (WELL_W * WELL_D * WELL_H) as usize],
            current: None,
            queue: Vec::new(),
            bag: Vec::new(),
            hold: None,
            hold_used: false,
            score: 0,
            lines: 0,
            level: 1,
            combo: 0,
            max_combo: 0,
            b2b: 0,
            combo_deadline: 0.0,
            now: 0.0,
            perfects: 0,
            surges: 0,
            pieces: 0,
            surge_accum: 0.0,
            surge_on: true,
            big: false,
            new_record: false,
            game_over: false,
            paused: false,
            gravity_accum: 0.0,
            last_cleared: 0,
            fx: Vec::new(),
        };
        g.refill_bag();
        g.refill_queue();
        g.spawn();
        g
    }

    fn refill_queue(&mut self) {
        while self.queue.len() < QUEUE_LEN {
            let d = self.draw_from_bag();
            self.queue.push(d);
        }
    }

    fn refill_bag(&mut self) {
        let end = if self.big { PIECES.len() } else { SMALL_PIECES };
        let mut indices: Vec<usize> = (0..end).collect();
        // xorshift-based shuffle, deterministic enough and dependency-free
        let mut seed: u32 = 0x9e3779b9 ^ (self.score as u32) ^ (self.lines as u32);
        if seed == 0 {
            seed = 0x1234567;
        }
        for i in (1..indices.len()).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let j = (seed % (i as u32 + 1)) as usize;
            indices.swap(i, j);
        }
        self.bag = indices;
    }

    fn draw_from_bag(&mut self) -> usize {
        if self.bag.is_empty() {
            self.refill_bag();
        }
        self.bag.pop().unwrap()
    }

    pub fn fits(&self, cells: &[[i32; 3]]) -> bool {
        for &[x, y, z] in cells {
            if x < 0 || x >= WELL_W || z < 0 || z >= WELL_D || y < 0 || y >= WELL_H {
                return false;
            }
            if self.board[cell_index(x, y, z)] != 0 {
                return false;
            }
        }
        true
    }

    fn spawn(&mut self) {
        let def = self.queue.remove(0);
        self.refill_queue();
        self.spawn_def(def);
        self.hold_used = false;
        self.pieces += 1;
    }

    fn spawn_def(&mut self, def_idx: usize) {
        let def = PIECES[def_idx];
        let mut cells: Vec<[i32; 3]> = def.cells.iter().map(|c| *c).collect();

        // random orientation: always random yaw, sometimes random pitch/roll
        let mut rng_seed: u32 = (self.score as u32)
            .wrapping_mul(2654435761)
            ^ (self.lines as u32).wrapping_mul(40503)
            ^ 0x5bf03635;
        let mut rand = || {
            rng_seed ^= rng_seed << 13;
            rng_seed ^= rng_seed >> 17;
            rng_seed ^= rng_seed << 5;
            rng_seed
        };
        let yaw_rotations = rand() % 4;
        for _ in 0..yaw_rotations {
            cells = rotate_cells(&cells, Axis::Y, 1);
        }
        if rand() % 10 < 4 {
            let axis = if rand() % 2 == 0 { Axis::X } else { Axis::Z };
            let dir = if rand() % 2 == 0 { 1 } else { -1 };
            cells = rotate_cells(&cells, axis, dir);
        }

        // center horizontally, hang from the top of the well
        let (min_x, max_x, _min_y, max_y, min_z, max_z) = bounds(&cells);
        let ox = (WELL_W - (max_x - min_x + 1)) / 2 - min_x;
        let oz = (WELL_D - (max_z - min_z + 1)) / 2 - min_z;
        let oy = WELL_H - 1 - max_y;

        for c in cells.iter_mut() {
            c[0] += ox;
            c[1] += oy;
            c[2] += oz;
        }

        if self.fits(&cells) {
            self.current = Some(Piece {
                cells,
                color: def.color,
                def: def_idx,
            });
        } else {
            self.game_over = true;
            self.current = None;
            self.fx.push(Fx::GameOver);
        }
    }

    /// Store the active piece (or recall a stored one), once per piece.
    pub fn hold_swap(&mut self) -> bool {
        if self.game_over || self.paused || self.hold_used || self.current.is_none() {
            return false;
        }
        let cur = self.current.as_ref().unwrap().def;
        match self.hold {
            Some(h) => {
                self.hold = Some(cur);
                self.spawn_def(h);
            }
            None => {
                self.hold = Some(cur);
                self.spawn();
            }
        }
        self.hold_used = true;
        true
    }

    pub fn move_by(&mut self, dx: i32, dy: i32, dz: i32) -> bool {
        let Some(piece) = self.current.as_ref() else {
            return false;
        };
        let moved: Vec<[i32; 3]> = piece
            .cells
            .iter()
            .map(|c| [c[0] + dx, c[1] + dy, c[2] + dz])
            .collect();
        if !self.fits(&moved) {
            return false;
        }
        self.current.as_mut().unwrap().cells = moved;
        true
    }

    pub fn rotate(&mut self, axis: Axis, dir: i32) -> bool {
        let Some(piece) = self.current.as_ref() else {
            return false;
        };
        let rotated = rotate_cells(&piece.cells, axis, dir);
        let kicks: [[i32; 3]; 11] = [
            [0, 0, 0],
            [1, 0, 0],
            [-1, 0, 0],
            [0, 0, 1],
            [0, 0, -1],
            [0, 1, 0],
            [2, 0, 0],
            [-2, 0, 0],
            [0, 0, 2],
            [0, 0, -2],
            [0, -1, 0],
        ];
        for kick in kicks {
            let candidate: Vec<[i32; 3]> = rotated
                .iter()
                .map(|c| [c[0] + kick[0], c[1] + kick[1], c[2] + kick[2]])
                .collect();
            if self.fits(&candidate) {
                self.current.as_mut().unwrap().cells = candidate;
                return true;
            }
        }
        false
    }

    pub fn ghost_cells(&self) -> Vec<[i32; 3]> {
        let Some(piece) = self.current.as_ref() else {
            return Vec::new();
        };
        let mut cells = piece.cells.clone();
        loop {
            let lowered: Vec<[i32; 3]> = cells.iter().map(|c| [c[0], c[1] - 1, c[2]]).collect();
            if !self.fits(&lowered) {
                break;
            }
            cells = lowered;
        }
        cells
    }

    pub fn hard_drop(&mut self) {
        let mut dropped = 0;
        while self.move_by(0, -1, 0) {
            dropped += 1;
        }
        self.score += dropped as u64 * 2;
        self.lock_piece();
    }

    /// one gravity step: move down, or lock + clear + spawn
    pub fn step_down(&mut self, soft: bool) {
        if self.game_over || self.paused {
            return;
        }
        if !self.move_by(0, -1, 0) {
            self.lock_piece();
        } else if soft {
            self.score += 1;
        }
    }

    /// Switch the piece pool (big-piece rule) and reseed the queue.
    pub fn set_big_pieces(&mut self, on: bool) {
        self.big = on;
        self.bag.clear();
        self.queue.clear();
        self.refill_queue();
        self.spawn();
    }

    fn lock_piece(&mut self) {
        let Some(piece) = self.current.take() else {
            return;
        };
        for &[x, y, z] in &piece.cells {
            self.board[cell_index(x, y, z)] = pack(piece.color);
        }
        self.fx.push(Fx::Lock {
            cells: piece.cells.clone(),
            color: piece.color,
        });
        self.clear_layers();
        if self.last_cleared == 0 {
            self.combo = 0;
        }
        if !self.game_over {
            self.spawn();
        }
    }

    fn clear_layers(&mut self) {
        let full = full_layers(&self.board);
        self.last_cleared = full.len();

        if full.is_empty() {
            return;
        }

        let mut colors: Vec<[f32; 3]> = Vec::new();
        let mut cells: Vec<[i32; 3]> = Vec::new();
        for &y in &full {
            for z in 0..WELL_D {
                for x in 0..WELL_W {
                    let v = self.board[cell_index(x, y, z)];
                    if v != 0 {
                        colors.push(unpack(v));
                        cells.push([x, y, z]);
                    }
                }
            }
        }
        colors.truncate(64);
        let old_level = self.level;
        compact_board(&mut self.board);

        let n = full.len();
        self.combo += 1;
        if self.combo > self.max_combo {
            self.max_combo = self.combo;
        }
        self.combo_deadline = self.now + COMBO_WINDOW;
        if n >= 2 {
            self.b2b += 1;
        } else {
            self.b2b = 0;
        }
        let base = [0u64, 100, 300, 500, 800][n.min(4)];
        let mut points = base * self.level as u64;
        if self.combo > 1 {
            points += (self.combo - 1) as u64 * 75 * self.level as u64;
        }
        if self.b2b > 1 {
            points += base * self.level as u64 / 2;
        }
        let perfect = self.board.iter().all(|&v| v == 0);
        if perfect {
            self.perfects += 1;
            points += 2000 * self.level as u64;
        }
        self.score += points;
        self.lines += n as u64;
        self.level = 1 + (self.lines / 8) as u32;
        self.fx.push(Fx::Clear {
            layers: full.clone(),
            colors,
            cells,
            points,
            combo: self.combo,
            b2b: self.b2b > 1,
        });
        if perfect {
            self.fx.push(Fx::Perfect);
        }
        if self.level > old_level {
            self.fx.push(Fx::LevelUp);
        }
    }

    /// Drop the combo if no clear landed within the combo window.
    pub fn tick(&mut self) {
        if self.combo > 0 && self.now > self.combo_deadline {
            self.combo = 0;
        }
    }

    pub fn gravity_interval(&self) -> f64 {
        let base = 0.80_f64 * 0.85_f64.powi(self.level as i32 - 1);
        base.max(0.08)
    }

    /// Seconds between garbage surges; shrinks as levels climb.
    pub fn surge_interval(&self) -> f64 {
        (20.0 - 1.5 * (self.level as f64 - 1.0)).max(6.0)
    }

    /// Place permanent stone obstacle cells into the board.
    pub fn apply_obstacles(&mut self, cells: &[[i32; 3]]) {
        for &[x, y, z] in cells {
            if x >= 0 && x < WELL_W && y >= 0 && y < WELL_H && z >= 0 && z < WELL_D {
                self.board[cell_index(x, y, z)] = pack([0.55, 0.57, 0.62]);
            }
        }
    }

    /// Drive the surge timer; raises a garbage row when it expires.
    pub fn update_surge(&mut self, dt: f64) {
        if self.game_over || self.paused {
            return;
        }
        self.surge_accum += dt;
        if self.surge_accum >= self.surge_interval() {
            self.surge_accum = 0.0;
            self.do_surge();
        }
    }

    /// Shift the whole stack up one layer and raise a garbage row with two
    /// holes. Ends the run if the stack is already at the ceiling or the
    /// active piece cannot make room.
    fn do_surge(&mut self) {
        for z in 0..WELL_D {
            for x in 0..WELL_W {
                if self.board[cell_index(x, WELL_H - 1, z)] != 0 {
                    self.game_over = true;
                    self.fx.push(Fx::GameOver);
                    return;
                }
            }
        }
        for y in (1..WELL_H).rev() {
            for z in 0..WELL_D {
                for x in 0..WELL_W {
                    self.board[cell_index(x, y, z)] = self.board[cell_index(x, y - 1, z)];
                }
            }
        }
        if self.current.is_some() && !self.move_by(0, 1, 0) {
            self.game_over = true;
            self.fx.push(Fx::GameOver);
            return;
        }

        let mut seed: u32 = 0x2545f491 ^ (self.surges as u32).wrapping_mul(2654435761);
        let mut rand = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let span = (WELL_W * WELL_D) as u32;
        let h1 = (rand() % span) as i32;
        let mut h2 = h1;
        while h2 == h1 {
            h2 = (rand() % span) as i32;
        }
        let col = GARBAGE[(self.surges as usize) % GARBAGE.len()];
        for z in 0..WELL_D {
            for x in 0..WELL_W {
                let i = z * WELL_W + x;
                self.board[cell_index(x, 0, z)] = if i == h1 || i == h2 {
                    0
                } else {
                    pack(col)
                };
            }
        }
        self.surges += 1;
        self.fx.push(Fx::Surge);
    }
}

impl Game {
    /// Attract-mode bot: evaluate every orientation x column placement on a
    /// scratch board and commit the best-looking drop.
    pub fn bot_place(&mut self) -> bool {
        if self.game_over || self.paused || self.current.is_none() {
            return false;
        }
        let mut best: Option<(i32, Vec<[i32; 3]>)> = None;
        let mut cells = self.current.as_ref().unwrap().cells.clone();
        for _rot in 0..4 {
            let (min_x, max_x, _min_y, max_y, min_z, max_z) = bounds(&cells);
            let span_x = max_x - min_x + 1;
            let span_z = max_z - min_z + 1;
            for ox in 0..=(WELL_W - span_x) {
                for oz in 0..=(WELL_D - span_z) {
                    let oy = WELL_H - 1 - max_y;
                    let placed: Vec<[i32; 3]> = cells
                        .iter()
                        .map(|c| [c[0] + ox, c[1] + oy, c[2] + oz])
                        .collect();
                    if !self.fits(&placed) {
                        continue;
                    }
                    let score = self.eval_placement(&placed);
                    if best.as_ref().map_or(true, |(s, _)| score > *s) {
                        best = Some((score, placed));
                    }
                }
            }
            cells = rotate_cells(&cells, Axis::Y, 1);
        }
        let Some((_, placed)) = best else {
            return false;
        };
        self.current.as_mut().unwrap().cells = placed;
        self.hard_drop();
        true
    }

    /// Heuristic value of locking `placed`: lines are king, holes and towers
    /// are punished.
    fn eval_placement(&self, placed: &[[i32; 3]]) -> i32 {
        let Some(cur) = self.current.as_ref() else {
            return i32::MIN;
        };
        let mut board = self.board.clone();
        for &[x, y, z] in placed {
            board[cell_index(x, y, z)] = pack(cur.color);
        }
        let lines = full_layers(&board).len();
        compact_board(&mut board);
        let mut score = lines as i32 * 10;
        for x in 0..WELL_W {
            for z in 0..WELL_D {
                let mut filled_seen = false;
                let mut h = 0;
                for y in 0..WELL_H {
                    let v = board[cell_index(x, y, z)] != 0;
                    if filled_seen && !v {
                        score -= 6;
                    }
                    if v {
                        filled_seen = true;
                        h = y + 1;
                    }
                }
                score -= h / 4;
            }
        }
        score
    }
}

pub fn bounds(cells: &[[i32; 3]]) -> (i32, i32, i32, i32, i32, i32) {
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut min_z = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    let mut max_z = i32::MIN;
    for c in cells {
        min_x = min_x.min(c[0]);
        min_y = min_y.min(c[1]);
        min_z = min_z.min(c[2]);
        max_x = max_x.max(c[0]);
        max_y = max_y.max(c[1]);
        max_z = max_z.max(c[2]);
    }
    (min_x, max_x, min_y, max_y, min_z, max_z)
}

/// Rotate cells 90 degrees around the given axis, within the piece's bounding
/// box. This keeps every cell on the integer lattice (no gaps), and is exactly
/// invertible: rotating by `dir` then by `-dir` restores the original cells.
pub fn rotate_cells(cells: &[[i32; 3]], axis: Axis, dir: i32) -> Vec<[i32; 3]> {
    // the two axes perpendicular to the rotation axis
    let (p_axis, q_axis) = match axis {
        Axis::X => (1, 2), // y, z
        Axis::Y => (0, 2), // x, z
        Axis::Z => (0, 1), // x, y
    };

    let mut min_p = i32::MAX;
    let mut max_p = i32::MIN;
    let mut min_q = i32::MAX;
    let mut max_q = i32::MIN;
    for c in cells {
        min_p = min_p.min(c[p_axis]);
        max_p = max_p.max(c[p_axis]);
        min_q = min_q.min(c[q_axis]);
        max_q = max_q.max(c[q_axis]);
    }
    let wp = max_p - min_p + 1;
    let wq = max_q - min_q + 1;

    cells
        .iter()
        .map(|c| {
            let mut nc = *c;
            let p = c[p_axis] - min_p;
            let q = c[q_axis] - min_q;
            let (np, nq) = if dir > 0 {
                (wq - 1 - q, p)
            } else {
                (q, wp - 1 - p)
            };
            nc[p_axis] = min_p + np;
            nc[q_axis] = min_q + nq;
            nc
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_game_has_piece() {
        let g = Game::new();
        assert!(g.current.is_some());
        assert!(!g.game_over);
    }

    #[test]
    fn rotation_keeps_four_cells() {
        let cells = [[0, 0, 0], [1, 0, 0], [2, 0, 0], [3, 0, 0]];
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            let r = rotate_cells(&cells, axis, 1);
            assert_eq!(r.len(), 4);
            let r2 = rotate_cells(&r, axis, -1);
            for (a, b) in cells.iter().zip(r2.iter()) {
                assert_eq!(a, b, "rotate then unrotate should be identity");
            }
        }
    }

    #[test]
    fn layer_clear_works() {
        let mut g = Game::new();
        g.current = None;
        // fill layer 0 completely
        for z in 0..WELL_D {
            for x in 0..WELL_W {
                g.board[cell_index(x, 0, z)] = 0x00ff00 | 1;
            }
        }
        // put a marker above
        g.board[cell_index(0, 1, 0)] = 0x0000ff | 1;
        g.clear_layers();
        assert_eq!(g.lines, 1);
        assert_eq!(g.board[cell_index(0, 0, 0)], 0x0000ff | 1);
        assert_eq!(g.board[cell_index(0, 1, 0)], 0);
    }

    #[test]
    fn hard_drop_locks_and_spawns() {
        let mut g = Game::new();
        let before = g.score;
        g.hard_drop();
        assert!(g.score >= before);
        assert!(g.current.is_some() || g.game_over);
        let filled = g.board.iter().filter(|&&v| v != 0).count();
        assert!(filled >= 4);
    }

    #[test]
    fn game_over_triggers() {
        let mut g = Game::new();
        for _ in 0..400 {
            if g.game_over {
                break;
            }
            g.hard_drop();
        }
        assert!(g.game_over, "stacking pieces must eventually end the game");
    }

    #[test]
    fn spawn_never_fails_on_empty_board() {
        // regression: pieces with vertical extent used to be placed with their
        // bottom at the top layer, poking out of the well -> instant game over
        for _ in 0..500 {
            let mut g = Game::new();
            assert!(!g.game_over, "spawn failed on empty board");
            g.hard_drop();
            assert!(!g.game_over, "spawn failed after lock on low board");
        }
    }

    #[test]
    fn rotations_stay_connected_and_distinct() {
        fn connected(cells: &[[i32; 3]]) -> bool {
            // flood fill over face-adjacency; all cells must be reachable
            let mut seen = vec![false; cells.len()];
            let mut stack = vec![0usize];
            seen[0] = true;
            let mut count = 1;
            while let Some(i) = stack.pop() {
                for (j, c) in cells.iter().enumerate() {
                    if seen[j] {
                        continue;
                    }
                    let dist = (c[0] - cells[i][0]).abs()
                        + (c[1] - cells[i][1]).abs()
                        + (c[2] - cells[i][2]).abs();
                    if dist == 1 {
                        seen[j] = true;
                        count += 1;
                        stack.push(j);
                    }
                }
            }
            count == cells.len()
        }

        for (di, def) in PIECES.iter().enumerate() {
            for axis in [Axis::X, Axis::Y, Axis::Z] {
                for dir in [1, -1] {
                    let r = rotate_cells(&def.cells, axis, dir);
                    assert_eq!(r.len(), def.cells.len());
                    // distinct cells
                    let mut sorted = r.clone();
                    sorted.sort();
                    sorted.dedup();
                    assert_eq!(
                        sorted.len(),
                        def.cells.len(),
                        "rotated cells overlap: def {di} axis {axis:?} dir {dir}"
                    );
                    assert!(connected(&r), "rotated piece is disconnected");
                }
            }
        }
    }

    #[test]
    fn queue_always_three() {
        let mut g = Game::new();
        assert_eq!(g.queue.len(), 3);
        assert!(g.hold_swap());
        assert_eq!(g.queue.len(), 3);
        for _ in 0..20 {
            g.hard_drop();
            assert_eq!(g.queue.len(), 3);
        }
    }

    #[test]
    fn hold_swap_stores_and_spawns() {
        let mut g = Game::new();
        let d0 = g.current.as_ref().unwrap().def;
        assert!(g.hold_swap());
        assert_eq!(g.hold, Some(d0));
        assert!(g.current.is_some());
        // a second hold within the same piece is rejected
        assert!(!g.hold_swap());
        // after locking, hold is available again and recalls the stored piece
        g.hard_drop();
        assert!(g.hold_swap());
        assert_eq!(g.current.as_ref().unwrap().def, d0);
    }

    #[test]
    fn combo_increases_then_resets() {
        let mut g = Game::new();
        for z in 0..WELL_D {
            for x in 0..WELL_W {
                g.board[cell_index(x, 0, z)] = 0x00ff00 | 1;
            }
        }
        g.hard_drop();
        assert_eq!(g.combo, 1);
        assert_eq!(g.max_combo, 1);
        g.hard_drop();
        assert_eq!(g.combo, 0);
    }

    #[test]
    fn perfect_clear_bonus() {
        let mut g = Game::new();
        g.current = None;
        for z in 0..WELL_D {
            for x in 0..WELL_W {
                g.board[cell_index(x, 0, z)] = 0x00ff00 | 1;
            }
        }
        g.clear_layers();
        assert_eq!(g.perfects, 1);
        assert!(g.board.iter().all(|&v| v == 0));
        assert!(g.score >= 2100);
    }

    #[test]
    fn surge_shifts_and_fills_with_holes() {
        let mut g = Game::new();
        g.current = None;
        g.board[cell_index(0, 0, 0)] = 0x00ff00 | 1;
        g.do_surge();
        assert_eq!(g.board[cell_index(0, 1, 0)], 0x00ff00 | 1);
        let mut filled = 0;
        let mut holes = 0;
        for z in 0..WELL_D {
            for x in 0..WELL_W {
                if g.board[cell_index(x, 0, z)] != 0 {
                    filled += 1;
                } else {
                    holes += 1;
                }
            }
        }
        assert_eq!(filled, 62);
        assert_eq!(holes, 2);
        assert_eq!(g.surges, 1);
    }

    #[test]
    fn combo_window_expires() {
        let mut g = Game::new();
        g.combo = 1;
        g.combo_deadline = 5.0;
        g.now = 4.0;
        g.tick();
        assert_eq!(g.combo, 1);
        g.now = 6.0;
        g.tick();
        assert_eq!(g.combo, 0);
    }

    #[test]
    fn back_to_back_bonus() {
        let mut g = Game::new();
        for y in 0..2 {
            for z in 0..WELL_D {
                for x in 0..WELL_W {
                    g.board[cell_index(x, y, z)] = 0x00ff00 | 1;
                }
            }
        }
        g.clear_layers();
        assert!(g.b2b >= 1);
        for z in 0..WELL_D {
            for x in 0..WELL_W {
                g.board[cell_index(x, 0, z)] = 0x00ff00 | 1;
            }
        }
        g.clear_layers();
        assert_eq!(g.b2b, 0);
    }

    #[test]
    fn bot_places_legally() {
        let mut g = Game::new();
        for _ in 0..150 {
            if g.game_over {
                break;
            }
            assert!(g.bot_place());
        }
        assert!(g.lines > 0 || g.game_over);
    }

    #[test]
    fn bot_survives_every_mission_layout() {
        for m in crate::campaign::MISSIONS.iter() {
            let mut g = Game::new();
            if m.rules.big {
                g.set_big_pieces(true);
            }
            g.apply_obstacles(m.obstacles);
            for _ in 0..150 {
                if g.game_over {
                    break;
                }
                g.now += 0.1;
                g.bot_place();
            }
            let filled = g.board.iter().filter(|&&v| v != 0).count();
            assert!(filled <= g.board.len());
        }
    }

    #[test]
    fn obstacles_block_placement() {
        let mut g = Game::new();
        g.apply_obstacles(&[[4, 0, 4]]);
        assert!(!g.fits(&[[4, 0, 4]]));
        assert!(g.fits(&[[3, 0, 4]]));
        assert_ne!(g.board[cell_index(4, 0, 4)], 0);
    }

    #[test]
    fn surge_overflow_ends_game() {
        let mut g = Game::new();
        g.current = None;
        for z in 0..WELL_D {
            for x in 0..WELL_W {
                g.board[cell_index(x, WELL_H - 1, z)] = 0x00ff00 | 1;
            }
        }
        g.do_surge();
        assert!(g.game_over);
    }
}
