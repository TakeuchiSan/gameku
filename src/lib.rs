use std::cell::UnsafeCell;

const MAP_W: usize = 64;
const MAP_H: usize = 64;
const TILE_SIZE: f32 = 48.0;
const MAX_ENEMIES: usize = 48;
const MAX_PROJECTILES: usize = 96;
const MAX_POPUPS: usize = 32;
const RENDER_BUF_LEN: usize = 4096;

#[derive(Clone, Copy)]
struct Player {
    x: f32,
    y: f32,
    hp: f32,
    max_hp: f32,
    stamina: f32,
    mana: f32,
    gold: u32,
    level: u32,
    xp: u32,
    max_xp: u32,
    facing: f32,
    atk_timer: f32,
    atk_cd: f32,
    dash_timer: f32,
    dash_cd: f32,
    dash_dx: f32,
    dash_dy: f32,
    skill_timer: f32,
    skill_cd: f32,
    invuln_timer: f32,
    sword_lvl: u32,
    armor_lvl: u32,
    boots_lvl: u32,
    boss_mask: u8,
    combo: u32,
    combo_timer: f32,
}

#[derive(Clone, Copy)]
struct Enemy {
    active: bool,
    kind: u8, // 1..4 mob biasa, 10..13 bos utama
    x: f32,
    y: f32,
    home_x: f32,
    home_y: f32,
    hp: f32,
    max_hp: f32,
    radius: f32,
    angle: f32,
    ai_timer: f32,
    telegraph: f32,
    hurt_timer: f32,
    boss_idx: i8, // -1 jika mob biasa, 0..3 jika bos
}

#[derive(Clone, Copy)]
struct Projectile {
    active: bool,
    from_player: bool,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    damage: f32,
    radius: f32,
    life: f32,
}

#[derive(Clone, Copy)]
struct Popup {
    active: bool,
    x: f32,
    y: f32,
    val: f32,
    color_kind: f32,
    life: f32,
}

struct GameState {
    rng: u64,
    mode: u8, // 0=Title, 1=Playing, 2=Victory, 3=Defeated
    map: [u8; MAP_W * MAP_H],
    player: Player,
    enemies: [Enemy; MAX_ENEMIES],
    projectiles: [Projectile; MAX_PROJECTILES],
    popups: [Popup; MAX_POPUPS],
    render_buf: [f32; RENDER_BUF_LEN],
    shake_timer: f32,
    upgrade_cd: f32,
    sound_flags: u32,
}

struct GameHolder(UnsafeCell<GameState>);
unsafe impl Sync for GameHolder {}

static GAME: GameHolder = GameHolder(UnsafeCell::new(GameState::const_new()));

impl Player {
    const fn default_const() -> Self {
        Self {
            x: 32.5 * TILE_SIZE,
            y: 46.5 * TILE_SIZE,
            hp: 150.0,
            max_hp: 150.0,
            stamina: 100.0,
            mana: 100.0,
            gold: 50,
            level: 1,
            xp: 0,
            max_xp: 100,
            facing: -1.57,
            atk_timer: 0.0,
            atk_cd: 0.0,
            dash_timer: 0.0,
            dash_cd: 0.0,
            dash_dx: 0.0,
            dash_dy: -1.0,
            skill_timer: 0.0,
            skill_cd: 0.0,
            invuln_timer: 0.0,
            sword_lvl: 1,
            armor_lvl: 1,
            boots_lvl: 1,
            boss_mask: 0,
            combo: 0,
            combo_timer: 0.0,
        }
    }
}

impl Enemy {
    const fn empty() -> Self {
        Self {
            active: false,
            kind: 1,
            x: 0.0,
            y: 0.0,
            home_x: 0.0,
            home_y: 0.0,
            hp: 10.0,
            max_hp: 10.0,
            radius: 16.0,
            angle: 0.0,
            ai_timer: 0.0,
            telegraph: 0.0,
            hurt_timer: 0.0,
            boss_idx: -1,
        }
    }
}

impl Projectile {
    const fn empty() -> Self {
        Self {
            active: false,
            from_player: false,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            damage: 10.0,
            radius: 7.0,
            life: 0.0,
        }
    }
}

impl Popup {
    const fn empty() -> Self {
        Self {
            active: false,
            x: 0.0,
            y: 0.0,
            val: 0.0,
            color_kind: 0.0,
            life: 0.0,
        }
    }
}

impl GameState {
    const fn const_new() -> Self {
        Self {
            rng: 0x9E37_79B9_7F4A_7C15,
            mode: 0,
            map: [0; MAP_W * MAP_H],
            player: Player::default_const(),
            enemies: [Enemy::empty(); MAX_ENEMIES],
            projectiles: [Projectile::empty(); MAX_PROJECTILES],
            popups: [Popup::empty(); MAX_POPUPS],
            render_buf: [0.0; RENDER_BUF_LEN],
            shake_timer: 0.0,
            upgrade_cd: 0.0,
            sound_flags: 0,
        }
    }

