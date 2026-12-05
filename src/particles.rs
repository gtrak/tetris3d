pub struct Particle {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub color: [f32; 3],
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
}

pub struct Particles {
    pub list: Vec<Particle>,
    seed: u32,
}

const MAX_PARTICLES: usize = 900;

impl Particles {
    pub fn new() -> Self {
        Self {
            list: Vec::with_capacity(MAX_PARTICLES),
            seed: 0x2545f491,
        }
    }

    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16777216.0
    }

    pub fn burst(&mut self, center: [f32; 3], color: [f32; 3], count: usize, speed: f32, size: f32) {
        for _ in 0..count {
            if self.list.len() >= MAX_PARTICLES {
                self.list.remove(0);
            }
            let theta = self.rand() * std::f32::consts::TAU;
            let phi = self.rand() * std::f32::consts::PI;
            let s = speed * (0.35 + self.rand() * 0.85);
            let life = 0.5 + self.rand() * 0.8;
            let px = center[0] + (self.rand() - 0.5) * 0.6;
            let py = center[1] + (self.rand() - 0.5) * 0.6;
            let pz = center[2] + (self.rand() - 0.5) * 0.6;
            let sz = size * (0.6 + self.rand() * 0.8);
            self.list.push(Particle {
                pos: [px, py, pz],
                vel: [
                    s * phi.sin() * theta.cos(),
                    s * phi.cos().abs() + speed * 0.4,
                    s * phi.sin() * theta.sin(),
                ],
                color,
                life,
                max_life: life,
                size: sz,
            });
        }
    }

    pub fn update(&mut self, dt: f64) {
        let dt = dt as f32;
        let mut i = 0;
        while i < self.list.len() {
            let p = &mut self.list[i];
            p.vel[1] -= 22.0 * dt;
            p.pos[0] += p.vel[0] * dt;
            p.pos[1] += p.vel[1] * dt;
            p.pos[2] += p.vel[2] * dt;
            let half = p.size * 0.5;
            if p.pos[1] < half {
                p.pos[1] = half;
                p.vel[1] = -p.vel[1] * 0.35;
                p.vel[0] *= 0.7;
                p.vel[2] *= 0.7;
            }
            p.life -= dt;
            if p.life <= 0.0 {
                self.list.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }
}