    fn next_rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        ((x >> 40) as f32) / 16_777_216.0
    }

    fn recalc_stats(&mut self) {
        let p = &mut self.player;
        p.max_hp = 130.0 + (p.level as f32 * 20.0) + ((p.armor_lvl - 1) as f32 * 45.0);
        if p.hp > p.max_hp {
            p.hp = p.max_hp;
        }
    }

    fn sword_damage(&self) -> f32 {
        let base = 24.0 + (self.player.level as f32 * 5.0) + ((self.player.sword_lvl - 1) as f32 * 16.0);
        let relic_bonus = if (self.player.boss_mask & 1) != 0 { 1.2 } else { 1.0 };
        base * relic_bonus
    }

    fn move_speed(&self) -> f32 {
        195.0 + ((self.player.boots_lvl - 1) as f32 * 22.0)
    }

    fn upgrade_cost(&self) -> u32 {
        let total_lvl = self.player.sword_lvl + self.player.armor_lvl + self.player.boots_lvl - 3;
        40 + total_lvl * 35
    }

    fn build_world(&mut self) {
        for y in 0..MAP_H {
            for x in 0..MAP_W {
                let idx = y * MAP_W + x;
                if x <= 1 || y <= 1 || x >= MAP_W - 2 || y >= MAP_H - 2 {
                    self.map[idx] = 7;
                    continue;
                }

                // Tentukan bioma berdasarkan koordinat dunia
                let tile = if y < 16 && x >= 22 && x <= 42 {
                    5 // Astral Citadel (Utara Tengah - Bos 4)
                } else if y < 22 {
                    4 // Frozen Glacier (Utara - Bos 3)
                } else if x < 24 {
                    2 // Whispering Woods (Barat - Bos 1)
                } else if x > 40 {
                    3 // Scorched Cinderlands (Timur - Bos 2)
                } else {
                    0 // Emerald Plains
                };

                // Rintangan alam acak ringan
                let r = self.next_rand();
                self.map[idx] = if r < 0.08 { 7 } else { tile };
            }
        }

        // Bersihkan area Sanctuary Camp (32, 45)
        self.clear_circle(32, 45, 6, 0);
        self.clear_circle(32, 44, 2, 6); // Lantai penyembuhan

        // Jalan batu penghubung ke semua bioma & bos
        self.carve_path(32, 45, 32, 34);
        self.carve_path(32, 34, 12, 34); // Ke Bos 1
        self.carve_path(32, 34, 52, 34); // Ke Bos 2
        self.carve_path(32, 34, 32, 20);
        self.carve_path(32, 20, 16, 14); // Ke Bos 3
        self.carve_path(32, 20, 32, 8);  // Ke Bos 4

        // Bersihkan arena 4 Bos utama
        self.clear_circle(12, 34, 6, 2);
        self.clear_circle(52, 34, 6, 3);
        self.clear_circle(16, 14, 6, 4);
        self.clear_circle(32, 8, 7, 5);
    }

    fn clear_circle(&mut self, cx: i32, cy: i32, rad: i32, floor_tile: u8) {
        for y in (cy - rad)..=(cy + rad) {
            for x in (cx - rad)..=(cx + rad) {
                if x > 1 && y > 1 && x < (MAP_W as i32 - 2) && y < (MAP_H as i32 - 2) {
                    let dx = x - cx;
                    let dy = y - cy;
                    if dx * dx + dy * dy <= rad * rad {
                        self.map[(y as usize) * MAP_W + (x as usize)] = floor_tile;
                    }
                }
            }
        }
    }

    fn carve_path(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32) {
        while x0 != x1 || y0 != y1 {
            for oy in -1..=1 {
                for ox in -1..=1 {
                    let tx = (x0 + ox).clamp(2, MAP_W as i32 - 3) as usize;
                    let ty = (y0 + oy).clamp(2, MAP_H as i32 - 3) as usize;
                    if self.map[ty * MAP_W + tx] != 6 {
                        self.map[ty * MAP_W + tx] = 1;
                    }
                }
            }
            if x0 < x1 {
                x0 += 1;
            } else if x0 > x1 {
                x0 -= 1;
            } else if y0 < y1 {
                y0 += 1;
            } else if y0 > y1 {
                y0 -= 1;
            }
        }
    }

    fn is_walkable(&self, wx: f32, wy: f32) -> bool {
        let tx = (wx / TILE_SIZE) as i32;
        let ty = (wy / TILE_SIZE) as i32;
        if tx < 1 || ty < 1 || tx >= (MAP_W as i32 - 1) || ty >= (MAP_H as i32 - 1) {
            return false;
        }
        self.map[(ty as usize) * MAP_W + (tx as usize)] != 7
    }

    fn spawn_entities(&mut self) {
        for i in 0..MAX_ENEMIES {
            self.enemies[i] = Enemy::empty();
        }
        for i in 0..MAX_PROJECTILES {
            self.projectiles[i] = Projectile::empty();
        }
        for i in 0..MAX_POPUPS {
            self.popups[i] = Popup::empty();
        }

        // Spawn 4 Bos Utama (jika belum dikalahkan)
        let bosses: [(u8, f32, f32, f32, f32, i8); 4] = [
            (10, 12.5 * TILE_SIZE, 34.5 * TILE_SIZE, 480.0, 28.0, 0),  // Sylvan Warden
            (11, 52.5 * TILE_SIZE, 34.5 * TILE_SIZE, 820.0, 30.0, 1),  // Ignis Tyrant
            (12, 16.5 * TILE_SIZE, 14.5 * TILE_SIZE, 1250.0, 32.0, 2), // Frost Wyrm Boreas
            (13, 32.5 * TILE_SIZE, 8.5 * TILE_SIZE, 1950.0, 36.0, 3),  // Malakor Sovereign
        ];

        let mut slot = 0;
        for (kind, bx, by, bhp, rad, bidx) in bosses {
            if (self.player.boss_mask & (1 << bidx)) == 0 {
                self.enemies[slot] = Enemy {
                    active: true,
                    kind,
                    x: bx,
                    y: by,
                    home_x: bx,
                    home_y: by,
                    hp: bhp,
                    max_hp: bhp,
                    radius: rad,
                    angle: 1.57,
                    ai_timer: 1.2,
                    telegraph: 0.0,
                    hurt_timer: 0.0,
                    boss_idx: bidx,
                };
                slot += 1;
            }
        }

        // Spawn monster petualangan di berbagai bioma
        let mob_zones: [(u8, f32, f32, f32, f32); 28] = [
            (1, 22.0, 36.0, 75.0, 15.0),
            (1, 18.0, 31.0, 75.0, 15.0),
            (1, 16.0, 40.0, 75.0, 15.0),
            (2, 10.0, 28.0, 120.0, 19.0),
            (2, 8.0, 41.0, 120.0, 19.0),
            (1, 24.0, 28.0, 75.0, 15.0),
            (1, 20.0, 46.0, 75.0, 15.0),
            (3, 42.0, 36.0, 115.0, 16.0),
            (3, 46.0, 30.0, 115.0, 16.0),
            (3, 48.0, 40.0, 115.0, 16.0),
            (3, 55.0, 27.0, 130.0, 17.0),
            (3, 56.0, 42.0, 130.0, 17.0),
            (3, 44.0, 46.0, 115.0, 16.0),
            (3, 39.0, 29.0, 115.0, 16.0),
            (4, 26.0, 21.0, 165.0, 18.0),
            (4, 21.0, 18.0, 165.0, 18.0),
            (4, 12.0, 19.0, 180.0, 18.0),
            (4, 22.0, 11.0, 180.0, 18.0),
            (4, 38.0, 19.0, 165.0, 18.0),
            (4, 44.0, 15.0, 180.0, 18.0),
            (4, 27.0, 13.0, 195.0, 19.0),
            (4, 37.0, 13.0, 195.0, 19.0),
            (1, 27.0, 38.0, 70.0, 15.0),
            (3, 38.0, 38.0, 110.0, 16.0),
            (2, 14.0, 24.0, 130.0, 19.0),
            (3, 50.0, 23.0, 135.0, 17.0),
            (4, 32.0, 16.0, 200.0, 19.0),
            (4, 18.0, 8.0, 190.0, 18.0),
        ];

        for (kind, tx, ty, hp, rad) in mob_zones {
            if slot >= MAX_ENEMIES {
                break;
            }
            let wx = tx * TILE_SIZE;
            let wy = ty * TILE_SIZE;
            if self.is_walkable(wx, wy) {
                self.enemies[slot] = Enemy {
                    active: true,
                    kind,
                    x: wx,
                    y: wy,
                    home_x: wx,
                    home_y: wy,
                    hp,
                    max_hp: hp,
                    radius: rad,
                    angle: 0.0,
                    ai_timer: self.next_rand() * 1.5,
                    telegraph: 0.0,
                    hurt_timer: 0.0,
                    boss_idx: -1,
                };
                slot += 1;
            }
        }
    }

    fn spawn_projectile(&mut self, from_player: bool, x: f32, y: f32, angle: f32, speed: f32, damage: f32, radius: f32, life: f32) {
        for i in 0..MAX_PROJECTILES {
            if !self.projectiles[i].active {
                self.projectiles[i] = Projectile {
                    active: true,
                    from_player,
                    x,
                    y,
                    vx: angle.cos() * speed,
                    vy: angle.sin() * speed,
                    damage,
                    radius,
                    life,
                };
                break;
            }
        }
    }

    fn spawn_popup(&mut self, x: f32, y: f32, val: f32, color_kind: f32) {
        for i in 0..MAX_POPUPS {
            if !self.popups[i].active {
                self.popups[i] = Popup {
                    active: true,
                    x,
                    y,
                    val,
                    color_kind,
                    life: 0.85,
                };
                break;
            }
        }
    }

    fn damage_player(&mut self, dmg: f32) {
        if self.player.invuln_timer > 0.0 || self.mode != 1 {
            return;
        }
        // Relic dari Bos 4 (Astral Shield) mengurangi damage 20%
        let reduced = if (self.player.boss_mask & 8) != 0 { dmg * 0.8 } else { dmg };
        self.player.hp -= reduced;
        self.player.invuln_timer = 0.55;
        self.shake_timer = 0.22;
        self.sound_flags |= 2;
        self.spawn_popup(self.player.x, self.player.y - 22.0, reduced, 2.0);

        if self.player.hp <= 0.0 {
            self.player.hp = 0.0;
            self.mode = 3;
        }
    }

    fn reward_kill(&mut self, idx: usize) {
        let e = self.enemies[idx];
        self.enemies[idx].active = false;

        let (xp_gain, gold_gain) = match e.kind {
            1 => (28, 16),
            2 => (45, 26),
            3 => (50, 30),
            4 => (75, 42),
            10 => (220, 140),
            11 => (340, 210),
            12 => (480, 300),
            13 => (800, 500),
            _ => (25, 15),
        };

        self.player.xp += xp_gain;
        self.player.gold += gold_gain;
        self.spawn_popup(e.x, e.y - 16.0, gold_gain as f32, 1.0);

        while self.player.xp >= self.player.max_xp {
            self.player.xp -= self.player.max_xp;
            self.player.level += 1;
            self.player.max_xp = (self.player.max_xp as f32 * 1.28) as u32;
            self.recalc_stats();
            self.player.hp = self.player.max_hp;
            self.player.mana = 100.0;
            self.sound_flags |= 32;
        }

        if e.boss_idx >= 0 {
            self.player.boss_mask |= 1 << e.boss_idx;
            self.shake_timer = 0.45;
            self.sound_flags |= 16;
            self.player.hp = (self.player.hp + self.player.max_hp * 0.4).min(self.player.max_hp);
            if self.player.boss_mask == 0b1111 {
                self.mode = 2; // Semua 4 bos dikalahkan!
            }
        }
    }

    fn step(&mut self, dt: f32, move_x: f32, move_y: f32, btn_atk: bool, btn_dash: bool, btn_skill: bool, btn_upgrade: bool) {
        self.sound_flags = 0;
        let dt = dt.clamp(0.001, 0.05);

        if self.mode != 1 {
            if btn_atk && (self.mode == 2 || self.mode == 3) {
                // Respawn di Sanctuary dengan tetap menyimpan gold, level, dan progres bos
                self.player.x = 32.5 * TILE_SIZE;
                self.player.y = 46.5 * TILE_SIZE;
                self.recalc_stats();
                self.player.hp = self.player.max_hp;
                self.player.stamina = 100.0;
                self.player.mana = 100.0;
                self.mode = 1;
                self.spawn_entities();
            }
            self.pack_render_buffer();
            return;
        }

        // Update timers
        self.player.atk_timer = (self.player.atk_timer - dt).max(0.0);
        self.player.atk_cd = (self.player.atk_cd - dt).max(0.0);
        self.player.dash_timer = (self.player.dash_timer - dt).max(0.0);
        self.player.dash_cd = (self.player.dash_cd - dt).max(0.0);
        self.player.skill_timer = (self.player.skill_timer - dt).max(0.0);
        self.player.skill_cd = (self.player.skill_cd - dt).max(0.0);
        self.player.invuln_timer = (self.player.invuln_timer - dt).max(0.0);
        self.shake_timer = (self.shake_timer - dt).max(0.0);
        self.upgrade_cd = (self.upgrade_cd - dt).max(0.0);

        if self.player.combo_timer > 0.0 {
            self.player.combo_timer -= dt;
            if self.player.combo_timer <= 0.0 {
                self.player.combo = 0;
            }
        }

        self.player.stamina = (self.player.stamina + 26.0 * dt).min(100.0);
        self.player.mana = (self.player.mana + 11.0 * dt).min(100.0);

        // Input gerakan & dash
        let mag = (move_x * move_x + move_y * move_y).sqrt();
        let (nx_in, ny_in) = if mag > 0.05 {
            let clamped = mag.min(1.0);
            (move_x / mag * clamped, move_y / mag * clamped)
        } else {
            (0.0, 0.0)
        };

        if mag > 0.12 && self.player.dash_timer <= 0.0 {
            self.player.facing = ny_in.atan2(nx_in);
            self.player.dash_dx = nx_in / mag;
            self.player.dash_dy = ny_in / mag;
        }

        if btn_dash && self.player.dash_cd <= 0.0 && self.player.stamina >= 30.0 {
            self.player.stamina -= 30.0;
            self.player.dash_timer = 0.18;
            self.player.dash_cd = 0.55;
            self.player.invuln_timer = 0.25;
            self.sound_flags |= 4;
        }

        let (vx, vy) = if self.player.dash_timer > 0.0 {
            let dash_spd = self.move_speed() * 2.85;
            (self.player.dash_dx * dash_spd, self.player.dash_dy * dash_spd)
        } else {
            let spd = self.move_speed();
            (nx_in * spd, ny_in * spd)
        };

        let next_x = self.player.x + vx * dt;
        let next_y = self.player.y + vy * dt;
        if self.is_walkable(next_x, self.player.y) {
            self.player.x = next_x;
        }
        if self.is_walkable(self.player.x, next_y) {
            self.player.y = next_y;
        }

        // Cek Sanctuary Healing & Blacksmith Upgrade
        let camp_dx = self.player.x - 32.5 * TILE_SIZE;
        let camp_dy = self.player.y - 44.5 * TILE_SIZE;
        let near_camp = (camp_dx * camp_dx + camp_dy * camp_dy) < (150.0 * 150.0);
        if near_camp {
            self.player.hp = (self.player.hp + 45.0 * dt).min(self.player.max_hp);
            self.player.mana = (self.player.mana + 35.0 * dt).min(100.0);
            let cost = self.upgrade_cost();
            if btn_upgrade && self.upgrade_cd <= 0.0 && self.player.gold >= cost {
                self.player.gold -= cost;
                self.upgrade_cd = 0.35;
                // Rotasi peningkatan: Sword -> Armor -> Boots
                if self.player.sword_lvl <= self.player.armor_lvl && self.player.sword_lvl <= self.player.boots_lvl {
                    self.player.sword_lvl += 1;
                } else if self.player.armor_lvl <= self.player.boots_lvl {
                    self.player.armor_lvl += 1;
                } else {
                    self.player.boots_lvl += 1;
                }
                self.recalc_stats();
                self.player.hp = self.player.max_hp;
                self.sound_flags |= 32;
            }
        }

        // Serangan Pedang (Slash)
        if btn_atk && self.player.atk_cd <= 0.0 {
            self.player.atk_timer = 0.20;
            self.player.atk_cd = 0.30;
            self.sound_flags |= 1;

            let reach = 86.0;
            let base_dmg = self.sword_damage();
            let has_lifesteal = (self.player.boss_mask & 2) != 0;

            for i in 0..MAX_ENEMIES {
                if !self.enemies[i].active {
                    continue;
                }
                let dx = self.enemies[i].x - self.player.x;
                let dy = self.enemies[i].y - self.player.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= reach + self.enemies[i].radius {
                    let ang = dy.atan2(dx);
                    let mut diff = ang - self.player.facing;
                    while diff > std::f32::consts::PI {
                        diff -= std::f32::consts::TAU;
                    }
                    while diff < -std::f32::consts::PI {
                        diff += std::f32::consts::TAU;
                    }
                    if diff.abs() <= 1.35 || dist < 36.0 {
                        self.player.combo += 1;
                        self.player.combo_timer = 2.6;
                        let combo_mult = 1.0 + (self.player.combo.min(10) as f32 * 0.05);
                        let dmg = base_dmg * combo_mult;

                        self.enemies[i].hp -= dmg;
                        self.enemies[i].hurt_timer = 0.14;
                        self.player.mana = (self.player.mana + 9.0).min(100.0);
                        if has_lifesteal {
                            self.player.hp = (self.player.hp + dmg * 0.08).min(self.player.max_hp);
                        }
                        self.sound_flags |= 2;
                        self.spawn_popup(self.enemies[i].x, self.enemies[i].y - 18.0, dmg, 0.0);

                        // Knockback ringan untuk mob biasa
                        if self.enemies[i].boss_idx < 0 && dist > 1.0 {
                            let kx = self.enemies[i].x + (dx / dist) * 18.0;
                            let ky = self.enemies[i].y + (dy / dist) * 18.0;
                            if self.is_walkable(kx, ky) {
                                self.enemies[i].x = kx;
                                self.enemies[i].y = ky;
                            }
                        }

                        if self.enemies[i].hp <= 0.0 {
                            self.reward_kill(i);
                        }
                    }
                }
            }
        }

        // Skill Aether Nova (Area + Hapus Proyektil Musuh)
        if btn_skill && self.player.skill_cd <= 0.0 && self.player.mana >= 40.0 {
            self.player.mana -= 40.0;
            self.player.skill_timer = 0.35;
            self.player.skill_cd = 1.2;
            self.shake_timer = 0.25;
            self.sound_flags |= 8;

            let nova_rad = 155.0;
            let nova_dmg = self.sword_damage() * 1.85;

            for p in 0..MAX_PROJECTILES {
                if self.projectiles[p].active && !self.projectiles[p].from_player {
                    let dx = self.projectiles[p].x - self.player.x;
                    let dy = self.projectiles[p].y - self.player.y;
                    if dx * dx + dy * dy <= nova_rad * nova_rad {
                        self.projectiles[p].active = false;
                    }
                }
            }

            for i in 0..MAX_ENEMIES {
                if !self.enemies[i].active {
                    continue;
                }
                let dx = self.enemies[i].x - self.player.x;
                let dy = self.enemies[i].y - self.player.y;
                if dx * dx + dy * dy <= (nova_rad + self.enemies[i].radius).powi(2) {
                    self.enemies[i].hp -= nova_dmg;
                    self.enemies[i].hurt_timer = 0.18;
                    self.spawn_popup(self.enemies[i].x, self.enemies[i].y - 20.0, nova_dmg, 3.0);
                    if self.enemies[i].hp <= 0.0 {
                        self.reward_kill(i);
                    }
                }
            }
        }

        // Update AI Musuh & 4 Bos Utama
        for i in 0..MAX_ENEMIES {
            if !self.enemies[i].active {
                continue;
            }
            self.enemies[i].hurt_timer = (self.enemies[i].hurt_timer - dt).max(0.0);

            let dx = self.player.x - self.enemies[i].x;
            let dy = self.player.y - self.enemies[i].y;
            let dist = (dx * dx + dy * dy).sqrt();
            let aggro_range = if self.enemies[i].boss_idx >= 0 { 390.0 } else { 270.0 };

            if dist < aggro_range {
                self.enemies[i].angle = dy.atan2(dx);
                let enraged = self.enemies[i].boss_idx >= 0 && self.enemies[i].hp < self.enemies[i].max_hp * 0.5;
                let spd = match self.enemies[i].kind {
                    1 => 105.0,
                    2 => 68.0,
                    3 => 120.0,
                    4 => 112.0,
                    10 => if enraged { 115.0 } else { 85.0 },
                    11 => if enraged { 130.0 } else { 95.0 },
                    12 => if enraged { 125.0 } else { 90.0 },
                    13 => if enraged { 145.0 } else { 105.0 },
                    _ => 90.0,
                };

                // Gerak mendekati pemain jika belum terlalu dekat
                let stop_dist = self.enemies[i].radius + 24.0;
                if dist > stop_dist && self.enemies[i].telegraph <= 0.0 {
                    let mx = self.enemies[i].x + (dx / dist) * spd * dt;
                    let my = self.enemies[i].y + (dy / dist) * spd * dt;
                    if self.is_walkable(mx, self.enemies[i].y) {
                        self.enemies[i].x = mx;
                    }
                    if self.is_walkable(self.enemies[i].x, my) {
                        self.enemies[i].y = my;
                    }
                }

                // Serangan jarak dekat saat bersentuhan
                if dist <= self.enemies[i].radius + 20.0 {
                    let touch_dmg = if self.enemies[i].boss_idx >= 0 { 22.0 } else { 12.0 };
                    self.damage_player(touch_dmg);
                }

                // Pola serangan khusus Bos & Mob Ranged
                self.enemies[i].ai_timer -= dt;
                if self.enemies[i].boss_idx >= 0 {
                    if self.enemies[i].ai_timer <= 0.65 && self.enemies[i].ai_timer > 0.0 {
                        self.enemies[i].telegraph = (0.65 - self.enemies[i].ai_timer) / 0.65;
                    } else {
                        self.enemies[i].telegraph = 0.0;
                    }

                    if self.enemies[i].ai_timer <= 0.0 {
                        let ex = self.enemies[i].x;
                        let ey = self.enemies[i].y;
                        let base_ang = self.enemies[i].angle;
                        let bkind = self.enemies[i].kind;
                        self.enemies[i].ai_timer = if enraged { 1.45 } else { 2.05 };
                        self.enemies[i].telegraph = 0.0;

                        match bkind {
                            10 => {
                                // Sylvan Warden: 5 Thorn Fan Volley
                                for k in -2..=2 {
                                    let a = base_ang + (k as f32) * 0.24;
                                    self.spawn_projectile(false, ex, ey, a, 240.0, 18.0, 8.0, 2.2);
                                }
                            }
                            11 => {
                                // Ignis Tyrant: 8-way Magma Nova
                                for k in 0..8 {
                                    let a = base_ang + (k as f32) * (std::f32::consts::TAU / 8.0);
                                    self.spawn_projectile(false, ex, ey, a, 255.0, 22.0, 9.0, 2.0);
                                }
                            }
                            12 => {
                                // Frost Wyrm Boreas: Spiral 10 Ice Shards
                                for k in 0..10 {
                                    let a = base_ang + (k as f32) * (std::f32::consts::TAU / 10.0);
                                    self.spawn_projectile(false, ex, ey, a, 275.0, 25.0, 8.0, 2.2);
                                }
                            }
                            _ => {
                                // Malakor Sovereign: 12 Astral Orbs + Aimed Lance
                                for k in 0..12 {
                                    let a = base_ang + (k as f32) * (std::f32::consts::TAU / 12.0);
                                    self.spawn_projectile(false, ex, ey, a, 290.0, 28.0, 9.0, 2.3);
                                }
                                self.spawn_projectile(false, ex, ey, base_ang, 360.0, 32.0, 11.0, 2.0);
                            }
                        }
                    }
                } else if (self.enemies[i].kind == 3 || self.enemies[i].kind == 4) && self.enemies[i].ai_timer <= 0.0 {
                    self.enemies[i].ai_timer = 2.6;
                    self.spawn_projectile(
                        false,
                        self.enemies[i].x,
                        self.enemies[i].y,
                        self.enemies[i].angle,
                        215.0,
                        13.0,
                        7.0,
                        1.8,
                    );
                }
            } else if self.enemies[i].boss_idx >= 0 {
                // Bos pulih perlahan jika pemain kabur keluar arena
                self.enemies[i].hp = (self.enemies[i].hp + 15.0 * dt).min(self.enemies[i].max_hp);
                self.enemies[i].telegraph = 0.0;
            }
        }

        // Update Proyektil
        for p in 0..MAX_PROJECTILES {
            if !self.projectiles[p].active {
                continue;
            }
            self.projectiles[p].life -= dt;
            self.projectiles[p].x += self.projectiles[p].vx * dt;
            self.projectiles[p].y += self.projectiles[p].vy * dt;

            if self.projectiles[p].life <= 0.0 || !self.is_walkable(self.projectiles[p].x, self.projectiles[p].y) {
                self.projectiles[p].active = false;
                continue;
            }

            if !self.projectiles[p].from_player {
                let dx = self.projectiles[p].x - self.player.x;
                let dy = self.projectiles[p].y - self.player.y;
                let hit_r = self.projectiles[p].radius + 14.0;
                if dx * dx + dy * dy <= hit_r * hit_r {
                    let dmg = self.projectiles[p].damage;
                    self.projectiles[p].active = false;
                    self.damage_player(dmg);
                }
            }
        }

        // Update Floating Damage/Gold Popups
        for i in 0..MAX_POPUPS {
            if self.popups[i].active {
                self.popups[i].life -= dt;
                self.popups[i].y -= 34.0 * dt;
                if self.popups[i].life <= 0.0 {
                    self.popups[i].active = false;
                }
            }
        }

        self.pack_render_buffer();
    }

    fn pack_render_buffer(&mut self) {
        let p = self.player;
        self.render_buf[0] = p.x;
        self.render_buf[1] = p.y;
        self.render_buf[2] = p.hp;
        self.render_buf[3] = p.max_hp;
        self.render_buf[4] = p.stamina;
        self.render_buf[5] = p.mana;
        self.render_buf[6] = p.gold as f32;
        self.render_buf[7] = p.level as f32;
        self.render_buf[8] = p.xp as f32;
        self.render_buf[9] = p.max_xp as f32;
        self.render_buf[10] = p.facing;
        self.render_buf[11] = p.atk_timer;
        self.render_buf[12] = p.dash_timer;
        self.render_buf[13] = p.skill_timer;
        self.render_buf[14] = p.sword_lvl as f32;
        self.render_buf[15] = p.armor_lvl as f32;
        self.render_buf[16] = p.boots_lvl as f32;
        self.render_buf[17] = p.boss_mask as f32;

        // Cari bos aktif yang dekat dengan pemain
        let mut active_boss_id = -1.0;
        let mut active_boss_hp = 0.0;
        let mut active_boss_max = 1.0;
        let mut active_boss_tele = 0.0;

        for e in &self.enemies {
            if e.active && e.boss_idx >= 0 {
                let dx = e.x - p.x;
                let dy = e.y - p.y;
                if dx * dx + dy * dy < 420.0 * 420.0 {
                    active_boss_id = e.boss_idx as f32;
                    active_boss_hp = e.hp;
                    active_boss_max = e.max_hp;
                    active_boss_tele = e.telegraph;
                    break;
                }
            }
        }

        self.render_buf[18] = active_boss_id;
        self.render_buf[19] = active_boss_hp;
        self.render_buf[20] = active_boss_max;
        self.render_buf[21] = active_boss_tele;
        self.render_buf[22] = p.combo as f32;
        self.render_buf[23] = self.mode as f32;
        self.render_buf[24] = self.shake_timer;

        let tx = ((p.x / TILE_SIZE) as usize).min(MAP_W - 1);
        let ty = ((p.y / TILE_SIZE) as usize).min(MAP_H - 1);
        self.render_buf[25] = self.map[ty * MAP_W + tx] as f32;

        let camp_dx = p.x - 32.5 * TILE_SIZE;
        let camp_dy = p.y - 44.5 * TILE_SIZE;
        self.render_buf[26] = if (camp_dx * camp_dx + camp_dy * camp_dy) < 150.0 * 150.0 { 1.0 } else { 0.0 };
        self.render_buf[28] = self.upgrade_cost() as f32;
        self.render_buf[29] = self.sound_flags as f32;

        let mut count = 0usize;
        let mut write_ent = |kind: f32, x: f32, y: f32, hp: f32, max_hp: f32, rad: f32, ang: f32, flags: f32| {
            let base = 32 + count * 8;
            if base + 7 < RENDER_BUF_LEN {
                self.render_buf[base] = kind;
                self.render_buf[base + 1] = x;
                self.render_buf[base + 2] = y;
                self.render_buf[base + 3] = hp;
                self.render_buf[base + 4] = max_hp;
                self.render_buf[base + 5] = rad;
                self.render_buf[base + 6] = ang;
                self.render_buf[base + 7] = flags;
                count += 1;
            }
        };

        for e in &self.enemies {
            if e.active {
                let mut fl = 0.0;
                if e.hurt_timer > 0.0 {
                    fl = 1.0;
                } else if e.telegraph > 0.0 {
                    fl = 2.0;
                } else if e.boss_idx >= 0 && e.hp < e.max_hp * 0.5 {
                    fl = 3.0;
                }
                write_ent(e.kind as f32, e.x, e.y, e.hp, e.max_hp, e.radius, e.angle, fl);
            }
        }

        for proj in &self.projectiles {
            if proj.active {
                write_ent(20.0, proj.x, proj.y, proj.damage, 1.0, proj.radius, 0.0, 0.0);
            }
        }

        for pop in &self.popups {
            if pop.active {
                write_ent(30.0, pop.x, pop.y, pop.val, pop.life, pop.color_kind, 0.0, 0.0);
            }
        }

        self.render_buf[27] = count as f32;
    }
}

#[no_mangle]
pub extern "C" fn init_game() {
    let g = unsafe { &mut *GAME.0.get() };
    g.build_world();
    g.spawn_entities();
    g.pack_render_buffer();
}

#[no_mangle]
pub extern "C" fn start_new_game() {
    let g = unsafe { &mut *GAME.0.get() };
    g.player = Player::default_const();
    g.mode = 1;
    g.build_world();
    g.spawn_entities();
    g.pack_render_buffer();
}

#[no_mangle]
pub extern "C" fn update_game(
    dt: f32,
    move_x: f32,
    move_y: f32,
    btn_atk: i32,
    btn_dash: i32,
    btn_skill: i32,
    btn_upgrade: i32,
) {
    let g = unsafe { &mut *GAME.0.get() };
    if g.mode == 0 && btn_atk != 0 {
        g.mode = 1;
    }
    g.step(
        dt,
        move_x,
        move_y,
        btn_atk != 0,
        btn_dash != 0,
        btn_skill != 0,
        btn_upgrade != 0,
    );
}

#[no_mangle]
pub extern "C" fn get_render_ptr() -> *const f32 {
    let g = unsafe { &*GAME.0.get() };
    g.render_buf.as_ptr()
}

#[no_mangle]
pub extern "C" fn get_map_ptr() -> *const u8 {
    let g = unsafe { &*GAME.0.get() };
    g.map.as_ptr()
}

#[no_mangle]
pub extern "C" fn get_save_packed() -> u64 {
    let g = unsafe { &*GAME.0.get() };
    let p = g.player;
    let gold = (p.gold.min(65535)) as u64;
    let lvl = (p.level.min(255)) as u64;
    let sw = (p.sword_lvl.min(255)) as u64;
    let ar = (p.armor_lvl.min(255)) as u64;
    let bo = (p.boots_lvl.min(255)) as u64;
    let bm = p.boss_mask as u64;
    let magic = 0xA7u64;
    gold | (lvl << 16) | (sw << 24) | (ar << 32) | (bo << 40) | (bm << 48) | (magic << 56)
}

#[no_mangle]
pub extern "C" fn load_save_packed(packed: u64) {
    if ((packed >> 56) & 0xFF) != 0xA7 {
        return;
    }
    let g = unsafe { &mut *GAME.0.get() };
    g.player.gold = (packed & 0xFFFF) as u32;
    g.player.level = ((packed >> 16) & 0xFF).max(1) as u32;
    g.player.sword_lvl = ((packed >> 24) & 0xFF).max(1) as u32;
    g.player.armor_lvl = ((packed >> 32) & 0xFF).max(1) as u32;
    g.player.boots_lvl = ((packed >> 40) & 0xFF).max(1) as u32;
    g.player.boss_mask = ((packed >> 48) & 0x0F) as u8;
    g.recalc_stats();
    g.player.hp = g.player.max_hp;
    g.spawn_entities();
    g.pack_render_buffer();
}
