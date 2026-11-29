#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use macroquad::prelude::*;
use std::cell::Cell;
use std::f32::consts::PI;
use std::fs;
use std::path::PathBuf;

// Меняй название игры здесь
const GAME_TITLE: &str = "PARKOUR CHAOS";

const HALF: Vec3 = Vec3::new(0.3, 0.9, 0.3); // половина размера игрока
const GRAVITY: f32 = 22.0;
const JUMP_V: f32 = 8.5;
const EPS: f32 = 0.002;
const START: Vec3 = Vec3::new(0.0, 1.0, 0.0);

// размер экрана меню
const W: f32 = 1280.0;
const H: f32 = 720.0;

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}
fn shade(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}
fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

// ============================ ШРИФТ / UI ============================

struct Ui {
    font: Option<Font>,
}

impl Ui {
    fn text(&self, s: &str, x: f32, y: f32, size: u16, color: Color) {
        draw_text_ex(
            s,
            x,
            y,
            TextParams { font: self.font.as_ref(), font_size: size, color, ..Default::default() },
        );
    }
    fn width(&self, s: &str, size: u16) -> f32 {
        measure_text(s, self.font.as_ref(), size, 1.0).width
    }
    fn center(&self, s: &str, cx: f32, y: f32, size: u16, color: Color) {
        let w = self.width(s, size);
        self.text(s, cx - w / 2.0, y, size, color);
    }
    fn shadow(&self, s: &str, x: f32, y: f32, size: u16, color: Color) {
        self.text(s, x + 2.0, y + 2.0, size, Color::new(0.0, 0.0, 0.0, 0.7));
        self.text(s, x, y, size, color);
    }
    fn shadow_center(&self, s: &str, cx: f32, y: f32, size: u16, color: Color) {
        let w = self.width(s, size);
        self.shadow(s, cx - w / 2.0, y, size, color);
    }
}

fn vmouse() -> Vec2 {
    let (mx, my) = mouse_position();
    vec2(mx / screen_width() * W, my / screen_height() * H)
}

/// Навигация по кнопкам: мышь + стрелки Вверх/Вниз + Enter/Space
struct Nav {
    focus: usize,
    count: usize,
    prev: usize,
    last_m: Vec2,
    moved: bool,
}

impl Nav {
    fn new() -> Self {
        Nav { focus: 0, count: 0, prev: 0, last_m: Vec2::ZERO, moved: false }
    }
    fn begin(&mut self) {
        self.prev = self.count;
        self.count = 0;
        if self.prev > 0 {
            if self.focus >= self.prev {
                self.focus = 0;
            }
            if is_key_pressed(KeyCode::Down) {
                self.focus = (self.focus + 1) % self.prev;
            }
            if is_key_pressed(KeyCode::Up) {
                self.focus = (self.focus + self.prev - 1) % self.prev;
            }
        }
        let m = vmouse();
        self.moved = (m - self.last_m).length() > 0.5;
        self.last_m = m;
    }
    fn reset(&mut self) {
        self.focus = 0;
        self.prev = 0;
        self.count = 0;
    }
}

fn button(ui: &Ui, nav: &mut Nav, x: f32, y: f32, w: f32, h: f32, label: &str, enabled: bool) -> bool {
    let id = nav.count;
    nav.count += 1;
    let m = vmouse();
    let over = m.x >= x && m.x <= x + w && m.y >= y && m.y <= y + h;
    if over && nav.moved {
        nav.focus = id;
    }
    let focused = nav.focus == id;
    let pulse = ((get_time() as f32) * 6.0).sin() * 0.5 + 0.5;
    draw_rectangle(x + 4.0, y + 5.0, w, h, Color::new(0.0, 0.0, 0.0, 0.45));
    if focused && enabled {
        draw_rectangle(x - 6.0, y - 6.0, w + 12.0, h + 12.0, Color::new(1.0, 0.8, 0.2, 0.18 + 0.22 * pulse));
    }
    let base = if !enabled {
        rgb(45, 48, 62)
    } else if focused {
        rgb(255, 200, 60)
    } else {
        rgb(55, 66, 120)
    };
    draw_rectangle(x, y, w, h, base);
    if focused && enabled {
        draw_rectangle(x, y, 8.0, h, WHITE);
        let ax = x - 24.0 - pulse * 4.0;
        draw_triangle(vec2(ax, y + h / 2.0 - 11.0), vec2(ax, y + h / 2.0 + 11.0), vec2(x - 6.0, y + h / 2.0), YELLOW);
    }
    draw_rectangle_lines(x, y, w, h, 3.0, if focused && enabled { WHITE } else { rgb(120, 135, 210) });
    let size = (h * 0.46) as u16;
    let tc = if !enabled {
        GRAY
    } else if focused {
        BLACK
    } else {
        WHITE
    };
    ui.center(label, x + w / 2.0, y + h / 2.0 + size as f32 * 0.33, size, tc);
    enabled
        && ((over && is_mouse_button_pressed(MouseButton::Left))
            || (focused && (is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space))))
}

// ============================ ПРЕДМЕТЫ ============================

#[derive(Clone, Copy)]
struct Item {
    name: &'static str,
    rarity: u8, // 0 обычный, 1 редкий, 2 эпический, 3 легендарный
    c1: Color,
    c2: Color,
    len: f32,
    wid: f32,
    style: u8,
    price: u32,
}

fn gl(name: &'static str, rarity: u8, c1: Color, c2: Color, style: u8) -> Item {
    Item { name, rarity, c1, c2, len: 0.0, wid: 0.0, style, price: 0 }
}
fn kn(name: &'static str, rarity: u8, c1: Color, c2: Color, len: f32, wid: f32, style: u8) -> Item {
    Item { name, rarity, c1, c2, len, wid, style, price: 0 }
}
fn ou(name: &'static str, rarity: u8, c1: Color, c2: Color, style: u8, price: u32) -> Item {
    Item { name, rarity, c1, c2, len: 0.0, wid: 0.0, style, price }
}

const SLOT_NAMES: [&str; 6] = ["ОБРАЗ", "ГОЛОВА", "ТОРС", "ШТАНЫ", "ОБУВЬ", "СПИНА"];

struct CaseDef {
    name: &'static str,
    kind: usize, // 0 перчатки, 1 ножи
    price: u32,
    w: [f32; 4],
    color: Color,
}

struct Catalog {
    gloves: Vec<Item>,
    knives: Vec<Item>,
    outfits: Vec<Vec<Item>>,
    cases: Vec<CaseDef>,
}

impl Catalog {
    fn new() -> Self {
        let gloves = vec![
            gl("Обычные", 0, rgb(150, 150, 155), rgb(80, 80, 85), 0),
            gl("Рабочие", 0, rgb(220, 150, 40), rgb(90, 90, 90), 1),
            gl("Садовые", 0, rgb(80, 160, 70), rgb(120, 90, 50), 0),
            gl("Зимние", 0, rgb(80, 110, 200), rgb(240, 240, 240), 5),
            gl("Резиновые", 0, rgb(240, 220, 60), rgb(200, 180, 40), 0),
            gl("Боксёрские", 1, rgb(210, 40, 40), rgb(250, 250, 250), 6),
            gl("Неон-лайм", 1, rgb(150, 255, 40), rgb(30, 30, 30), 1),
            gl("Кожаные", 1, rgb(100, 60, 35), rgb(40, 25, 15), 0),
            gl("Камуфляж", 1, rgb(90, 110, 70), rgb(40, 55, 30), 2),
            gl("Гонщика", 1, rgb(25, 25, 30), rgb(220, 40, 40), 1),
            gl("Огненные", 2, rgb(255, 110, 20), rgb(255, 220, 60), 3),
            gl("Ледяные", 2, rgb(110, 230, 255), rgb(255, 255, 255), 3),
            gl("Токсичные", 2, rgb(80, 230, 90), rgb(30, 80, 30), 3),
            gl("Золотые", 3, rgb(255, 200, 50), rgb(255, 245, 170), 4),
            gl("Тёмная материя", 3, rgb(40, 10, 70), rgb(200, 60, 255), 3),
        ];
        let knives = vec![
            kn("Обычный нож", 0, rgb(190, 195, 200), rgb(60, 60, 65), 0.45, 0.06, 0),
            kn("Кухонный", 0, rgb(210, 215, 220), rgb(110, 70, 40), 0.50, 0.08, 1),
            kn("Охотничий", 0, rgb(170, 175, 180), rgb(90, 60, 35), 0.50, 0.07, 0),
            kn("Складной", 0, rgb(200, 200, 205), rgb(200, 60, 50), 0.40, 0.07, 4),
            kn("Перочинный", 0, rgb(205, 205, 210), rgb(220, 40, 40), 0.36, 0.06, 4),
            kn("Тактический", 1, rgb(60, 65, 70), rgb(30, 30, 30), 0.50, 0.07, 0),
            kn("Мачете", 1, rgb(180, 190, 170), rgb(70, 50, 30), 0.80, 0.11, 2),
            kn("Шеф-нож", 1, rgb(230, 235, 240), rgb(30, 30, 35), 0.62, 0.10, 1),
            kn("Керамбит", 1, rgb(110, 115, 125), rgb(30, 30, 40), 0.40, 0.09, 3),
            kn("Дамасская сталь", 1, rgb(150, 160, 175), rgb(60, 40, 30), 0.55, 0.08, 0),
            kn("Кислотный", 2, rgb(120, 255, 60), rgb(40, 60, 30), 0.52, 0.07, 5),
            kn("Лазерный", 2, rgb(60, 230, 255), rgb(30, 30, 60), 0.55, 0.05, 5),
            kn("Вулканический", 2, rgb(255, 90, 30), rgb(50, 20, 20), 0.55, 0.08, 0),
            kn("Золотой клинок", 3, rgb(255, 200, 50), rgb(120, 40, 40), 0.60, 0.08, 0),
            kn("Космический", 3, rgb(200, 90, 255), rgb(20, 20, 50), 0.65, 0.09, 3),
        ];
        let outfits = vec![
            vec![
                ou("Человек", 0, rgb(236, 190, 155), rgb(30, 30, 40), 0, 0),
                ou("Загорелый", 0, rgb(190, 135, 95), rgb(30, 30, 40), 0, 150),
                ou("Тёмная кожа", 0, rgb(120, 80, 55), rgb(30, 30, 40), 0, 150),
                ou("Зомби", 1, rgb(130, 175, 115), rgb(200, 40, 40), 2, 400),
                ou("Робот", 2, rgb(170, 180, 195), rgb(255, 60, 60), 1, 900),
                ou("Пришелец", 2, rgb(140, 225, 130), rgb(10, 10, 10), 3, 900),
                ou("Золотой", 3, rgb(255, 205, 70), rgb(120, 80, 10), 0, 2000),
            ],
            vec![
                ou("Без шапки", 0, rgb(0, 0, 0), rgb(0, 0, 0), 0, 0),
                ou("Кепка", 0, rgb(210, 50, 50), rgb(150, 30, 30), 1, 100),
                ou("Ведро", 0, rgb(170, 175, 185), rgb(120, 125, 135), 8, 120),
                ou("Ковбойская", 1, rgb(140, 90, 50), rgb(60, 40, 25), 2, 250),
                ou("Цилиндр", 1, rgb(25, 25, 30), rgb(200, 40, 40), 3, 250),
                ou("Шлем", 1, rgb(130, 135, 145), rgb(70, 75, 85), 4, 300),
                ou("Утка на голове", 2, rgb(255, 220, 40), rgb(255, 150, 20), 7, 700),
                ou("Унитаз-шапка", 2, rgb(245, 245, 250), rgb(200, 200, 210), 6, 700),
                ou("Корона", 3, rgb(255, 205, 60), rgb(200, 40, 40), 5, 1800),
            ],
            vec![
                ou("Белая футболка", 0, rgb(240, 240, 240), rgb(200, 200, 200), 0, 0),
                ou("Красная футболка", 0, rgb(210, 50, 50), rgb(160, 30, 30), 0, 100),
                ou("Синий худи", 0, rgb(60, 90, 190), rgb(40, 60, 140), 0, 150),
                ou("Тельняшка", 1, rgb(240, 240, 250), rgb(30, 60, 140), 1, 250),
                ou("Чёрная куртка", 1, rgb(30, 30, 35), rgb(200, 40, 40), 0, 300),
                ou("Рыцарские латы", 2, rgb(170, 175, 185), rgb(255, 215, 60), 2, 800),
                ou("Неоновая куртка", 2, rgb(40, 40, 60), rgb(80, 255, 200), 1, 900),
                ou("Золотая броня", 3, rgb(255, 205, 70), rgb(160, 110, 20), 2, 2000),
            ],
            vec![
                ou("Джинсы", 0, rgb(60, 90, 150), rgb(40, 60, 110), 0, 0),
                ou("Чёрные брюки", 0, rgb(35, 35, 40), rgb(60, 60, 65), 0, 100),
                ou("Шорты", 0, rgb(200, 160, 80), rgb(150, 120, 60), 1, 120),
                ou("Камуфляж", 1, rgb(80, 100, 60), rgb(45, 65, 35), 2, 250),
                ou("Клетчатые", 1, rgb(190, 50, 50), rgb(30, 30, 30), 3, 300),
                ou("Неоновые", 2, rgb(30, 30, 50), rgb(80, 255, 200), 3, 800),
                ou("Золотые", 3, rgb(255, 205, 70), rgb(200, 150, 40), 0, 1800),
            ],
            vec![
                ou("Белые кеды", 0, rgb(240, 240, 240), rgb(160, 160, 165), 0, 0),
                ou("Красные кеды", 0, rgb(210, 50, 50), rgb(240, 240, 240), 0, 100),
                ou("Чёрные ботинки", 1, rgb(30, 30, 35), rgb(60, 60, 65), 1, 200),
                ou("Неоновые кроссовки", 2, rgb(60, 255, 150), rgb(30, 30, 40), 0, 700),
                ou("Ракетные ботинки", 2, rgb(120, 125, 135), rgb(255, 140, 30), 2, 800),
                ou("Золотые туфли", 3, rgb(255, 205, 70), rgb(160, 110, 20), 0, 1800),
            ],
            vec![
                ou("Ничего", 0, rgb(0, 0, 0), rgb(0, 0, 0), 0, 0),
                ou("Рюкзак", 0, rgb(130, 90, 55), rgb(90, 60, 35), 1, 150),
                ou("Панцирь", 1, rgb(70, 140, 70), rgb(40, 90, 45), 5, 450),
                ou("Красный плащ", 1, rgb(200, 30, 40), rgb(240, 200, 60), 2, 400),
                ou("Крылья ангела", 2, rgb(250, 250, 255), rgb(210, 220, 255), 3, 1000),
                ou("Реактивный ранец", 2, rgb(120, 125, 135), rgb(255, 140, 30), 4, 1000),
                ou("Золотые крылья", 3, rgb(255, 205, 70), rgb(255, 235, 150), 3, 2200),
            ],
        ];
        let cases = vec![
            CaseDef { name: "Рабочий кейс", kind: 0, price: 80, w: [75.0, 20.0, 4.2, 0.8], color: rgb(120, 160, 220) },
            CaseDef { name: "Спортивный кейс", kind: 0, price: 150, w: [60.0, 25.0, 11.0, 4.0], color: rgb(70, 200, 120) },
            CaseDef { name: "Золотой кейс", kind: 0, price: 400, w: [30.0, 35.0, 22.0, 13.0], color: rgb(255, 200, 60) },
            CaseDef { name: "Кухонный кейс", kind: 1, price: 120, w: [75.0, 20.0, 4.2, 0.8], color: rgb(200, 200, 210) },
            CaseDef { name: "Боевой кейс", kind: 1, price: 220, w: [60.0, 25.0, 11.0, 4.0], color: rgb(220, 70, 70) },
            CaseDef { name: "Космический кейс", kind: 1, price: 550, w: [30.0, 35.0, 22.0, 13.0], color: rgb(170, 90, 255) },
        ];
        Catalog { gloves, knives, outfits, cases }
    }
}

fn rarity_color(r: u8) -> Color {
    match r {
        0 => rgb(160, 165, 175),
        1 => rgb(70, 130, 255),
        2 => rgb(175, 80, 255),
        _ => rgb(255, 190, 40),
    }
}

fn rarity_name(r: u8) -> &'static str {
    match r {
        0 => "Обычный",
        1 => "Редкий",
        2 => "Эпический",
        _ => "Легендарный",
    }
}

fn roll_item(list: &[Item], w: &[f32; 4]) -> usize {
    let total: f32 = w.iter().sum();
    let mut r = rand::gen_range(0.0f32, total);
    let mut rar: u8 = 3;
    for (i, wt) in w.iter().enumerate() {
        if r < *wt {
            rar = i as u8;
            break;
        }
        r -= *wt;
    }
    let c: Vec<usize> = (0..list.len()).filter(|&i| list[i].rarity == rar).collect();
    if c.is_empty() {
        return rand::gen_range(0, list.len());
    }
    c[rand::gen_range(0, c.len())]
}

// ============================ СОХРАНЕНИЕ ============================

fn save_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("ParkourChaos");
    let _ = fs::create_dir_all(&dir);
    dir.join("save.txt")
}

struct Profile {
    xp: u32,
    coins: u32,
    best: f32,
    glove: usize,
    knife: usize,
    own_gloves: Vec<usize>,
    own_knives: Vec<usize>,
    opened: u32,
    eq: [usize; 6],
    own_out: Vec<Vec<usize>>,
    world: u32,
    seed: u64,
    cp_idx: usize,
    save_failed: Cell<bool>,
}

fn parse_list(v: &str) -> Vec<usize> {
    v.split(',').filter_map(|x| x.trim().parse().ok()).collect()
}

fn join_list(v: &[usize]) -> String {
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

impl Profile {
    fn new() -> Self {
        Profile {
            xp: 0,
            coins: 150,
            best: 0.0,
            glove: 0,
            knife: 0,
            own_gloves: vec![0],
            own_knives: vec![0],
            opened: 0,
            eq: [0; 6],
            own_out: vec![vec![0]; 6],
            world: 1,
            seed: 0,
            cp_idx: 0,
            save_failed: Cell::new(false),
        }
    }

    fn load(cat: &Catalog) -> Self {
        let mut p = Profile::new();
        let text = fs::read_to_string(save_path()).or_else(|_| fs::read_to_string("parkour_save.txt"));
        if let Ok(s) = text {
            for line in s.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    let v = v.trim();
                    match k.trim() {
                        "xp" => p.xp = v.parse().unwrap_or(0),
                        "coins" => p.coins = v.parse().unwrap_or(0),
                        "best" => p.best = v.parse().unwrap_or(0.0),
                        "glove" => p.glove = v.parse().unwrap_or(0),
                        "knife" => p.knife = v.parse().unwrap_or(0),
                        "opened" => p.opened = v.parse().unwrap_or(0),
                        "world" => p.world = v.parse::<u32>().unwrap_or(1).max(1),
                        "seed" => p.seed = v.parse().unwrap_or(0),
                        "cp_idx" => p.cp_idx = v.parse().unwrap_or(0),
                        "own_gloves" => p.own_gloves = parse_list(v),
                        "own_knives" => p.own_knives = parse_list(v),
                        "eq" => {
                            let l = parse_list(v);
                            for i in 0..l.len().min(6) {
                                p.eq[i] = l[i];
                            }
                        }
                        s if s.starts_with("own") && s.len() == 4 => {
                            if let Some(d) = s.chars().nth(3).and_then(|c| c.to_digit(10)) {
                                if (d as usize) < 6 {
                                    p.own_out[d as usize] = parse_list(v);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        p.own_gloves.retain(|&i| i < cat.gloves.len());
        p.own_knives.retain(|&i| i < cat.knives.len());
        if !p.own_gloves.contains(&0) {
            p.own_gloves.push(0);
        }
        if !p.own_knives.contains(&0) {
            p.own_knives.push(0);
        }
        if !p.own_gloves.contains(&p.glove) {
            p.glove = 0;
        }
        if !p.own_knives.contains(&p.knife) {
            p.knife = 0;
        }
        for s in 0..6 {
            let n = cat.outfits[s].len();
            p.own_out[s].retain(|&i| i < n);
            if !p.own_out[s].contains(&0) {
                p.own_out[s].push(0);
            }
            if p.eq[s] >= n || !p.own_out[s].contains(&p.eq[s]) {
                p.eq[s] = 0;
            }
        }
        p
    }

    fn save(&self) {
        let mut s = format!(
            "xp={}\ncoins={}\nbest={}\nglove={}\nknife={}\nopened={}\nworld={}\nseed={}\ncp_idx={}\nown_gloves={}\nown_knives={}\neq={}\n",
            self.xp,
            self.coins,
            self.best,
            self.glove,
            self.knife,
            self.opened,
            self.world,
            self.seed,
            self.cp_idx,
            join_list(&self.own_gloves),
            join_list(&self.own_knives),
            join_list(&self.eq),
        );
        for i in 0..6 {
            s.push_str(&format!("own{}={}\n", i, join_list(&self.own_out[i])));
        }
        let ok = fs::write(save_path(), s).is_ok();
        self.save_failed.set(!ok);
    }
}

/// (уровень, опыт в этом уровне, нужно до следующего)
fn level_of(xp: u32) -> (u32, u32, u32) {
    let mut l = 1u32;
    let mut x = xp;
    loop {
        let need = 100 + 50 * (l - 1);
        if x >= need {
            x -= need;
            l += 1;
        } else {
            return (l, x, need);
        }
    }
}

fn new_seed() -> u64 {
    let t = macroquad::miniquad::date::now();
    (((t * 1000.0) as u64) ^ ((rand::rand() as u64) << 20)) | 1
}

// ============================ ОБЪЕКТЫ УРОВНЯ ============================

#[derive(Clone, Copy, PartialEq)]
enum Obj {
    Crate,
    Barrel,
    Table,
    Bed,
    Fridge,
    Van,
    Piano,
    Container,
    Books,
    Cake,
}

const OBJS: [Obj; 10] = [
    Obj::Crate,
    Obj::Barrel,
    Obj::Table,
    Obj::Bed,
    Obj::Fridge,
    Obj::Van,
    Obj::Piano,
    Obj::Container,
    Obj::Books,
    Obj::Cake,
];

struct Platform {
    pos: Vec3,
    base: Vec3,
    amp: Vec3,
    speed: f32,
    phase: f32,
    size: Vec3,
    color: Color,
    kind: Obj,
    bomb: bool,
    goal: bool,
    check: bool,
    activated: bool,
    fuse: Option<f32>,
    gone: bool,
    crumbled: bool,
    idx: usize,
}

fn plat(pos: Vec3, size: Vec3, color: Color, kind: Obj, idx: usize) -> Platform {
    Platform {
        pos,
        base: pos,
        amp: Vec3::ZERO,
        speed: 1.0,
        phase: 0.0,
        size,
        color,
        kind,
        bomb: false,
        goal: false,
        check: false,
        activated: false,
        fuse: None,
        gone: false,
        crumbled: false,
        idx,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum PKind {
    Toilet,
    Piano,
    Duck,
    Crate,
    Meteor,
}

struct Prop {
    pos: Vec3,
    vel: Vec3,
    kind: PKind,
    life: f32,
    loose: bool,
    cd: f32,
}

fn prop_half(k: PKind) -> Vec3 {
    match k {
        PKind::Toilet => vec3(0.4, 0.5, 0.4),
        PKind::Piano => vec3(0.9, 0.55, 0.5),
        PKind::Duck => vec3(0.4, 0.4, 0.4),
        PKind::Crate => vec3(0.35, 0.35, 0.35),
        PKind::Meteor => vec3(0.6, 0.6, 0.6),
    }
}

fn prop_rest(k: PKind) -> f32 {
    match k {
        PKind::Toilet => 0.35,
        PKind::Piano => 0.05,
        PKind::Duck => 0.8,
        PKind::Crate => 0.25,
        PKind::Meteor => 0.0,
    }
}

fn obj_dims(k: Obj) -> Vec3 {
    let flip = rand::gen_range(0, 2) == 0;
    let orient = |a: f32, h: f32, b: f32| if flip { vec3(a, h, b) } else { vec3(b, h, a) };
    match k {
        Obj::Crate => {
            let s = rand::gen_range(2.6f32, 3.8);
            vec3(s, 1.2, s)
        }
        Obj::Barrel => {
            let s = rand::gen_range(2.2f32, 3.0);
            vec3(s, 1.6, s)
        }
        Obj::Table => vec3(rand::gen_range(3.8f32, 5.0), 0.5, rand::gen_range(2.6f32, 3.4)),
        Obj::Bed => vec3(rand::gen_range(2.6f32, 3.2), 0.9, rand::gen_range(4.0f32, 5.0)),
        Obj::Fridge => {
            let s = rand::gen_range(2.2f32, 2.8);
            vec3(s, 3.0, s)
        }
        Obj::Van => orient(2.6, 1.8, 5.6),
        Obj::Piano => orient(2.2, 1.5, 3.4),
        Obj::Container => orient(2.8, 2.2, 6.0),
        Obj::Books => {
            let s = rand::gen_range(2.6f32, 3.6);
            vec3(s, 1.0, s * 0.8)
        }
        Obj::Cake => {
            let s = rand::gen_range(2.4f32, 3.2);
            vec3(s, 1.3, s)
        }
    }
}

fn obj_color(k: Obj) -> Color {
    let pick = |v: &[(u8, u8, u8)]| {
        let c = v[rand::gen_range(0, v.len())];
        rgb(c.0, c.1, c.2)
    };
    match k {
        Obj::Crate => pick(&[(170, 120, 70), (150, 105, 60), (190, 140, 80)]),
        Obj::Barrel => pick(&[(190, 60, 50), (50, 90, 170), (60, 140, 70)]),
        Obj::Table => pick(&[(150, 100, 60), (120, 80, 50), (180, 130, 80)]),
        Obj::Bed => pick(&[(230, 140, 170), (120, 170, 230), (150, 220, 160)]),
        Obj::Fridge => pick(&[(235, 235, 240), (200, 230, 240), (240, 220, 200)]),
        Obj::Van => pick(&[(230, 60, 60), (60, 160, 230), (240, 200, 50), (90, 200, 120)]),
        Obj::Piano => rgb(25, 25, 30),
        Obj::Container => pick(&[(200, 70, 50), (50, 110, 180), (60, 150, 90), (220, 170, 40)]),
        Obj::Books => pick(&[(200, 60, 80), (70, 130, 200), (220, 170, 60), (110, 190, 110)]),
        Obj::Cake => rgb(245, 160, 195),
    }
}

/// Уровень генерируется из seed, поэтому его можно продолжить после выхода.
/// Чем дальше (и чем выше мир), тем сложнее: больше зазоры, меньше платформы,
/// больше бомб, появляются движущиеся платформы.
fn gen_level(seed: u64, world: u32) -> (Vec<Platform>, Vec<Prop>) {
    rand::srand(seed);
    let mut v: Vec<Platform> = Vec::new();
    let mut props: Vec<Prop> = Vec::new();
    let start_size = vec3(8.0, 1.2, 8.0);
    let mut c = vec3(0.0, -0.6, 0.0);
    let mut s0 = plat(c, start_size, rgb(120, 125, 140), Obj::Crate, 0);
    s0.check = true;
    s0.activated = true;
    v.push(s0);
    let mut half_prev = start_size * 0.5;
    let mut prev_bomb = false;
    let count = (80 + world.saturating_sub(1) * 6).min(150) as usize;
    for i in 1..=count {
        let is_goal = i == count;
        let is_check = !is_goal && i % 8 == 0;
        let diff = i as f32 / count as f32 + (world as f32 - 1.0) * 0.25;
        let moving = !is_goal
            && !is_check
            && diff > 0.25
            && rand::gen_range(0.0f32, 1.0) < (0.12 + 0.25 * diff).min(0.4);
        let (kind, size, color) = if is_goal {
            (Obj::Crate, vec3(7.0, 1.2, 7.0), rgb(255, 200, 50))
        } else if is_check {
            (Obj::Crate, vec3(5.0, 1.2, 5.0), rgb(60, 200, 100))
        } else {
            let k = OBJS[rand::gen_range(0, OBJS.len())];
            let mut sz = obj_dims(k);
            let sc = (1.0 - diff * 0.22).clamp(0.62, 1.0);
            sz.x = (sz.x * sc).max(1.9);
            sz.z = (sz.z * sc).max(1.9);
            (k, sz, obj_color(k))
        };
        let half = size * 0.5;
        let spread = (0.25 + 0.15 * diff).min(0.5);
        let theta = rand::gen_range(-spread, spread);
        let d = vec3(theta.sin(), 0.0, -theta.cos());
        let e_prev = d.x.abs() * half_prev.x + d.z.abs() * half_prev.z;
        let e_new = d.x.abs() * half.x + d.z.abs() * half.z;
        let mut gmax = if i < 6 { 1.8 } else { (1.8 + diff * 2.3).min(3.9) };
        if moving {
            gmax *= 0.75;
        }
        let gmin = (1.0 + diff * 0.5).min(gmax - 0.3).max(0.8);
        let gap = rand::gen_range(gmin, gmax);
        let top_prev = c.y + half_prev.y;
        let dy = rand::gen_range(-2.0f32, 1.0);
        let top_new = (top_prev + dy).clamp(-12.0, 12.0);
        let xz = vec3(c.x, 0.0, c.z) + d * (e_prev + e_new + gap);
        let pos = vec3(xz.x, top_new - half.y, xz.z);
        let bomb = !is_goal
            && !is_check
            && !moving
            && i > 3
            && !prev_bomb
            && rand::gen_range(0.0f32, 1.0) < (0.08 + 0.22 * diff).min(0.36);
        prev_bomb = bomb;
        let mut pl = plat(pos, size, color, kind, i);
        pl.bomb = bomb;
        pl.goal = is_goal;
        pl.check = is_check;
        if moving {
            pl.amp = if rand::gen_range(0, 2) == 0 { vec3(1.8, 0.0, 0.0) } else { vec3(0.0, 1.2, 0.0) };
            pl.speed = rand::gen_range(0.8f32, 1.4);
            pl.phase = rand::gen_range(0.0f32, 6.28);
        }
        // свободные ящики, которые можно толкать
        if !is_goal && !is_check && !moving && !bomb && size.x >= 2.6 && size.z >= 2.6 && rand::gen_range(0.0f32, 1.0) < 0.18 {
            props.push(Prop {
                pos: vec3(
                    pos.x + rand::gen_range(-0.6f32, 0.6),
                    top_new + 0.36,
                    pos.z + rand::gen_range(-0.6f32, 0.6),
                ),
                vel: Vec3::ZERO,
                kind: PKind::Crate,
                life: 0.0,
                loose: true,
                cd: 0.0,
            });
        }
        v.push(pl);
        c = pos;
        half_prev = half;
    }
    // вернуть настоящую случайность
    rand::srand((macroquad::miniquad::date::now() * 1000.0) as u64 ^ 0x9E37_79B9);
    (v, props)
}

fn draw_obj(p: &Platform) {
    let c = p.pos;
    let s = p.size;
    let col = p.color;
    let dark = |k: f32| Color::new(col.r * k, col.g * k, col.b * k, 1.0);
    let top = c.y + s.y * 0.5;
    let bot = c.y - s.y * 0.5;
    match p.kind {
        Obj::Crate => {
            draw_cube(c, s, None, col);
            for sx in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    draw_cube(
                        vec3(c.x + sx * (s.x * 0.5 - 0.1), c.y, c.z + sz * (s.z * 0.5 - 0.1)),
                        vec3(0.22, s.y * 1.01, 0.22),
                        None,
                        dark(0.55),
                    );
                }
            }
            for y in [top - 0.08, bot + 0.08] {
                draw_cube(vec3(c.x, y, c.z), vec3(s.x * 1.01, 0.16, s.z * 1.01), None, dark(0.7));
            }
        }
        Obj::Barrel => {
            draw_cube(c, s, None, col);
            for dy in [-0.6f32, 0.0, 0.6] {
                draw_cube(
                    vec3(c.x, c.y + dy * s.y * 0.8, c.z),
                    vec3(s.x * 1.04, 0.12, s.z * 1.04),
                    None,
                    rgb(70, 70, 75),
                );
            }
            draw_cube(vec3(c.x, top - 0.02, c.z), vec3(s.x * 0.8, 0.05, s.z * 0.8), None, dark(0.6));
        }
        Obj::Table => {
            draw_cube(c, s, None, col);
            for sx in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    draw_cube(
                        vec3(c.x + sx * (s.x * 0.5 - 0.3), bot - 0.7, c.z + sz * (s.z * 0.5 - 0.3)),
                        vec3(0.25, 1.4, 0.25),
                        None,
                        dark(0.7),
                    );
                }
            }
        }
        Obj::Bed => {
            draw_cube(vec3(c.x, c.y - s.y * 0.25, c.z), vec3(s.x, s.y * 0.5, s.z), None, rgb(110, 75, 45));
            draw_cube(vec3(c.x, c.y + s.y * 0.25, c.z), vec3(s.x, s.y * 0.5, s.z), None, col);
            draw_cube(vec3(c.x, top + 0.06, c.z - s.z * 0.5 + 0.55), vec3(s.x * 0.7, 0.12, 0.7), None, WHITE);
        }
        Obj::Fridge => {
            draw_cube(c, s, None, col);
            draw_cube(vec3(c.x, c.y + s.y * 0.15, c.z + s.z * 0.5 + 0.01), vec3(s.x, 0.05, 0.04), None, dark(0.4));
            draw_cube(vec3(c.x + s.x * 0.3, c.y + 0.4, c.z + s.z * 0.5 + 0.05), vec3(0.1, 0.9, 0.1), None, GRAY);
            draw_cube(vec3(c.x + s.x * 0.3, c.y + s.y * 0.3, c.z + s.z * 0.5 + 0.05), vec3(0.1, 0.5, 0.1), None, GRAY);
        }
        Obj::Van => {
            draw_cube(c, s, None, col);
            let long_z = s.z >= s.x;
            draw_cube(
                vec3(c.x, c.y + s.y * 0.15, c.z),
                if long_z { vec3(s.x * 1.02, s.y * 0.3, s.z * 0.6) } else { vec3(s.x * 0.6, s.y * 0.3, s.z * 1.02) },
                None,
                rgb(40, 60, 90),
            );
            for a in [-1.0f32, 1.0] {
                for b in [-1.0f32, 1.0] {
                    if long_z {
                        draw_cube(vec3(c.x + a * s.x * 0.5, bot, c.z + b * s.z * 0.3), vec3(0.3, 0.7, 0.8), None, rgb(20, 20, 20));
                    } else {
                        draw_cube(vec3(c.x + b * s.x * 0.3, bot, c.z + a * s.z * 0.5), vec3(0.8, 0.7, 0.3), None, rgb(20, 20, 20));
                    }
                }
            }
        }
        Obj::Piano => {
            draw_cube(c, s, None, col);
            let long_z = s.z >= s.x;
            let key_pos = if long_z { vec3(c.x - s.x * 0.2, top + 0.01, c.z) } else { vec3(c.x, top + 0.01, c.z + s.z * 0.2) };
            let key_size = if long_z { vec3(s.x * 0.3, 0.04, s.z * 0.9) } else { vec3(s.x * 0.9, 0.04, s.z * 0.3) };
            draw_cube(key_pos, key_size, None, WHITE);
            for sx in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    draw_cube(
                        vec3(c.x + sx * (s.x * 0.5 - 0.2), bot - 0.4, c.z + sz * (s.z * 0.5 - 0.2)),
                        vec3(0.2, 0.8, 0.2),
                        None,
                        rgb(40, 30, 25),
                    );
                }
            }
        }
        Obj::Container => {
            draw_cube(c, s, None, col);
            for i in 0..6 {
                let t = (i as f32 / 5.0 - 0.5) * 0.9;
                if s.z >= s.x {
                    draw_cube(vec3(c.x, c.y, c.z + t * s.z), vec3(s.x * 1.03, s.y * 1.01, 0.12), None, dark(0.7));
                } else {
                    draw_cube(vec3(c.x + t * s.x, c.y, c.z), vec3(0.12, s.y * 1.01, s.z * 1.03), None, dark(0.7));
                }
            }
        }
        Obj::Books => {
            let h = s.y / 3.0;
            let cols = [col, Color::new(col.g, col.b, col.r, 1.0), Color::new(col.b, col.r, col.g, 1.0)];
            for i in 0..3 {
                draw_cube(vec3(c.x, bot + h * (i as f32 + 0.5), c.z), vec3(s.x, h * 0.96, s.z), None, cols[i]);
            }
        }
        Obj::Cake => {
            draw_cube(vec3(c.x, bot + s.y * 0.2, c.z), vec3(s.x, s.y * 0.4, s.z), None, rgb(120, 70, 40));
            draw_cube(vec3(c.x, bot + s.y * 0.55, c.z), vec3(s.x, s.y * 0.3, s.z), None, rgb(255, 240, 220));
            draw_cube(vec3(c.x, bot + s.y * 0.85, c.z), vec3(s.x, s.y * 0.3, s.z), None, col);
            for dx in [-0.5f32, 0.0, 0.5] {
                draw_cube(vec3(c.x + dx, top + 0.2, c.z), vec3(0.08, 0.4, 0.08), None, YELLOW);
            }
        }
    }
    draw_cube_wires(c, s * 1.002, dark(0.35));
}

fn draw_platform(p: &Platform) {
    draw_obj(p);
    let top = p.pos.y + p.size.y * 0.5;
    if p.check {
        // флаг чекпоинта: красный, пока не активирован, затем зелёный
        let fc = if p.activated { rgb(60, 255, 100) } else { rgb(255, 70, 70) };
        let px = p.pos.x + p.size.x * 0.5 - 0.35;
        let pz = p.pos.z - p.size.z * 0.5 + 0.35;
        draw_cube(vec3(px, top + 1.2, pz), vec3(0.1, 2.4, 0.1), None, rgb(220, 220, 225));
        draw_cube(vec3(px - 0.5, top + 2.0, pz), vec3(1.0, 0.6, 0.05), None, fc);
        draw_cube(vec3(px, top + 2.45, pz), vec3(0.18, 0.18, 0.18), None, rgb(255, 215, 60));
    }
    if p.goal {
        draw_cube(vec3(p.pos.x, top + 12.0, p.pos.z), vec3(1.2, 24.0, 1.2), None, Color::new(1.0, 0.9, 0.3, 0.25));
    }
}

// ============================ ИВЕНТЫ ============================

#[derive(PartialEq, Clone, Copy)]
enum Ev {
    None,
    Toilets,
    Pianos,
    Ducks,
    MegaJump,
    LowGrav,
    Turbo,
    Ice,
    Drunk,
    Wind,
    Bouncy,
    XRay,
    Crumble,
    Meteors,
    Quake,
    Blackout,
    SlowMo,
    Godzilla,
}

const EVENTS: [Ev; 17] = [
    Ev::Toilets,
    Ev::Pianos,
    Ev::Ducks,
    Ev::MegaJump,
    Ev::LowGrav,
    Ev::Turbo,
    Ev::Ice,
    Ev::Drunk,
    Ev::Wind,
    Ev::Bouncy,
    Ev::XRay,
    Ev::Crumble,
    Ev::Meteors,
    Ev::Quake,
    Ev::Blackout,
    Ev::SlowMo,
    Ev::Godzilla,
];

impl Ev {
    fn name(self) -> &'static str {
        match self {
            Ev::None => "",
            Ev::Toilets => "Дождь из унитазов",
            Ev::Pianos => "Рояли с неба",
            Ev::Ducks => "Утиный дождь",
            Ev::MegaJump => "Мега прыжок",
            Ev::LowGrav => "Низкая гравитация",
            Ev::Turbo => "Турбо",
            Ev::Ice => "Лёд под ногами",
            Ev::Drunk => "Пьяное управление",
            Ev::Wind => "Сильный ветер",
            Ev::Bouncy => "Пружинные платформы",
            Ev::XRay => "Рентген: бомбы видны",
            Ev::Crumble => "Пол разваливается",
            Ev::Meteors => "Метеоритный дождь",
            Ev::Quake => "Землетрясение",
            Ev::Blackout => "Тьма",
            Ev::SlowMo => "Замедление времени",
            Ev::Godzilla => "ГОДЗИЛЛА",
        }
    }
    fn banner(self) -> &'static str {
        match self {
            Ev::None => "",
            Ev::Toilets => "ДОЖДЬ ИЗ УНИТАЗОВ!!!",
            Ev::Pianos => "РОЯЛИ С НЕБА!!!",
            Ev::Ducks => "УТИНЫЙ ДОЖДЬ!!!",
            Ev::MegaJump => "МЕГА ПРЫЖОК!!!",
            Ev::LowGrav => "НИЗКАЯ ГРАВИТАЦИЯ!!!",
            Ev::Turbo => "ТУРБО!!!",
            Ev::Ice => "ВСЁ ЛЕДЯНОЕ!!!",
            Ev::Drunk => "ПЬЯНОЕ УПРАВЛЕНИЕ!!!",
            Ev::Wind => "СИЛЬНЫЙ ВЕТЕР!!!",
            Ev::Bouncy => "ПРУЖИННЫЕ ПЛАТФОРМЫ!!!",
            Ev::XRay => "РЕНТГЕН: ВИДНЫ БОМБЫ!",
            Ev::Crumble => "ПОЛ РАЗВАЛИВАЕТСЯ!!!",
            Ev::Meteors => "МЕТЕОРИТЫ!!!",
            Ev::Quake => "ЗЕМЛЕТРЯСЕНИЕ!!!",
            Ev::Blackout => "СВЕТ ВЫКЛЮЧИЛИ!!!",
            Ev::SlowMo => "ЗАМЕДЛЕНИЕ ВРЕМЕНИ!",
            Ev::Godzilla => "ГОДЗИЛЛА ПРОСНУЛАСЬ!!!",
        }
    }
    fn duration(self) -> f32 {
        match self {
            Ev::MegaJump => 15.0,
            Ev::Godzilla => 24.0,
            Ev::Pianos | Ev::Drunk | Ev::XRay | Ev::Blackout => 10.0,
            _ => 12.0,
        }
    }
}

// ============================ ФИЗИКА ============================

fn overlap(a: Vec3, ah: Vec3, b: Vec3, bh: Vec3) -> bool {
    (a.x - b.x).abs() < ah.x + bh.x - EPS
        && (a.y - b.y).abs() < ah.y + bh.y - EPS
        && (a.z - b.z).abs() < ah.z + bh.z - EPS
}

fn blocked(pos: Vec3, half: Vec3, plats: &[Platform]) -> bool {
    plats.iter().any(|p| !p.gone && overlap(pos, half, p.pos, p.size * 0.5))
}

fn approach(v: f32, target: f32, step: f32) -> f32 {
    if v < target {
        (v + step).min(target)
    } else {
        (v - step).max(target)
    }
}

/// Двигает тело по одной оси. Возвращает (встал на землю, было столкновение).
/// step_max > 0: по горизонтали тело "заходит" на уступ ниже этой высоты, а не упирается.
/// rest > 0: отскок (для физических предметов).
fn move_axis(
    pos: &mut Vec3,
    vel: &mut Vec3,
    half: Vec3,
    axis: usize,
    dt: f32,
    plats: &[Platform],
    step_max: f32,
    rest: f32,
) -> (bool, bool) {
    let d = vel[axis] * dt;
    if d == 0.0 {
        return (false, false);
    }
    pos[axis] += d;
    let mut grounded = false;
    let mut hit = false;
    for p in plats.iter().filter(|p| !p.gone) {
        let ph = p.size * 0.5;
        if !overlap(*pos, half, p.pos, ph) {
            continue;
        }
        if axis != 1 && step_max > 0.0 {
            let feet = pos.y - half.y;
            let top = p.pos.y + ph.y;
            let step = top - feet;
            if step > 0.0 && step <= step_max {
                let np = vec3(pos.x, top + half.y + EPS * 2.0, pos.z);
                if !blocked(np, half, plats) {
                    *pos = np;
                    if vel.y < 0.0 {
                        vel.y = 0.0;
                    }
                    continue;
                }
            }
        }
        hit = true;
        if d > 0.0 {
            pos[axis] = p.pos[axis] - ph[axis] - half[axis] - EPS;
        } else {
            pos[axis] = p.pos[axis] + ph[axis] + half[axis] + EPS;
            if axis == 1 {
                grounded = true;
            }
        }
        let v = vel[axis];
        vel[axis] = if rest > 0.0 && v.abs() > 1.5 { -v * rest } else { 0.0 };
    }
    (grounded, hit)
}

/// Двигает тело маленькими шагами (чтобы не пролетать сквозь платформы на скорости).
fn move_body(
    pos: &mut Vec3,
    vel: &mut Vec3,
    half: Vec3,
    dt: f32,
    plats: &[Platform],
    step_max: f32,
    rest: f32,
) -> (bool, bool) {
    let sp = vel.length() * dt;
    let n = ((sp / 0.2).ceil() as usize).clamp(1, 10);
    let sdt = dt / (n as f32);
    let mut grounded = false;
    let mut hit = false;
    for _ in 0..n {
        let a = move_axis(pos, vel, half, 0, sdt, plats, step_max, rest);
        let b = move_axis(pos, vel, half, 2, sdt, plats, step_max, rest);
        let c = move_axis(pos, vel, half, 1, sdt, plats, 0.0, rest);
        grounded |= c.0;
        hit |= a.1 || b.1 || c.1;
    }
    (grounded, hit)
}

/// Если тело оказалось внутри платформы (например, платформа приехала), выталкиваем по кратчайшему пути.
fn depenetrate(pos: &mut Vec3, half: Vec3, plats: &[Platform]) {
    for _ in 0..3 {
        let mut moved = false;
        for p in plats.iter().filter(|p| !p.gone) {
            let ph = p.size * 0.5;
            if overlap(*pos, half, p.pos, ph) {
                let mut best_axis = 1usize;
                let mut best_pen = f32::MAX;
                let mut best_dir = 1.0f32;
                for a in 0..3 {
                    let d = pos[a] - p.pos[a];
                    let pen = ph[a] + half[a] - d.abs();
                    if pen < best_pen {
                        best_pen = pen;
                        best_axis = a;
                        best_dir = if d >= 0.0 { 1.0 } else { -1.0 };
                    }
                }
                pos[best_axis] += best_dir * (best_pen + EPS);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}

// ============================ ГОДЗИЛЛА ============================

struct Godzilla {
    pos: Vec3,
    yaw: f32,
    state: u8, // 0 заряд, 1 огонь, 2 пауза
    t: f32,
    aim: Vec3,
    mouth: Vec3,
    beam: bool,
    beam_end: Vec3,
    hit_cd: f32,
}

// ============================ ИГРА ============================

struct Game {
    plats: Vec<Platform>,
    props: Vec<Prop>,
    pos: Vec3,
    vel: Vec3,
    yaw: f32,
    pitch: f32,
    on_ground: bool,
    air_jumps: i32,
    coyote: f32,
    jump_buf: f32,
    checkpoint: Vec3,
    cp_idx: usize,
    world: u32,
    time: f32,
    ev: Ev,
    last_ev: Ev,
    ev_left: f32,
    next_ev: f32,
    wind: Vec3,
    banner: String,
    banner_t: f32,
    spawn_t: f32,
    quake_t: f32,
    explosions: Vec<(Vec3, f32)>,
    falls: i32,
    run_idx: usize,
    att_t: f32,
    bob_t: f32,
    shake: f32,
    dip: f32,
    fov: f32,
    gz: Option<Godzilla>,
    min_y: f32,
}

impl Game {
    fn new(prof: &mut Profile, resume: bool) -> Self {
        if !resume {
            prof.world = 1;
            prof.seed = 0;
            prof.cp_idx = 0;
        }
        if prof.seed == 0 {
            prof.seed = new_seed();
        }
        let (plats, props) = gen_level(prof.seed, prof.world);
        let min_y = plats.iter().map(|p| p.pos.y - p.size.y * 0.5).fold(f32::MAX, f32::min);
        let mut g = Game {
            plats,
            props,
            pos: START,
            vel: Vec3::ZERO,
            yaw: -PI / 2.0,
            pitch: 0.0,
            on_ground: false,
            air_jumps: 1,
            coyote: 0.0,
            jump_buf: 0.0,
            checkpoint: START,
            cp_idx: 0,
            world: prof.world,
            time: 0.0,
            ev: Ev::None,
            last_ev: Ev::None,
            ev_left: 0.0,
            next_ev: 9.0,
            wind: Vec3::ZERO,
            banner: String::new(),
            banner_t: 0.0,
            spawn_t: 0.0,
            quake_t: 0.0,
            explosions: vec![],
            falls: 0,
            run_idx: 0,
            att_t: 0.0,
            bob_t: 0.0,
            shake: 0.0,
            dip: 0.0,
            fov: 75.0,
            gz: None,
            min_y,
        };
        if prof.cp_idx > 0 {
            let target = g
                .plats
                .iter()
                .find(|p| p.idx == prof.cp_idx)
                .map(|p| p.pos + vec3(0.0, p.size.y * 0.5 + HALF.y + 0.1, 0.0));
            if let Some(t) = target {
                g.pos = t;
                g.checkpoint = t;
                g.cp_idx = prof.cp_idx;
                g.run_idx = prof.cp_idx;
                for p in g.plats.iter_mut() {
                    if p.check && p.idx <= prof.cp_idx {
                        p.activated = true;
                    }
                }
                g.set_banner(&format!("Мир {}: продолжаем с чекпоинта", g.world));
            }
        } else {
            g.set_banner(&format!("МИР {}", g.world));
        }
        prof.save();
        g
    }

    fn set_banner(&mut self, text: &str) {
        self.banner = text.to_string();
        self.banner_t = 3.0;
    }

    fn give_xp(&mut self, prof: &mut Profile, amount: u32) {
        let before = level_of(prof.xp).0;
        prof.xp += amount;
        let after = level_of(prof.xp).0;
        if after > before {
            let bonus = 50 * (after - before);
            prof.coins += bonus;
            self.set_banner(&format!("УРОВЕНЬ {}!  +{} монет", after, bonus));
            prof.save();
        }
    }

    fn finish_level(&mut self, prof: &mut Profile) {
        prof.coins += 200 + 50 * prof.world;
        self.give_xp(prof, 100 + 25 * prof.world);
        prof.world += 1;
        prof.seed = new_seed();
        prof.cp_idx = 0;
        let (p, pr) = gen_level(prof.seed, prof.world);
        self.min_y = p.iter().map(|p| p.pos.y - p.size.y * 0.5).fold(f32::MAX, f32::min);
        self.plats = p;
        self.props = pr;
        self.world = prof.world;
        self.pos = START;
        self.vel = Vec3::ZERO;
        self.checkpoint = START;
        self.cp_idx = 0;
        self.run_idx = 0;
        self.gz = None;
        let msg = format!("МИР ПРОЙДЕН!  Дальше мир {} (сложнее)", self.world);
        self.set_banner(&msg);
        prof.save();
    }

    fn start_event(&mut self) {
        let mut e = EVENTS[rand::gen_range(0, EVENTS.len())];
        let mut tries = 0;
        while (e == self.last_ev || (e == Ev::Godzilla && self.run_idx < 6)) && tries < 8 {
            e = EVENTS[rand::gen_range(0, EVENTS.len())];
            tries += 1;
        }
        self.ev = e;
        self.last_ev = e;
        self.ev_left = e.duration();
        self.spawn_t = 0.0;
        self.quake_t = 0.5;
        if e == Ev::Wind {
            let a = rand::gen_range(0.0f32, 6.283);
            self.wind = vec3(a.cos(), 0.0, a.sin());
        }
        if e == Ev::Godzilla {
            let side = if rand::gen_range(0, 2) == 0 { -1.0 } else { 1.0 };
            self.gz = Some(Godzilla {
                pos: vec3(self.pos.x + side * 30.0, self.pos.y - 14.0, self.pos.z - 55.0),
                yaw: 0.0,
                state: 0,
                t: 0.0,
                aim: self.pos,
                mouth: Vec3::ZERO,
                beam: false,
                beam_end: Vec3::ZERO,
                hit_cd: 0.0,
            });
            self.shake = 0.5;
        }
        self.set_banner(e.banner());
    }

    fn end_event(&mut self, prof: &mut Profile, diff: f32) {
        for p in self.plats.iter_mut() {
            if p.crumbled {
                p.gone = false;
                p.crumbled = false;
                p.fuse = None;
            }
        }
        self.ev = Ev::None;
        self.gz = None;
        self.next_ev = (rand::gen_range(9.0f32, 15.0) - diff * 4.0).max(5.0);
        prof.coins += 5;
        self.set_banner("Ивент пережит!  +5 монет");
    }

    /// Взрыв: подбрасывает игрока и предметы рядом.
    fn blast(&mut self, c: Vec3, radius: f32, up: f32, horiz: f32) {
        let d = self.pos - c;
        if d.length() < radius {
            let dir = vec3(d.x, 0.0, d.z).normalize_or_zero();
            self.vel.y = self.vel.y.max(up);
            self.vel.x += dir.x * horiz;
            self.vel.z += dir.z * horiz;
            self.on_ground = false;
            self.shake = self.shake.max(0.3);
        }
        for pr in self.props.iter_mut() {
            let dd = pr.pos - c;
            if dd.length() < radius * 1.5 {
                let dir = dd.normalize_or_zero();
                pr.vel += dir * 9.0 + vec3(0.0, 7.0, 0.0);
            }
        }
    }

    fn update(&mut self, rdt: f32, md: Vec2, prof: &mut Profile) {
        // --- камера ---
        self.yaw += md.x * 0.003;
        self.pitch = (self.pitch - md.y * 0.003).clamp(-1.5, 1.5);
        let dt = if self.ev == Ev::SlowMo { rdt * 0.45 } else { rdt };
        self.time += dt;
        let diff = ((self.run_idx as f32) / 90.0 + (self.world as f32 - 1.0) * 0.25).min(1.5);

        // --- ивенты ---
        self.banner_t -= rdt;
        self.next_ev -= rdt;
        if self.ev != Ev::None {
            self.ev_left -= rdt;
            if self.ev_left <= 0.0 {
                self.end_event(prof, diff);
            }
        } else if self.next_ev <= 0.0 {
            self.start_event();
        }

        // --- движущиеся платформы (игрок едет вместе с ними) ---
        {
            let t = self.time;
            let probe = self.pos - vec3(0.0, 0.15, 0.0);
            let mut carry = Vec3::ZERO;
            for p in self.plats.iter_mut() {
                if p.amp != Vec3::ZERO && !p.gone {
                    let np = p.base + p.amp * (t * p.speed + p.phase).sin();
                    let delta = np - p.pos;
                    if self.on_ground && overlap(probe, HALF, p.pos, p.size * 0.5) {
                        carry += delta;
                    }
                    p.pos = np;
                }
            }
            self.pos += carry;
        }

        // --- удар ножом (анимация) ---
        if is_mouse_button_pressed(MouseButton::Left) && self.att_t <= 0.0 {
            self.att_t = 0.35;
        }
        if self.att_t > 0.0 {
            self.att_t -= rdt;
        }

        // --- ввод и движение ---
        let fwd = vec3(self.yaw.cos(), 0.0, self.yaw.sin());
        let right = fwd.cross(Vec3::Y);
        let inv = if self.ev == Ev::Drunk { -1.0 } else { 1.0 };
        let mut wish = Vec3::ZERO;
        if is_key_down(KeyCode::W) {
            wish += fwd * inv;
        }
        if is_key_down(KeyCode::S) {
            wish -= fwd * inv;
        }
        if is_key_down(KeyCode::D) {
            wish += right * inv;
        }
        if is_key_down(KeyCode::A) {
            wish -= right * inv;
        }
        let wish = wish.normalize_or_zero();
        let mut speed = if is_key_down(KeyCode::LeftShift) { 9.0 } else { 6.0 };
        if self.ev == Ev::Turbo {
            speed *= 1.7;
        }
        let accel = if self.ev == Ev::Ice {
            if self.on_ground { 5.0 } else { 8.0 }
        } else if self.on_ground {
            60.0
        } else {
            20.0
        } * dt;
        self.vel.x = approach(self.vel.x, wish.x * speed, accel);
        self.vel.z = approach(self.vel.z, wish.z * speed, accel);
        if self.ev == Ev::Wind {
            self.vel.x += self.wind.x * 14.0 * dt;
            self.vel.z += self.wind.z * 14.0 * dt;
        }

        // --- прыжок: "койот-тайм" и буфер нажатия ---
        let jump_v = if self.ev == Ev::MegaJump { JUMP_V * 2.2 } else { JUMP_V };
        let pressed = is_key_pressed(KeyCode::Space);
        if pressed {
            self.jump_buf = 0.12;
        }
        self.jump_buf -= rdt;
        self.coyote -= rdt;
        if self.jump_buf > 0.0 {
            if self.coyote > 0.0 {
                self.vel.y = jump_v;
                self.jump_buf = 0.0;
                self.coyote = 0.0;
            } else if pressed && self.air_jumps > 0 {
                self.vel.y = jump_v;
                self.air_jumps -= 1;
                self.jump_buf = 0.0;
            }
        }

        // --- гравитация и перемещение ---
        let g = if self.ev == Ev::LowGrav { GRAVITY * 0.3 } else { GRAVITY };
        self.vel.y = (self.vel.y - g * dt).max(-50.0);
        let vy_before = self.vel.y;
        let was_ground = self.on_ground;
        let (g1, _) = move_body(&mut self.pos, &mut self.vel, HALF, dt, &self.plats, 0.8, 0.0);
        depenetrate(&mut self.pos, HALF, &self.plats);
        let probe_ground = self.vel.y <= 0.01 && blocked(self.pos - vec3(0.0, 0.04, 0.0), HALF, &self.plats);
        self.on_ground = g1 || probe_ground;
        if self.on_ground && !was_ground && vy_before < -8.0 {
            self.dip = (-vy_before * 0.012).min(0.25);
        }
        if self.on_ground && !was_ground && self.ev == Ev::Bouncy && vy_before < -4.0 {
            self.vel.y = (-vy_before * 0.85).min(20.0);
            self.on_ground = false;
        }
        if self.on_ground {
            self.coyote = 0.12;
            self.air_jumps = 1;
        }
        let hs = Vec2::new(self.vel.x, self.vel.z).length();
        if self.on_ground {
            self.bob_t += hs * dt * 1.6;
        }

        // --- бомбы, крошащийся пол, чекпоинты, опыт ---
        if self.on_ground {
            let probe = self.pos - vec3(0.0, 0.15, 0.0);
            let crumble = self.ev == Ev::Crumble;
            let mut reached: Option<(usize, bool)> = None;
            let mut cp: Option<(usize, Vec3)> = None;
            for p in self.plats.iter_mut().filter(|p| !p.gone) {
                if overlap(probe, HALF, p.pos, p.size * 0.5) {
                    reached = Some((p.idx, p.goal));
                    if p.bomb {
                        if p.fuse.is_none() {
                            p.fuse = Some(0.8);
                        }
                    } else {
                        if p.check && !p.activated {
                            p.activated = true;
                            cp = Some((p.idx, p.pos + vec3(0.0, p.size.y * 0.5 + HALF.y + 0.1, 0.0)));
                        }
                        if crumble && !p.check && !p.goal && p.fuse.is_none() {
                            p.fuse = Some(1.2);
                        }
                    }
                }
            }
            if let Some((i, cpos)) = cp {
                self.checkpoint = cpos;
                self.cp_idx = i;
                prof.cp_idx = i;
                prof.coins += 10;
                self.set_banner("ЧЕКПОИНТ СОХРАНЁН!  +10 монет");
                prof.save();
            }
            if let Some((idx, goal)) = reached {
                if idx > self.run_idx {
                    let gained = (idx - self.run_idx) as u32;
                    self.run_idx = idx;
                    prof.coins += 3 * gained;
                    self.give_xp(prof, (8 + 2 * self.world) * gained);
                }
                if goal {
                    self.finish_level(prof);
                }
            }
        }

        // --- фитили ---
        let mut booms: Vec<Vec3> = vec![];
        for p in self.plats.iter_mut() {
            let mut done = false;
            if let Some(f) = &mut p.fuse {
                *f -= dt;
                if *f <= 0.0 {
                    done = true;
                }
            }
            if done {
                p.fuse = None;
                p.gone = true;
                if p.bomb {
                    booms.push(p.pos);
                } else {
                    p.crumbled = true;
                }
            }
        }
        for c in booms {
            self.explosions.push((c, 0.5));
            // бомба подбрасывает строго вверх, горизонтальная скорость сохраняется
            self.blast(c, 5.5, 14.0, 0.0);
        }
        for e in self.explosions.iter_mut() {
            e.1 -= rdt;
        }
        self.explosions.retain(|e| e.1 > 0.0);

        // --- землетрясение ---
        if self.ev == Ev::Quake {
            self.shake = self.shake.max(0.12);
            self.quake_t -= rdt;
            if self.quake_t <= 0.0 {
                self.quake_t = 1.2;
                let cands: Vec<usize> = (0..self.plats.len())
                    .filter(|&i| {
                        let p = &self.plats[i];
                        !p.gone && !p.check && !p.goal && p.fuse.is_none() && (p.pos - self.pos).length() < 30.0
                    })
                    .collect();
                if !cands.is_empty() {
                    let i = cands[rand::gen_range(0, cands.len())];
                    self.plats[i].fuse = Some(0.9);
                }
            }
        }

        // --- падающие предметы ---
        let spawn = match self.ev {
            Ev::Toilets => Some((PKind::Toilet, 0.2f32)),
            Ev::Pianos => Some((PKind::Piano, 0.45)),
            Ev::Ducks => Some((PKind::Duck, 0.18)),
            Ev::Meteors => Some((PKind::Meteor, 0.35)),
            _ => None,
        };
        if let Some((k, interval)) = spawn {
            self.spawn_t -= rdt;
            if self.spawn_t <= 0.0 {
                self.spawn_t = interval;
                let off = vec3(rand::gen_range(-12.0f32, 12.0), 30.0, rand::gen_range(-12.0f32, 12.0));
                let vel = if k == PKind::Meteor {
                    vec3(rand::gen_range(-4.0f32, 4.0), -22.0, rand::gen_range(-4.0f32, 4.0))
                } else {
                    vec3(0.0, -8.0, 0.0)
                };
                self.props.push(Prop { pos: self.pos + off, vel, kind: k, life: 0.0, loose: false, cd: 0.0 });
                if self.props.len() > 160 {
                    if let Some(i) = self.props.iter().position(|p| !p.loose) {
                        self.props.remove(i);
                    }
                }
            }
        }

        // --- физика предметов ---
        let mut meteors: Vec<Vec3> = vec![];
        for pr in self.props.iter_mut() {
            pr.cd -= dt;
            pr.life += dt;
            let gr = match pr.kind {
                PKind::Duck => 12.0,
                PKind::Meteor => 16.0,
                _ => GRAVITY,
            };
            pr.vel.y = (pr.vel.y - gr * dt).max(-45.0);
            let half = prop_half(pr.kind);
            let (grounded, hit) = move_body(&mut pr.pos, &mut pr.vel, half, dt, &self.plats, 0.0, prop_rest(pr.kind));
            if grounded || blocked(pr.pos - vec3(0.0, 0.04, 0.0), half, &self.plats) {
                let f = (1.0 - 3.0 * dt).max(0.0);
                pr.vel.x *= f;
                pr.vel.z *= f;
            }
            if pr.kind == PKind::Meteor && (grounded || hit) {
                pr.life = 999.0;
                meteors.push(pr.pos);
            }
        }
        for c in meteors {
            self.explosions.push((c, 0.5));
            self.blast(c, 5.0, 13.0, 4.0);
        }

        // --- игрок против предметов ---
        let mut effects: Vec<(PKind, Vec3)> = vec![];
        for pr in self.props.iter_mut() {
            let h = prop_half(pr.kind);
            if !overlap(self.pos, HALF, pr.pos, h) {
                continue;
            }
            if pr.kind == PKind::Crate {
                let d = self.pos - pr.pos;
                let pen = vec3(h.x + HALF.x - d.x.abs(), h.y + HALF.y - d.y.abs(), h.z + HALF.z - d.z.abs());
                if pen.y <= pen.x && pen.y <= pen.z && d.y > 0.0 {
                    self.pos.y = pr.pos.y + h.y + HALF.y + EPS;
                    if self.vel.y < 0.0 {
                        self.vel.y = 0.0;
                    }
                    self.on_ground = true;
                } else if pen.x < pen.z {
                    let s = if d.x >= 0.0 { 1.0 } else { -1.0 };
                    self.pos.x += s * (pen.x + EPS);
                    pr.vel.x = -s * self.vel.x.abs().max(2.5);
                } else {
                    let s = if d.z >= 0.0 { 1.0 } else { -1.0 };
                    self.pos.z += s * (pen.z + EPS);
                    pr.vel.z = -s * self.vel.z.abs().max(2.5);
                }
            } else if pr.cd <= 0.0 {
                pr.cd = 0.5;
                pr.life = 999.0;
                effects.push((pr.kind, pr.pos));
            }
        }
        for (k, ppos) in effects {
            match k {
                PKind::Toilet => {
                    self.vel = vec3(rand::gen_range(-3.0f32, 3.0), 14.0, rand::gen_range(-3.0f32, 3.0));
                    self.on_ground = false;
                    self.set_banner("СПУЩЕН В УНИТАЗ!");
                }
                PKind::Piano => {
                    self.vel = vec3(0.0, -16.0, 0.0);
                    self.shake = 0.4;
                    self.set_banner("ПРИДАВИЛО РОЯЛЕМ!");
                }
                PKind::Duck => {
                    self.vel.y = 20.0;
                    self.on_ground = false;
                    prof.coins += 2;
                    self.set_banner("КРЯ!  +2 монеты");
                }
                PKind::Meteor => {
                    self.explosions.push((ppos, 0.5));
                    self.blast(ppos, 5.0, 13.0, 4.0);
                    self.set_banner("МЕТЕОРИТ!");
                }
                PKind::Crate => {}
            }
        }
        let miny = self.min_y;
        self.props.retain(|p| (p.loose || p.life < 25.0) && p.pos.y > miny - 60.0);

        // --- Годзилла ---
        self.update_godzilla(dt);

        // --- падение в бездну: возврат на чекпоинт, платформы восстанавливаются ---
        if self.pos.y < self.checkpoint.y - 25.0 || self.pos.y < self.min_y - 30.0 {
            self.pos = self.checkpoint;
            self.vel = Vec3::ZERO;
            self.falls += 1;
            for p in self.plats.iter_mut() {
                p.gone = false;
                p.fuse = None;
                p.crumbled = false;
            }
        }
        prof.best = prof.best.max(-self.pos.z);

        // --- эффекты камеры ---
        let target_fov = 75.0 + (hs * 1.2).min(14.0);
        self.fov += (target_fov - self.fov) * (6.0 * rdt).min(1.0);
        self.dip *= (1.0 - 8.0 * rdt).max(0.0);
        self.shake = (self.shake - rdt * 0.8).max(0.0);
    }

    fn update_godzilla(&mut self, dt: f32) {
        let mut g = match self.gz.take() {
            Some(g) => g,
            None => return,
        };
        let to = self.pos - g.pos;
        g.yaw = to.z.atan2(to.x);
        g.t += dt;
        g.hit_cd -= dt;
        let f = vec3(g.yaw.cos(), 0.0, g.yaw.sin());
        g.mouth = g.pos + f * 9.0 + vec3(0.0, 24.3, 0.0);
        let mut zapped = false;
        match g.state {
            0 => {
                g.aim = self.pos;
                g.beam = false;
                self.shake = self.shake.max(0.1);
                if g.t >= 1.8 {
                    g.state = 1;
                    g.t = 0.0;
                    self.set_banner("ГОДЗИЛЛА СТРЕЛЯЕТ ЛАЗЕРОМ!!!");
                }
            }
            1 => {
                g.aim += (self.pos - g.aim) * (1.2 * dt).min(1.0);
                self.shake = self.shake.max(0.25);
                let dir = (g.aim - g.mouth).normalize_or_zero();
                let mut end = g.mouth + dir * 180.0;
                let mut s = 2.0f32;
                'march: while s < 180.0 {
                    let pt = g.mouth + dir * s;
                    if overlap(pt, vec3(0.5, 0.5, 0.5), self.pos, HALF) {
                        end = pt;
                        if g.hit_cd <= 0.0 {
                            g.hit_cd = 0.8;
                            self.vel = vec3(dir.x * 9.0, 17.0, dir.z * 9.0);
                            self.on_ground = false;
                            self.shake = 0.6;
                            zapped = true;
                        }
                        break 'march;
                    }
                    for p in self.plats.iter_mut().filter(|p| !p.gone) {
                        if overlap(pt, vec3(0.4, 0.4, 0.4), p.pos, p.size * 0.5) {
                            end = pt;
                            if !p.check && !p.goal {
                                p.gone = true;
                                p.crumbled = true;
                                p.fuse = None;
                                self.explosions.push((pt, 0.4));
                            }
                            break 'march;
                        }
                    }
                    s += 0.8;
                }
                g.beam_end = end;
                g.beam = true;
                if g.t >= 2.8 {
                    g.state = 2;
                    g.t = 0.0;
                    g.beam = false;
                }
            }
            _ => {
                g.beam = false;
                if g.t >= 1.4 {
                    g.state = 0;
                    g.t = 0.0;
                }
            }
        }
        if zapped {
            self.set_banner("ПОПАЛ ЛАЗЕР!");
        }
        self.gz = Some(g);
    }
}

// ============================ МОДЕЛИ: РУКИ, НОЖИ, ПЕРСОНАЖ, ГОДЗИЛЛА ============================

fn obox_b(c: Vec3, r: Vec3, u: Vec3, f: Vec3, size: Vec3, color: Color) {
    let off = c - r * (size.x * 0.5) - u * (size.y * 0.5) - f * (size.z * 0.5);
    draw_affine_parallelepiped(off, r * size.x, u * size.y, f * size.z, None, color);
}

fn wire_b(c: Vec3, r: Vec3, u: Vec3, f: Vec3, size: Vec3, color: Color) {
    let hx = r * (size.x * 0.5);
    let hy = u * (size.y * 0.5);
    let hz = f * (size.z * 0.5);
    let mut p = [Vec3::ZERO; 8];
    let mut n = 0;
    for sx in [-1.0f32, 1.0] {
        for sy in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                p[n] = c + hx * sx + hy * sy + hz * sz;
                n += 1;
            }
        }
    }
    // индекс = sx*4 + sy*2 + sz (в двоичном виде), рёбра: отличаются одним битом
    for a in 0..8usize {
        for bit in [1usize, 2, 4] {
            let b = a ^ bit;
            if a < b {
                draw_line_3d(p[a], p[b], color);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Frame {
    o: Vec3,
    r: Vec3,
    u: Vec3,
    f: Vec3,
    s: f32,
}

impl Frame {
    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.o + self.r * (x * self.s) + self.u * (y * self.s) + self.f * (z * self.s)
    }
    fn bx(&self, x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32, col: Color) {
        obox_b(self.at(x, y, z), self.r, self.u, self.f, vec3(sx * self.s, sy * self.s, sz * self.s), col);
    }
    /// коробка с тёмной обводкой, чтобы форма читалась без освещения
    fn bxo(&self, x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32, col: Color) {
        self.bx(x, y, z, sx, sy, sz, col);
        wire_b(
            self.at(x, y, z),
            self.r,
            self.u,
            self.f,
            vec3(sx * self.s, sy * self.s, sz * self.s),
            Color::new(0.0, 0.0, 0.0, 0.55),
        );
    }
}

/// Рука в перчатке. Начало координат: запястье, +z вперёд (к пальцам), +y вверх (тыльная сторона кисти).
/// mx = 1 для правой руки, -1 для левой (зеркально).
fn draw_hand(fr: &Frame, g: &Item, mx: f32) {
    let c1 = g.c1;
    let c2 = g.c2;
    let big = if g.style == 6 { 1.35 } else { 1.0 };
    let cuff = if g.style == 5 { 0.19 } else { 0.165 };
    fr.bx(0.0, 0.0, 0.03, cuff, cuff, 0.08, c2);
    if g.style == 5 {
        fr.bx(0.0, 0.0, 0.03, cuff + 0.025, cuff + 0.025, 0.04, shade(c2, 0.9));
    }
    // тыльная сторона и ладонь
    fr.bx(0.0, 0.0, 0.14 * big, 0.15 * big, 0.13 * big, 0.14 * big, c1);
    // костяшки и согнутые пальцы
    for i in 0..4 {
        let x = (-0.054 + i as f32 * 0.036) * mx * big;
        fr.bx(x, 0.026 * big, 0.225 * big, 0.034 * big, 0.05 * big, 0.05 * big, c1);
        fr.bx(x, -0.03 * big, 0.238 * big, 0.032 * big, 0.05 * big, 0.045 * big, shade(c1, 0.86));
    }
    // большой палец
    fr.bx(-0.066 * mx * big, 0.03 * big, 0.175 * big, 0.045 * big, 0.045 * big, 0.12 * big, c1);
    // рисунок на тыльной стороне
    let ty = 0.068 * big;
    match g.style {
        1 => {
            for k in 0..3 {
                fr.bx(0.0, ty, (0.09 + k as f32 * 0.04) * big, 0.152 * big, 0.008, 0.014, c2);
            }
        }
        2 => {
            let dk = shade(c1, 0.55);
            fr.bx(-0.04 * mx, ty, 0.12, 0.05, 0.008, 0.04, dk);
            fr.bx(0.035 * mx, ty, 0.17, 0.05, 0.008, 0.035, dk);
            fr.bx(0.0, ty, 0.09, 0.04, 0.008, 0.03, shade(c1, 1.25));
        }
        3 => {
            fr.bx(0.0, ty, 0.15, 0.07, 0.008, 0.09, c2);
            fr.bx(0.0, ty + 0.006, 0.15, 0.03, 0.006, 0.05, Color::new(1.0, 1.0, 1.0, 0.7));
        }
        4 => {
            fr.bx(0.0, 0.056, 0.222, 0.15, 0.014, 0.06, c2);
            fr.bx(0.0, ty, 0.10, 0.1, 0.008, 0.05, c2);
        }
        _ => {}
    }
}

/// Нож. Начало координат: центр рукояти, +z вперёд (остриё), +y вверх (обух).
fn draw_knife(fr: &Frame, k: &Item) {
    let steel = rgb(150, 150, 158);
    // рукоять с кольцами и навершием
    fr.bx(0.0, 0.0, 0.0, 0.034, 0.04, 0.17, k.c2);
    for i in 0..3 {
        fr.bx(0.0, 0.0, -0.05 + i as f32 * 0.05, 0.04, 0.046, 0.012, shade(k.c2, 0.6));
    }
    fr.bx(0.0, 0.0, -0.095, 0.046, 0.052, 0.022, shade(k.c2, 0.5));
    // гарда
    fr.bx(0.0, 0.0, 0.095, 0.05, 0.075, 0.02, steel);
    // клинок из тонких срезов: форма зависит от стиля
    let mut l = k.len * 0.55;
    let mut wmax = k.wid * 0.9;
    if k.style == 1 {
        wmax *= 1.5;
    }
    if k.style == 4 {
        l *= 0.7;
    }
    let n = 12;
    let sl = l / n as f32;
    let spine = wmax * 0.35;
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let prof = match k.style {
            1 => {
                let b = 1.0 - 0.2 * t * t;
                if t > 0.8 {
                    b * (1.0 - (t - 0.8) / 0.2 * 0.92)
                } else {
                    b
                }
            }
            2 => {
                if t < 0.88 {
                    0.7 + 0.4 * t
                } else {
                    (1.0 - (t - 0.88) / 0.12).max(0.05)
                }
            }
            3 => (1.0 - 0.7 * t).max(0.06),
            4 => (1.0 - 0.6 * t * t).max(0.1),
            _ => {
                if t < 0.6 {
                    1.0
                } else {
                    (1.0 - ((t - 0.6) / 0.4).powf(1.6)).max(0.06)
                }
            }
        };
        let w = (wmax * prof).max(0.006);
        let curve = if k.style == 3 { -0.13 * t * t } else { 0.0 };
        let cy = spine + curve - w / 2.0;
        let z = 0.105 + (i as f32 + 0.5) * sl;
        fr.bx(0.0, cy, z, 0.011, w, sl * 1.02, k.c1);
        fr.bx(0.0, cy - w / 2.0 + 0.004, z, 0.008, 0.008, sl * 1.02, shade(k.c1, 1.3));
        fr.bx(0.0, spine + curve - 0.002, z, 0.013, 0.006, sl * 1.02, shade(k.c1, 0.65));
        if k.rarity >= 2 || k.style == 5 {
            fr.bx(0.0, cy, z, 0.03, w * 1.2, sl * 1.02, alpha(k.c1, 0.22));
        }
    }
}

#[derive(Clone, Copy)]
struct Look {
    eq: [usize; 6],
    glove: usize,
    knife: usize,
}

impl Look {
    fn from_profile(p: &Profile) -> Look {
        Look { eq: p.eq, glove: p.glove, knife: p.knife }
    }
}

/// Персонаж целиком (для меню): образ, одежда, перчатки и нож в руке.
fn draw_character(cat: &Catalog, lk: &Look, base: Vec3, yaw: f32, t: f32) {
    let f = vec3(yaw.cos(), 0.0, yaw.sin());
    let r = f.cross(Vec3::Y);
    let body = Frame { o: base, r, u: Vec3::Y, f, s: 1.0 };
    let skin = &cat.outfits[0][lk.eq[0]];
    let hat = &cat.outfits[1][lk.eq[1]];
    let shirt = &cat.outfits[2][lk.eq[2]];
    let pants = &cat.outfits[3][lk.eq[3]];
    let shoes = &cat.outfits[4][lk.eq[4]];
    let back = &cat.outfits[5][lk.eq[5]];
    let glove = &cat.gloves[lk.glove];
    let knife = &cat.knives[lk.knife];
    let bob = (t * 2.0).sin() * 0.012;

    // ноги и обувь
    for s in [-1.0f32, 1.0] {
        let x = s * 0.13;
        if pants.style == 1 {
            body.bxo(x, 0.62, 0.0, 0.22, 0.36, 0.24, pants.c1);
            body.bxo(x, 0.26, 0.0, 0.17, 0.36, 0.19, skin.c1);
        } else {
            body.bxo(x, 0.44, 0.0, 0.22, 0.78, 0.24, pants.c1);
            if pants.style == 2 {
                body.bx(x + 0.05, 0.55, 0.125, 0.07, 0.1, 0.01, pants.c2);
                body.bx(x - 0.05, 0.3, 0.125, 0.08, 0.09, 0.01, pants.c2);
            }
            if pants.style == 3 {
                body.bx(x, 0.6, 0.125, 0.22, 0.02, 0.01, pants.c2);
                body.bx(x, 0.35, 0.125, 0.22, 0.02, 0.01, pants.c2);
                body.bx(x, 0.44, 0.125, 0.02, 0.78, 0.01, pants.c2);
            }
        }
        body.bxo(x, 0.07, 0.04, 0.2, 0.14, 0.34, shoes.c1);
        body.bx(x, 0.015, 0.04, 0.21, 0.03, 0.35, shoes.c2);
        if shoes.style == 1 {
            body.bxo(x, 0.2, 0.0, 0.2, 0.14, 0.24, shoes.c1);
        }
        if shoes.style == 2 {
            body.bx(x, 0.03, -0.14, 0.1, 0.08, 0.1, rgb(255, 150, 30));
        }
    }
    // торс
    body.bxo(0.0, 1.13 + bob, 0.0, 0.5, 0.62, 0.28, shirt.c1);
    body.bx(0.0, 0.84, 0.0, 0.52, 0.06, 0.3, rgb(40, 30, 25));
    if shirt.style == 1 {
        for k in 0..4 {
            body.bx(0.0, 0.92 + k as f32 * 0.15 + bob, 0.145, 0.5, 0.045, 0.01, shirt.c2);
        }
    }
    if shirt.style == 2 {
        body.bxo(-0.3, 1.43 + bob, 0.0, 0.2, 0.1, 0.26, shirt.c2);
        body.bxo(0.3, 1.43 + bob, 0.0, 0.2, 0.1, 0.26, shirt.c2);
        body.bx(0.0, 1.15 + bob, 0.15, 0.4, 0.4, 0.03, shirt.c2);
    }
    // спина
    match back.style {
        1 => {
            body.bxo(0.0, 1.15, -0.24, 0.36, 0.5, 0.2, back.c1);
            body.bx(0.0, 1.0, -0.35, 0.3, 0.2, 0.03, back.c2);
        }
        2 => {
            body.bx(0.0, 1.0, -0.16, 0.5, 0.85, 0.04, back.c1);
            body.bx(0.0, 1.42, -0.12, 0.54, 0.08, 0.08, back.c2);
        }
        3 => {
            for s in [-1.0f32, 1.0] {
                body.bxo(s * 0.45, 1.3, -0.2, 0.5, 0.7, 0.04, back.c1);
                body.bxo(s * 0.72, 1.12, -0.22, 0.32, 0.45, 0.03, back.c2);
            }
        }
        4 => {
            let fl = (t * 25.0).sin() * 0.04;
            for s in [-1.0f32, 1.0] {
                body.bxo(s * 0.12, 1.15, -0.22, 0.14, 0.5, 0.14, back.c1);
                body.bx(s * 0.12, 0.88, -0.22, 0.1, 0.06, 0.1, rgb(40, 40, 45));
                body.bx(s * 0.12, 0.76 - fl, -0.22, 0.07, 0.22 + fl, 0.07, Color::new(1.0, 0.6, 0.1, 0.85));
            }
        }
        5 => {
            body.bxo(0.0, 1.15, -0.25, 0.5, 0.55, 0.18, back.c1);
            body.bx(0.0, 1.15, -0.345, 0.3, 0.3, 0.01, back.c2);
        }
        _ => {}
    }
    // голова
    let hs = if skin.style == 3 { 1.25 } else { 1.0 };
    let head_h = 0.32 * hs;
    let hy = 1.62 + bob + (hs - 1.0) * 0.05;
    body.bx(0.0, 1.46 + bob, 0.0, 0.12, 0.08, 0.12, skin.c1);
    body.bxo(0.0, hy, 0.0, 0.32 * hs, head_h, 0.32 * hs, skin.c1);
    let fz = 0.16 * hs + 0.004;
    match skin.style {
        1 => {
            body.bx(0.0, hy + 0.02, fz, 0.28, 0.07, 0.012, skin.c2);
            body.bx(0.0, hy + head_h * 0.5 + 0.06, 0.0, 0.02, 0.12, 0.02, rgb(90, 90, 100));
            body.bx(0.0, hy + head_h * 0.5 + 0.13, 0.0, 0.05, 0.05, 0.05, rgb(255, 60, 60));
        }
        2 => {
            body.bx(-0.07, hy + 0.04, fz, 0.06, 0.05, 0.012, skin.c2);
            body.bx(0.07, hy + 0.04, fz, 0.06, 0.05, 0.012, skin.c2);
            body.bx(-0.09, hy - 0.05, fz, 0.06, 0.05, 0.012, shade(skin.c1, 0.6));
            body.bx(0.0, hy - 0.09, fz, 0.1, 0.02, 0.012, rgb(60, 20, 20));
        }
        3 => {
            body.bx(-0.09, hy + 0.01, fz, 0.1, 0.07, 0.012, skin.c2);
            body.bx(0.09, hy + 0.01, fz, 0.1, 0.07, 0.012, skin.c2);
            body.bx(0.0, hy - 0.1, fz, 0.05, 0.015, 0.012, shade(skin.c1, 0.5));
        }
        _ => {
            body.bx(-0.07, hy + 0.03, fz, 0.05, 0.05, 0.012, skin.c2);
            body.bx(0.07, hy + 0.03, fz, 0.05, 0.05, 0.012, skin.c2);
            body.bx(0.0, hy - 0.07, fz, 0.09, 0.02, 0.012, shade(skin.c1, 0.6));
        }
    }
    // головной убор
    let top = hy + head_h * 0.5;
    match hat.style {
        1 => {
            body.bxo(0.0, top + 0.04, 0.0, 0.36, 0.09, 0.36, hat.c1);
            body.bx(0.0, top + 0.01, 0.22, 0.3, 0.03, 0.14, hat.c2);
        }
        2 => {
            body.bx(0.0, top + 0.015, 0.0, 0.72, 0.03, 0.72, hat.c1);
            body.bxo(0.0, top + 0.12, 0.0, 0.32, 0.2, 0.32, hat.c1);
            body.bx(0.0, top + 0.06, 0.0, 0.34, 0.04, 0.34, hat.c2);
        }
        3 => {
            body.bx(0.0, top + 0.015, 0.0, 0.5, 0.03, 0.5, hat.c1);
            body.bxo(0.0, top + 0.22, 0.0, 0.3, 0.4, 0.3, hat.c1);
            body.bx(0.0, top + 0.07, 0.0, 0.31, 0.06, 0.31, hat.c2);
        }
        4 => {
            body.bxo(0.0, top + 0.03, 0.0, 0.4, 0.26, 0.4, hat.c1);
            body.bx(0.0, top - 0.03, 0.2, 0.34, 0.08, 0.02, rgb(30, 30, 40));
        }
        5 => {
            body.bxo(0.0, top + 0.05, 0.0, 0.36, 0.1, 0.36, hat.c1);
            for (dx, dz) in [(-0.14f32, -0.14f32), (0.14, -0.14), (-0.14, 0.14), (0.14, 0.14)] {
                body.bx(dx, top + 0.14, dz, 0.05, 0.12, 0.05, hat.c1);
            }
            body.bx(0.0, top + 0.06, 0.185, 0.06, 0.06, 0.02, hat.c2);
        }
        6 => {
            body.bxo(0.0, top + 0.1, 0.0, 0.42, 0.18, 0.42, hat.c1);
            body.bx(0.0, top + 0.2, 0.0, 0.34, 0.03, 0.34, hat.c2);
            body.bxo(0.0, top + 0.27, -0.2, 0.34, 0.3, 0.12, hat.c1);
        }
        7 => {
            body.bxo(0.0, top + 0.12, 0.0, 0.3, 0.22, 0.34, hat.c1);
            body.bxo(0.0, top + 0.28, 0.1, 0.18, 0.18, 0.18, hat.c1);
            body.bx(0.0, top + 0.26, 0.22, 0.12, 0.04, 0.1, hat.c2);
        }
        8 => {
            body.bxo(0.0, top + 0.12, 0.0, 0.34, 0.24, 0.34, hat.c1);
            body.bx(0.0, top + 0.25, 0.0, 0.4, 0.03, 0.4, hat.c2);
        }
        _ => {}
    }
    // левая рука вдоль тела
    {
        let shoulder = body.at(-0.32, 1.38 + bob, 0.0);
        let arm = Frame { o: shoulder, r: f, u: -r, f: -Vec3::Y, s: 1.0 };
        arm.bxo(0.0, 0.0, 0.27, 0.13, 0.13, 0.54, shirt.c1);
        arm.bx(0.0, 0.0, 0.53, 0.14, 0.14, 0.03, shirt.c2);
        let hand = Frame { o: shoulder - Vec3::Y * 0.56, r: f, u: -r, f: -Vec3::Y, s: 1.0 };
        draw_hand(&hand, glove, -1.0);
    }
    // правая рука с ножом вперёд
    {
        let shoulder = body.at(0.32, 1.38 + bob, 0.02);
        let fa = (f * 0.9 - Vec3::Y * 0.35).normalize();
        let ra = r;
        let ua = ra.cross(fa);
        let arm = Frame { o: shoulder, r: ra, u: ua, f: fa, s: 1.0 };
        arm.bxo(0.0, 0.0, 0.28, 0.13, 0.13, 0.56, shirt.c1);
        arm.bx(0.0, 0.0, 0.54, 0.14, 0.14, 0.03, shirt.c2);
        let wrist = shoulder + fa * 0.56;
        let hand = Frame { o: wrist, r: ra, u: ua, f: fa, s: 1.0 };
        draw_hand(&hand, glove, 1.0);
        // нож смотрит вперёд и немного вверх
        let kf = (f * 0.95 + Vec3::Y * 0.25).normalize();
        let ku = ra.cross(kf);
        let kfr = Frame { o: hand.at(0.0, 0.01, 0.17), r: ra, u: ku, f: kf, s: 1.0 };
        draw_knife(&kfr, knife);
    }
}

// --------- Годзилла ---------

fn draw_godzilla(g: &Godzilla, t: f32) {
    let f = vec3(g.yaw.cos(), 0.0, g.yaw.sin());
    let r = f.cross(Vec3::Y);
    let fr = Frame { o: g.pos, r, u: Vec3::Y, f, s: 1.0 };
    let body = rgb(55, 105, 65);
    let dark = rgb(35, 70, 45);
    let light = rgb(120, 160, 105);
    let spike = rgb(110, 210, 255);
    let open = if g.state == 0 { (g.t / 1.8).min(1.0) } else if g.state == 1 { 1.0 } else { 0.0 };
    // ноги и ступни
    for s in [-1.0f32, 1.0] {
        fr.bxo(s * 3.5, 5.0, 0.0, 3.6, 10.0, 4.5, body);
        fr.bxo(s * 3.5, 0.6, 1.4, 4.0, 1.2, 6.0, dark);
        for c in 0..3 {
            fr.bx(s * 3.5 + (c as f32 - 1.0) * 1.2, 0.5, 4.6, 0.8, 0.8, 0.8, rgb(230, 230, 220));
        }
    }
    // туловище и живот
    fr.bxo(0.0, 16.0, -0.5, 10.0, 12.0, 8.0, body);
    fr.bx(0.0, 15.0, 3.6, 7.0, 9.0, 0.8, light);
    // хвост (покачивается)
    for j in 0..6 {
        let jf = j as f32;
        let sway = (t * 1.5 + jf * 0.6).sin() * 0.7 * jf * 0.4;
        fr.bxo(sway, 9.0 - jf * 0.35, -5.5 - jf * 4.0, 5.0 - jf * 0.7, 4.5 - jf * 0.65, 5.0, if j % 2 == 0 { body } else { dark });
    }
    // руки
    for s in [-1.0f32, 1.0] {
        fr.bxo(s * 5.8, 17.5, 3.2, 2.0, 4.5, 2.0, body);
        fr.bx(s * 5.8, 15.0, 4.2, 1.4, 1.2, 1.6, rgb(230, 230, 220));
    }
    // шея, голова, пасть
    fr.bxo(0.0, 23.5, 2.5, 4.2, 4.2, 4.2, body);
    fr.bxo(0.0, 25.6, 5.5, 5.0, 3.4, 7.0, body);
    fr.bxo(0.0, 23.7 - open * 1.4, 5.8, 4.4, 1.2, 6.0, dark);
    for k in 0..4 {
        let x = -1.5 + k as f32 * 1.0;
        fr.bx(x, 24.0 - open * 1.4, 8.5, 0.35, 0.7, 0.35, WHITE);
        fr.bx(x, 24.6, 8.5, 0.35, 0.7, 0.35, WHITE);
    }
    // глаза
    for s in [-1.0f32, 1.0] {
        fr.bx(s * 1.7, 26.6, 8.9, 0.9, 0.6, 0.3, rgb(255, 230, 40));
    }
    // шипы на спине
    for k in 0..6 {
        let kf = k as f32;
        let h = 2.6 - kf * 0.25;
        fr.bxo(0.0, 22.0 + h * 0.5, 2.5 - kf * 2.2, 0.7, h, 1.3, spike);
    }
    // свечение пасти и луч
    if g.state != 2 {
        let rad = if g.state == 0 { 0.3 + g.t / 1.8 * 1.7 } else { 2.0 };
        draw_sphere(g.mouth, rad, None, Color::new(1.0, 0.15, 0.1, 0.8));
        draw_sphere(g.mouth, rad * 0.5, None, Color::new(1.0, 1.0, 0.9, 0.9));
    }
    if g.beam {
        let d = g.beam_end - g.mouth;
        let len = d.length();
        if len > 0.1 {
            let dir = d / len;
            let rr = if dir.cross(Vec3::Y).length() > 0.01 { dir.cross(Vec3::Y).normalize() } else { Vec3::X };
            let uu = rr.cross(dir);
            let ctr = g.mouth + d * 0.5;
            let wob = 1.0 + (t * 40.0).sin() * 0.08;
            obox_b(ctr, rr, uu, dir, vec3(1.5 * wob, 1.5 * wob, len), Color::new(1.0, 0.1, 0.1, 0.35));
            obox_b(ctr, rr, uu, dir, vec3(0.6, 0.6, len), Color::new(1.0, 0.95, 0.9, 0.9));
            draw_sphere(g.beam_end, 1.6 * wob, None, Color::new(1.0, 0.5, 0.1, 0.7));
        }
    }
}

fn draw_prop(pr: &Prop) {
    let p = pr.pos;
    match pr.kind {
        PKind::Toilet => {
            draw_cube(p + vec3(0.0, -0.2, 0.0), vec3(0.8, 0.6, 0.8), None, WHITE);
            draw_cube(p + vec3(0.0, 0.3, -0.3), vec3(0.7, 0.7, 0.25), None, LIGHTGRAY);
            draw_cube_wires(p, vec3(0.8, 1.0, 0.8), GRAY);
        }
        PKind::Piano => {
            draw_cube(p, vec3(1.8, 1.1, 1.0), None, rgb(20, 20, 25));
            draw_cube(p + vec3(0.0, 0.56, 0.3), vec3(1.6, 0.04, 0.3), None, WHITE);
        }
        PKind::Duck => {
            draw_sphere(p, 0.38, None, YELLOW);
            draw_sphere(p + vec3(0.0, 0.4, 0.2), 0.22, None, YELLOW);
            draw_cube(p + vec3(0.0, 0.38, 0.42), vec3(0.2, 0.08, 0.18), None, ORANGE);
        }
        PKind::Crate => {
            draw_cube(p, vec3(0.7, 0.7, 0.7), None, rgb(175, 125, 70));
            draw_cube_wires(p, vec3(0.7, 0.7, 0.7), rgb(80, 50, 25));
            draw_cube(p, vec3(0.72, 0.1, 0.72), None, rgb(120, 80, 45));
        }
        PKind::Meteor => {
            draw_sphere(p, 0.7, None, rgb(255, 120, 30));
            draw_sphere(p, 0.4, None, rgb(255, 230, 120));
            let d = pr.vel.normalize_or_zero();
            draw_line_3d(p, p - d * 5.0, ORANGE);
            draw_line_3d(p + vec3(0.2, 0.0, 0.0), p - d * 4.0, RED);
        }
    }
}

// ============================ ОТРИСОВКА ИГРЫ ============================

impl Game {
    fn draw(&self, ui: &Ui, prof: &Profile, cat: &Catalog) {
        let sky = if self.ev == Ev::Blackout { rgb(15, 15, 30) } else { rgb(130, 190, 255) };
        clear_background(sky);
        let sh = self.shake;
        let jit = if sh > 0.001 {
            vec3(rand::gen_range(-sh, sh), rand::gen_range(-sh, sh), rand::gen_range(-sh, sh)) * 0.25
        } else {
            Vec3::ZERO
        };
        let eye = self.pos + vec3(0.0, 0.7 - self.dip, 0.0) + jit;
        let look = vec3(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        );
        set_camera(&Camera3D {
            position: eye,
            target: eye + look,
            up: Vec3::Y,
            fovy: self.fov.to_radians(),
            ..Default::default()
        });

        let xray = self.ev == Ev::XRay;
        for p in self.plats.iter().filter(|p| !p.gone) {
            draw_platform(p);
            if xray && p.bomb {
                draw_cube(p.pos, p.size * 1.03, None, Color::new(1.0, 0.1, 0.1, 0.55));
                draw_cube_wires(p.pos, p.size * 1.04, RED);
            }
            if let Some(f) = p.fuse {
                if ((f * 12.0) as i32) % 2 == 0 {
                    let c = if p.bomb { Color::new(1.0, 0.0, 0.0, 0.65) } else { Color::new(1.0, 0.7, 0.0, 0.55) };
                    draw_cube(p.pos, p.size * 1.03, None, c);
                }
            }
        }
        for pr in &self.props {
            draw_prop(pr);
        }
        if let Some(g) = &self.gz {
            draw_godzilla(g, self.time);
        }
        for (c, t) in &self.explosions {
            draw_sphere(*c, 6.0 * (1.0 - t / 0.5) + 0.5, None, Color::new(1.0, 0.5, 0.0, 0.6));
        }

        self.draw_hands(eye, look, &cat.gloves[prof.glove], &cat.knives[prof.knife], &cat.outfits[2][prof.eq[2]]);

        // --- HUD ---
        set_default_camera();
        let sw = screen_width();
        let sh_ = screen_height();
        if self.ev == Ev::Blackout {
            draw_rectangle(0.0, 0.0, sw, sh_, Color::new(0.0, 0.0, 0.05, 0.55));
        }
        ui.shadow(
            &format!("Дистанция: {:.0} м     Монеты: {}", -self.pos.z, prof.coins),
            20.0,
            32.0,
            28,
            WHITE,
        );
        let (lv, cur, need) = level_of(prof.xp);
        ui.shadow(&format!("Уровень {}   {}/{} XP", lv, cur, need), 20.0, 62.0, 22, rgb(180, 255, 190));
        draw_rectangle(20.0, 70.0, 260.0, 14.0, Color::new(0.0, 0.0, 0.0, 0.5));
        draw_rectangle(20.0, 70.0, 260.0 * cur as f32 / need as f32, 14.0, rgb(90, 220, 120));
        draw_rectangle_lines(20.0, 70.0, 260.0, 14.0, 2.0, WHITE);
        let diff_n = (self.world - 1) + (self.run_idx as u32 / 25) + 1;
        ui.shadow(
            &format!("Мир {}   Сложность: {}   Чекпоинт: {}", self.world, diff_n, self.cp_idx),
            20.0,
            110.0,
            20,
            rgb(255, 230, 150),
        );

        if self.ev != Ev::None {
            ui.shadow_center(
                &format!("{} ({:.0} с)", self.ev.name(), self.ev_left),
                sw / 2.0,
                40.0,
                30,
                rgb(255, 90, 90),
            );
        }
        if self.banner_t > 0.0 {
            ui.shadow_center(&self.banner, sw / 2.0, 150.0, 56, rgb(255, 170, 40));
        }
        if self.ev == Ev::Wind {
            let fh = vec3(self.yaw.cos(), 0.0, self.yaw.sin());
            let rh = fh.cross(Vec3::Y);
            let ax = self.wind.dot(rh);
            let ay = -self.wind.dot(fh);
            let ox = sw - 90.0;
            let oy = 100.0;
            draw_circle_lines(ox, oy, 40.0, 2.0, WHITE);
            draw_line(ox, oy, ox + ax * 36.0, oy + ay * 36.0, 4.0, SKYBLUE);
            ui.center("ВЕТЕР", ox, oy + 64.0, 20, WHITE);
        }
        if let Some(g) = &self.gz {
            let msg = if g.state == 0 { "ГОДЗИЛЛА ЗАРЯЖАЕТ ЛАЗЕР — БЕГИ!" } else if g.state == 1 { "ЛАЗЕР!!! УКЛОНЯЙСЯ!" } else { "Годзилла перезаряжается..." };
            ui.shadow_center(msg, sw / 2.0, sh_ - 60.0, 30, rgb(255, 80, 80));
        }
        ui.shadow(
            "ЛКМ — удар | Shift — бег | Space x2 — прыжок | Esc — меню",
            20.0,
            sh_ - 16.0,
            20,
            WHITE,
        );
        draw_rectangle(sw / 2.0 - 2.0, sh_ / 2.0 - 2.0, 4.0, 4.0, WHITE);
    }

    fn draw_hands(&self, eye: Vec3, look: Vec3, glove: &Item, knife: &Item, shirt: &Item) {
        let f = look.normalize();
        let r = f.cross(Vec3::Y).normalize_or_zero();
        let u = r.cross(f);
        let ap = if self.att_t > 0.0 { 1.0 - self.att_t / 0.35 } else { 0.0 };
        let sw = (ap * PI).sin();
        let bob_y = self.bob_t.sin() * 0.012;
        let bob_x = (self.bob_t * 0.5).cos() * 0.012;
        let air = -(self.vel.y * 0.004).clamp(-0.05, 0.05);

        // правая рука с ножом
        {
            let ang = sw * 0.9;
            let base = eye
                + r * (0.26 + bob_x - sw * 0.18)
                + u * (-0.25 + bob_y + air + sw * 0.04)
                + f * (0.62 + sw * 0.3);
            let fa = (f * ang.cos() - r * ang.sin() + u * 0.12 - r * 0.08).normalize();
            let ra = fa.cross(u).normalize_or_zero();
            let ua = ra.cross(fa);
            let arm = Frame { o: base, r: ra, u: ua, f: fa, s: 1.0 };
            arm.bx(0.0, 0.0, -0.35, 0.15, 0.15, 0.7, shirt.c1);
            arm.bx(0.0, 0.0, -0.03, 0.165, 0.165, 0.05, shirt.c2);
            draw_hand(&arm, glove, 1.0);
            let kfr = Frame { o: arm.at(0.0, 0.012, 0.17), r: ra, u: ua, f: fa, s: 1.0 };
            draw_knife(&kfr, knife);
        }
        // левая рука
        {
            let base = eye + r * (-0.27 - bob_x) + u * (-0.27 - bob_y + air) + f * 0.6;
            let fa = (f + r * 0.12 + u * 0.14).normalize();
            let ra = fa.cross(u).normalize_or_zero();
            let ua = ra.cross(fa);
            let arm = Frame { o: base, r: ra, u: ua, f: fa, s: 1.0 };
            arm.bx(0.0, 0.0, -0.35, 0.15, 0.15, 0.7, shirt.c1);
            arm.bx(0.0, 0.0, -0.03, 0.165, 0.165, 0.05, shirt.c2);
            draw_hand(&arm, glove, -1.0);
        }
    }
}

// ============================ МЕНЮ ============================

#[derive(PartialEq, Clone, Copy)]
enum Screen {
    Main,
    Cases,
    Inventory,
    Shop,
}

#[derive(PartialEq)]
enum MenuAction {
    None,
    Play(bool), // true = продолжить, false = новая игра
    Quit,
}

#[derive(Clone, Copy)]
enum CardKind {
    Glove,
    Knife,
    Outfit(usize),
}

const STRIP_LEN: usize = 50;
const WIN_IDX: usize = 42;
const CW: f32 = 150.0;
const PITCH: f32 = 160.0;
const STRIP_Y: f32 = 385.0;
const BG: Color = Color::new(0.047, 0.055, 0.102, 1.0);

// сетка карточек
const GX: f32 = 30.0;
const GY: f32 = 150.0;
const GCW: f32 = 140.0;
const GCH: f32 = 160.0;
const GGAP: f32 = 10.0;

fn grid_pos(i: usize) -> (f32, f32) {
    let col = (i % 5) as f32;
    let row = (i / 5) as f32;
    (GX + col * (GCW + GGAP), GY + row * (GCH + GGAP))
}

fn grid_hit(m: Vec2, n: usize) -> Option<usize> {
    for i in 0..n {
        let (x, y) = grid_pos(i);
        if m.x >= x && m.x <= x + GCW && m.y >= y && m.y <= y + GCH {
            return Some(i);
        }
    }
    None
}

struct Roll {
    case_idx: usize,
    kind: usize,
    strip: Vec<usize>,
    t: f32,
    dur: f32,
    jitter: f32,
    finished: bool,
    dup: bool,
    refund: u32,
}

struct Menu {
    screen: Screen,
    tab: usize,  // инвентарь: 0 перчатки, 1 ножи
    ctab: usize, // кейсы: 0 перчатки, 1 ножи
    stab: usize, // магазин: слот одежды
    roll: Option<Roll>,
    t: f32,
    nav: Nav,
    msg: String,
    msg_t: f32,
    save_str: String,
}

impl Menu {
    fn new() -> Self {
        Menu {
            screen: Screen::Main,
            tab: 0,
            ctab: 0,
            stab: 0,
            roll: None,
            t: 0.0,
            nav: Nav::new(),
            msg: String::new(),
            msg_t: 0.0,
            save_str: save_path().display().to_string(),
        }
    }
    fn say(&mut self, s: &str) {
        self.msg = s.to_string();
        self.msg_t = 2.5;
    }
}

fn goto(menu: &mut Menu, s: Screen) {
    menu.screen = s;
    menu.nav.reset();
}

fn start_roll(case_idx: usize, prof: &mut Profile, cat: &Catalog) -> Option<Roll> {
    let case = &cat.cases[case_idx];
    if prof.coins < case.price {
        return None;
    }
    prof.coins -= case.price;
    prof.opened += 1;
    let list = if case.kind == 0 { &cat.gloves } else { &cat.knives };
    let strip: Vec<usize> = (0..STRIP_LEN).map(|_| roll_item(list, &case.w)).collect();
    let win = strip[WIN_IDX];
    let owned = if case.kind == 0 { &mut prof.own_gloves } else { &mut prof.own_knives };
    let dup = owned.contains(&win);
    let mut refund = 0;
    if dup {
        refund = case.price * 2 / 5;
    } else {
        owned.push(win);
    }
    prof.coins += refund;
    prof.save();
    Some(Roll {
        case_idx,
        kind: case.kind,
        strip,
        t: 0.0,
        dur: 5.5,
        jitter: rand::gen_range(-55.0f32, 55.0),
        finished: false,
        dup,
        refund,
    })
}

fn draw_bg(t: f32) {
    for i in 0..36 {
        let k = i as f32 / 36.0;
        draw_rectangle(0.0, k * H, W, H / 36.0 + 1.0, Color::new(0.05 + 0.10 * k, 0.06 + 0.05 * k, 0.16 + 0.20 * k, 1.0));
    }
    for i in 0..20 {
        let s = i as f32 * 1.7;
        let x = W * 0.5 + (t * 0.15 + s).sin() * W * 0.48;
        let y = H * 0.5 + (t * 0.11 + s * 1.3).cos() * H * 0.48;
        let sz = 24.0 + (i % 4) as f32 * 16.0;
        let col = Color::new(0.4 + 0.6 * ((s * 2.0).sin() * 0.5 + 0.5), 0.5, 0.9, 0.12);
        draw_rectangle_ex(x, y, sz, sz, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: t * 0.4 + s, color: col });
    }
}

/// 3D-предпросмотр персонажа. shift сдвигает его вправо.
fn draw_char_view(cat: &Catalog, look: &Look, t: f32, shift: f32) {
    set_camera(&Camera3D {
        position: vec3(0.0, 1.35, 4.6),
        target: vec3(-shift, 1.0, 0.0),
        up: Vec3::Y,
        fovy: 40f32.to_radians(),
        ..Default::default()
    });
    draw_cube(vec3(0.0, -0.06, 0.0), vec3(2.2, 0.12, 2.2), None, rgb(30, 34, 62));
    draw_cube_wires(vec3(0.0, -0.06, 0.0), vec3(2.2, 0.12, 2.2), rgb(120, 140, 255));
    let yaw = PI / 2.0 + (t * 0.6).sin() * 0.9;
    draw_character(cat, look, vec3(0.0, 0.0, 0.0), yaw, t);
    set_default_camera();
}

fn draw_icon(knife: bool, it: &Item, cx: f32, cy: f32, s: f32) {
    if knife {
        let l = s * it.len * 1.3;
        let w = s * it.wid * 3.0;
        draw_rectangle(cx - s * 0.08, cy + s * 0.12, s * 0.16, s * 0.45, it.c2);
        draw_rectangle(cx - s * 0.22, cy + s * 0.06, s * 0.44, s * 0.07, rgb(130, 130, 135));
        draw_triangle(vec2(cx - w, cy + s * 0.06), vec2(cx + w, cy + s * 0.06), vec2(cx, cy + s * 0.06 - l), it.c1);
    } else {
        draw_rectangle(cx - s * 0.4, cy - s * 0.3, s * 0.8, s * 0.65, it.c1);
        for i in 0..4 {
            draw_rectangle(cx - s * 0.4 + i as f32 * s * 0.2 + 1.0, cy - s * 0.55, s * 0.18, s * 0.28, it.c1);
        }
        draw_rectangle(cx - s * 0.56, cy - s * 0.1, s * 0.18, s * 0.32, it.c1);
        draw_rectangle(cx - s * 0.46, cy + s * 0.35, s * 0.92, s * 0.2, it.c2);
    }
}

fn draw_outfit_icon(slot: usize, it: &Item, cx: f32, cy: f32, s: f32) {
    match slot {
        0 => {
            draw_rectangle(cx - s * 0.3, cy - s * 0.5, s * 0.6, s * 0.6, it.c1);
            draw_rectangle(cx - s * 0.2, cy - s * 0.3, s * 0.1, s * 0.12, it.c2);
            draw_rectangle(cx + s * 0.1, cy - s * 0.3, s * 0.1, s * 0.12, it.c2);
            draw_rectangle(cx - s * 0.36, cy + s * 0.15, s * 0.72, s * 0.4, shade(it.c1, 0.8));
        }
        1 => {
            if it.style == 0 {
                draw_rectangle_lines(cx - s * 0.3, cy - s * 0.3, s * 0.6, s * 0.6, 3.0, GRAY);
            } else {
                draw_rectangle(cx - s * 0.42, cy + s * 0.1, s * 0.84, s * 0.12, it.c2);
                draw_rectangle(cx - s * 0.26, cy - s * 0.28, s * 0.52, s * 0.4, it.c1);
            }
        }
        2 => {
            draw_rectangle(cx - s * 0.28, cy - s * 0.4, s * 0.56, s * 0.8, it.c1);
            draw_rectangle(cx - s * 0.5, cy - s * 0.4, s * 0.22, s * 0.5, shade(it.c1, 0.85));
            draw_rectangle(cx + s * 0.28, cy - s * 0.4, s * 0.22, s * 0.5, shade(it.c1, 0.85));
            draw_rectangle(cx - s * 0.28, cy - s * 0.05, s * 0.56, s * 0.08, it.c2);
        }
        3 => {
            draw_rectangle(cx - s * 0.32, cy - s * 0.45, s * 0.64, s * 0.2, it.c1);
            draw_rectangle(cx - s * 0.32, cy - s * 0.25, s * 0.26, s * 0.7, it.c1);
            draw_rectangle(cx + s * 0.06, cy - s * 0.25, s * 0.26, s * 0.7, it.c1);
            draw_rectangle(cx - s * 0.32, cy - s * 0.1, s * 0.64, s * 0.05, it.c2);
        }
        4 => {
            draw_rectangle(cx - s * 0.5, cy, s * 0.42, s * 0.3, it.c1);
            draw_rectangle(cx + s * 0.08, cy, s * 0.42, s * 0.3, it.c1);
            draw_rectangle(cx - s * 0.5, cy + s * 0.28, s * 0.42, s * 0.07, it.c2);
            draw_rectangle(cx + s * 0.08, cy + s * 0.28, s * 0.42, s * 0.07, it.c2);
        }
        _ => {
            if it.style == 0 {
                draw_rectangle_lines(cx - s * 0.3, cy - s * 0.3, s * 0.6, s * 0.6, 3.0, GRAY);
            } else if it.style == 3 {
                draw_rectangle(cx - s * 0.55, cy - s * 0.35, s * 0.45, s * 0.7, it.c1);
                draw_rectangle(cx + s * 0.1, cy - s * 0.35, s * 0.45, s * 0.7, it.c1);
                draw_rectangle(cx - s * 0.08, cy - s * 0.2, s * 0.16, s * 0.5, it.c2);
            } else {
                draw_rectangle(cx - s * 0.3, cy - s * 0.4, s * 0.6, s * 0.8, it.c1);
                draw_rectangle(cx - s * 0.18, cy - s * 0.2, s * 0.36, s * 0.4, it.c2);
            }
        }
    }
}

fn draw_card(
    ui: &Ui,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    it: &Item,
    kind: CardKind,
    owned: bool,
    equipped: bool,
    hover: bool,
    price: Option<u32>,
) {
    let rc = rarity_color(it.rarity);
    draw_rectangle(x, y, w, h, if hover { rgb(48, 56, 100) } else { rgb(24, 28, 48) });
    draw_rectangle(x, y, w, h - 8.0, Color::new(rc.r, rc.g, rc.b, 0.12));
    draw_rectangle(x, y + h - 8.0, w, 8.0, rc);
    let (icx, icy) = (x + w / 2.0, y + h * 0.40);
    match kind {
        CardKind::Glove => draw_icon(false, it, icx, icy, w * 0.42),
        CardKind::Knife => draw_icon(true, it, icx, icy, w * 0.42),
        CardKind::Outfit(slot) => draw_outfit_icon(slot, it, icx, icy, w * 0.5),
    }
    let ny = if price.is_some() && !owned { y + h - 34.0 } else { y + h - 18.0 };
    if owned || price.is_some() {
        ui.center(it.name, x + w / 2.0, ny, 17, WHITE);
    }
    if let Some(p) = price {
        if !owned {
            ui.center(&format!("{} монет", p), x + w / 2.0, y + h - 14.0, 17, rgb(255, 215, 60));
        }
    } else if !owned {
        draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.75));
        ui.center("?", x + w / 2.0, y + h * 0.58, 64, GRAY);
    }
    let bw = if equipped { 4.0 } else if hover { 3.0 } else { 2.0 };
    draw_rectangle_lines(x, y, w, h, bw, if equipped { rgb(90, 255, 130) } else if hover { WHITE } else { rc });
    if equipped {
        ui.center("НАДЕТО", x + w / 2.0, y + 22.0, 17, rgb(90, 255, 130));
    }
}

fn draw_chest(cx: f32, cy: f32, color: Color) {
    draw_rectangle(cx - 55.0, cy - 5.0, 110.0, 55.0, color);
    draw_rectangle(cx - 60.0, cy - 30.0, 120.0, 28.0, shade(color, 0.7));
    draw_rectangle(cx - 9.0, cy - 12.0, 18.0, 24.0, rgb(255, 210, 70));
    draw_rectangle_lines(cx - 60.0, cy - 30.0, 120.0, 80.0, 3.0, WHITE);
}

fn header(ui: &Ui, menu: &mut Menu, prof: &Profile, title: &str, can_back: bool) {
    if button(ui, &mut menu.nav, 30.0, 25.0, 170.0, 50.0, "← НАЗАД", can_back) {
        goto(menu, Screen::Main);
    }
    ui.shadow_center(title, W / 2.0, 70.0, 50, rgb(255, 215, 60));
    let coins = format!("Монеты: {}", prof.coins);
    ui.shadow(&coins, W - 30.0 - ui.width(&coins, 30), 58.0, 30, rgb(255, 215, 60));
    if menu.msg_t > 0.0 {
        ui.shadow_center(&menu.msg.clone(), W / 2.0, 704.0, 24, rgb(255, 230, 150));
    }
}

fn menu_frame(ui: &Ui, menu: &mut Menu, prof: &mut Profile, cat: &Catalog, dt: f32) -> MenuAction {
    menu.t += dt;
    menu.msg_t -= dt;
    menu.nav.begin();
    let rolling = menu.roll.as_ref().map_or(false, |r| !r.finished);
    if is_key_pressed(KeyCode::Escape) {
        if menu.screen == Screen::Main {
            return MenuAction::Quit;
        } else if !rolling {
            goto(menu, Screen::Main);
        }
    }
    match menu.screen {
        Screen::Main => main_screen(ui, menu, prof, cat),
        Screen::Cases => {
            cases_screen(ui, menu, prof, cat, dt);
            MenuAction::None
        }
        Screen::Inventory => {
            inventory_screen(ui, menu, prof, cat);
            MenuAction::None
        }
        Screen::Shop => {
            shop_screen(ui, menu, prof, cat);
            MenuAction::None
        }
    }
}

fn main_screen(ui: &Ui, menu: &mut Menu, prof: &mut Profile, cat: &Catalog) -> MenuAction {
    let look = Look::from_profile(prof);
    draw_bg(menu.t);
    draw_char_view(cat, &look, menu.t, 1.45);

    // заголовок
    let pulse = 1.0 + (menu.t * 2.0).sin() * 0.02;
    ui.text(GAME_TITLE, 66.0, 135.0, (74.0 * pulse) as u16, Color::new(0.0, 0.0, 0.0, 0.6));
    ui.text(GAME_TITLE, 60.0, 130.0, (74.0 * pulse) as u16, rgb(255, 215, 60));
    ui.text("хаотичный паркур с ивентами", 64.0, 168.0, 26, rgb(190, 200, 255));

    // уровень и монеты
    let (lv, cur, need) = level_of(prof.xp);
    ui.shadow(&format!("Уровень {}", lv), 30.0, 36.0, 28, rgb(180, 255, 190));
    draw_rectangle(30.0, 46.0, 240.0, 14.0, Color::new(0.0, 0.0, 0.0, 0.5));
    draw_rectangle(30.0, 46.0, 240.0 * cur as f32 / need as f32, 14.0, rgb(90, 220, 120));
    draw_rectangle_lines(30.0, 46.0, 240.0, 14.0, 2.0, WHITE);
    ui.shadow(&format!("{}/{} XP", cur, need), 280.0, 60.0, 18, WHITE);
    let coins = format!("Монеты: {}", prof.coins);
    ui.shadow(&coins, W - 30.0 - ui.width(&coins, 30), 40.0, 30, rgb(255, 215, 60));

    // кнопки
    let mut act = MenuAction::None;
    let has_prog = prof.cp_idx > 0 || prof.world > 1;
    let bx = 70.0;
    let mut y = 225.0;
    let label = if has_prog { "ПРОДОЛЖИТЬ" } else { "ИГРАТЬ" };
    if button(ui, &mut menu.nav, bx, y, 360.0, 56.0, label, true) {
        act = MenuAction::Play(true);
    }
    if has_prog {
        y += 66.0;
        if button(ui, &mut menu.nav, bx, y, 360.0, 56.0, "НОВАЯ ИГРА", true) {
            act = MenuAction::Play(false);
        }
    }
    y += 66.0;
    if button(ui, &mut menu.nav, bx, y, 360.0, 56.0, "КЕЙСЫ", true) {
        goto(menu, Screen::Cases);
    }
    y += 66.0;
    if button(ui, &mut menu.nav, bx, y, 360.0, 56.0, "ИНВЕНТАРЬ", true) {
        goto(menu, Screen::Inventory);
    }
    y += 66.0;
    if button(ui, &mut menu.nav, bx, y, 360.0, 56.0, "МАГАЗИН ОДЕЖДЫ", true) {
        goto(menu, Screen::Shop);
    }
    y += 66.0;
    if button(ui, &mut menu.nav, bx, y, 360.0, 56.0, "ВЫХОД", true) {
        act = MenuAction::Quit;
    }

    // информация
    ui.shadow_center(
        &format!("Мир {}   •   Рекорд: {:.0} м", prof.world, prof.best),
        960.0,
        640.0,
        24,
        rgb(190, 200, 255),
    );
    ui.shadow("↑ ↓ Enter — выбор с клавиатуры", 64.0, 700.0, 18, rgb(150, 160, 210));
    if prof.save_failed.get() {
        ui.shadow("Не удалось сохранить прогресс!", W - 380.0, 700.0, 20, rgb(255, 90, 90));
    } else {
        ui.text(&format!("Сохранение: {}", menu.save_str), 64.0, 678.0, 14, rgb(110, 120, 170));
    }
    act
}

fn cases_screen(ui: &Ui, menu: &mut Menu, prof: &mut Profile, cat: &Catalog, dt: f32) {
    clear_background(BG);
    let rolling = menu.roll.as_ref().map_or(false, |r| !r.finished);
    header(ui, menu, prof, "КЕЙСЫ", !rolling);
    if menu.screen != Screen::Cases {
        return;
    }
    if button(ui, &mut menu.nav, W / 2.0 - 230.0, 95.0, 220.0, 42.0, "ПЕРЧАТКИ", !rolling && menu.ctab != 0) {
        menu.ctab = 0;
    }
    if button(ui, &mut menu.nav, W / 2.0 + 10.0, 95.0, 220.0, 42.0, "НОЖИ", !rolling && menu.ctab != 1) {
        menu.ctab = 1;
    }

    // кейсы выбранного вида
    let ids: Vec<usize> = (0..cat.cases.len()).filter(|&i| cat.cases[i].kind == menu.ctab).collect();
    let mut want: Option<usize> = None;
    for (k, &ci) in ids.iter().enumerate() {
        let c = &cat.cases[ci];
        let x = 80.0 + k as f32 * 380.0;
        let total: f32 = c.w.iter().sum();
        draw_rectangle(x, 150.0, 360.0, 205.0, rgb(20, 24, 44));
        draw_rectangle_lines(x, 150.0, 360.0, 205.0, 2.0, c.color);
        draw_chest(x + 180.0, 205.0, c.color);
        ui.center(c.name, x + 180.0, 282.0, 24, WHITE);
        ui.center(
            &format!("Цена: {}   •   Легенд.: {:.1}%", c.price, c.w[3] / total * 100.0),
            x + 180.0,
            304.0,
            17,
            rgb(255, 215, 60),
        );
        if button(ui, &mut menu.nav, x + 80.0, 314.0, 200.0, 34.0, "ОТКРЫТЬ", !rolling && prof.coins >= c.price) {
            want = Some(ci);
        }
    }
    if let Some(ci) = want {
        menu.roll = start_roll(ci, prof, cat);
    }

    // лента
    draw_rectangle(40.0, STRIP_Y - 4.0, 1200.0, 178.0, rgb(14, 17, 32));
    if let Some(roll) = menu.roll.as_mut() {
        if !roll.finished {
            roll.t += dt;
            if roll.t >= roll.dur {
                roll.t = roll.dur;
                roll.finished = true;
            }
        }
        let p = (roll.t / roll.dur).min(1.0);
        let e = 1.0 - (1.0 - p).powi(4);
        let knife = roll.kind == 1;
        let list = if knife { &cat.knives } else { &cat.gloves };
        let target = WIN_IDX as f32 * PITCH + CW / 2.0 + roll.jitter;
        let scroll = target * e;
        for (i, &idx) in roll.strip.iter().enumerate() {
            let x = W / 2.0 - scroll + i as f32 * PITCH;
            if x > W || x + CW < 0.0 {
                continue;
            }
            let kind = if knife { CardKind::Knife } else { CardKind::Glove };
            draw_card(ui, x, STRIP_Y, CW, 170.0, &list[idx], kind, true, false, false, None);
        }
        draw_rectangle(0.0, STRIP_Y - 6.0, 40.0, 182.0, BG);
        draw_rectangle(W - 40.0, STRIP_Y - 6.0, 40.0, 182.0, BG);
        draw_rectangle(W / 2.0 - 2.0, STRIP_Y - 10.0, 4.0, 190.0, rgb(255, 220, 60));
        draw_triangle(
            vec2(W / 2.0 - 12.0, STRIP_Y - 14.0),
            vec2(W / 2.0 + 12.0, STRIP_Y - 14.0),
            vec2(W / 2.0, STRIP_Y + 4.0),
            rgb(255, 220, 60),
        );
    } else {
        ui.center("Выбери кейс и нажми «ОТКРЫТЬ»", W / 2.0, STRIP_Y + 95.0, 28, GRAY);
    }
    draw_rectangle_lines(40.0, STRIP_Y - 4.0, 1200.0, 178.0, 3.0, rgb(70, 80, 130));

    // результат
    let mut clear = false;
    let mut equip: Option<(usize, usize)> = None;
    if let Some(roll) = menu.roll.as_ref() {
        if roll.finished {
            let list = if roll.kind == 1 { &cat.knives } else { &cat.gloves };
            let idx = roll.strip[WIN_IDX];
            let it = &list[idx];
            ui.center(&format!("{}: {}", rarity_name(it.rarity), it.name), W / 2.0, 598.0, 34, rarity_color(it.rarity));
            if roll.dup {
                ui.center(&format!("Дубликат!  Возврат: +{} монет", roll.refund), W / 2.0, 626.0, 22, rgb(255, 215, 60));
            } else {
                ui.center("Новый предмет в инвентаре!", W / 2.0, 626.0, 22, rgb(120, 255, 150));
            }
            if button(ui, &mut menu.nav, W / 2.0 - 215.0, 640.0, 200.0, 48.0, "НАДЕТЬ", true) {
                equip = Some((roll.kind, idx));
                clear = true;
            }
            if button(ui, &mut menu.nav, W / 2.0 + 15.0, 640.0, 200.0, 48.0, "ОК", true) {
                clear = true;
            }
        } else {
            ui.center("Открываем...", W / 2.0, 610.0, 32, WHITE);
        }
    }
    if let Some((kind, idx)) = equip {
        if kind == 0 {
            prof.glove = idx;
        } else {
            prof.knife = idx;
        }
        prof.save();
    }
    if clear {
        menu.roll = None;
    }
}

fn inventory_screen(ui: &Ui, menu: &mut Menu, prof: &mut Profile, cat: &Catalog) {
    let knife = menu.tab == 1;
    let list = if knife { &cat.knives } else { &cat.gloves };
    let m = vmouse();
    let hov = grid_hit(m, list.len());
    let mut look = Look::from_profile(prof);
    if let Some(i) = hov {
        if knife {
            look.knife = i;
        } else {
            look.glove = i;
        }
    }
    draw_bg(menu.t);
    draw_char_view(cat, &look, menu.t, 1.75);
    header(ui, menu, prof, "ИНВЕНТАРЬ", true);
    if menu.screen != Screen::Inventory {
        return;
    }
    if button(ui, &mut menu.nav, 250.0, 95.0, 220.0, 42.0, "ПЕРЧАТКИ", menu.tab != 0) {
        menu.tab = 0;
    }
    if button(ui, &mut menu.nav, 490.0, 95.0, 220.0, 42.0, "НОЖИ", menu.tab != 1) {
        menu.tab = 1;
    }
    let owned = if knife { &prof.own_knives } else { &prof.own_gloves };
    let equipped = if knife { prof.knife } else { prof.glove };
    let mut pick: Option<usize> = None;
    for (i, it) in list.iter().enumerate() {
        let (x, y) = grid_pos(i);
        let own = owned.contains(&i);
        let hv = hov == Some(i);
        let kind = if knife { CardKind::Knife } else { CardKind::Glove };
        draw_card(ui, x, y, GCW, GCH, it, kind, own, own && equipped == i, hv, None);
        if hv && own && is_mouse_button_pressed(MouseButton::Left) {
            pick = Some(i);
        }
    }
    if let Some(i) = hov {
        let it = &list[i];
        let own = owned.contains(&i);
        ui.shadow_center(if own { it.name } else { "Не открыто" }, 1000.0, 620.0, 26, rarity_color(it.rarity));
        ui.shadow_center(rarity_name(it.rarity), 1000.0, 648.0, 20, WHITE);
    }
    ui.shadow(
        &format!("Собрано: {}/{}     Открыто кейсов: {}", owned.len(), list.len(), prof.opened),
        30.0,
        690.0,
        22,
        rgb(190, 200, 255),
    );
    if let Some(i) = pick {
        if knife {
            prof.knife = i;
        } else {
            prof.glove = i;
        }
        prof.save();
    }
}

fn shop_screen(ui: &Ui, menu: &mut Menu, prof: &mut Profile, cat: &Catalog) {
    let slot = menu.stab;
    let list = &cat.outfits[slot];
    let m = vmouse();
    let hov = grid_hit(m, list.len());
    let mut look = Look::from_profile(prof);
    if let Some(i) = hov {
        look.eq[slot] = i; // примерка до покупки
    }
    draw_bg(menu.t);
    draw_char_view(cat, &look, menu.t, 1.75);
    header(ui, menu, prof, "МАГАЗИН ОДЕЖДЫ", true);
    if menu.screen != Screen::Shop {
        return;
    }
    for s in 0..6 {
        let x = 30.0 + s as f32 * 128.0;
        if button(ui, &mut menu.nav, x, 95.0, 120.0, 42.0, SLOT_NAMES[s], menu.stab != s) {
            menu.stab = s;
        }
    }
    let mut action: Option<usize> = None;
    for (i, it) in list.iter().enumerate() {
        let (x, y) = grid_pos(i);
        let own = prof.own_out[slot].contains(&i);
        let hv = hov == Some(i);
        draw_card(ui, x, y, GCW, GCH, it, CardKind::Outfit(slot), own, own && prof.eq[slot] == i, hv, Some(it.price));
        if hv && is_mouse_button_pressed(MouseButton::Left) {
            action = Some(i);
        }
    }
    if let Some(i) = hov {
        let it = &list[i];
        ui.shadow_center(it.name, 1000.0, 620.0, 26, rarity_color(it.rarity));
        ui.shadow_center(rarity_name(it.rarity), 1000.0, 648.0, 20, WHITE);
    }
    ui.shadow("Наведи на предмет, чтобы примерить. Клик — купить / надеть.", 30.0, 690.0, 20, rgb(190, 200, 255));
    if let Some(i) = action {
        let it = list[i];
        if prof.own_out[slot].contains(&i) {
            prof.eq[slot] = i;
            prof.save();
        } else if prof.coins >= it.price {
            prof.coins -= it.price;
            prof.own_out[slot].push(i);
            prof.eq[slot] = i;
            prof.save();
            menu.say(&format!("Куплено: {}!", it.name));
        } else {
            menu.say(&format!("Не хватает монет (нужно {})", it.price));
        }
    }
}

// ============================ MAIN ============================

fn window_conf() -> Conf {
    Conf {
        window_title: GAME_TITLE.to_owned(),
        window_width: 1280,
        window_height: 720,
        window_resizable: false,
        ..Default::default()
    }
}

#[derive(PartialEq, Clone, Copy)]
enum State {
    Menu,
    Playing,
}

#[macroquad::main(window_conf)]
async fn main() {
    prevent_quit();
    rand::srand(macroquad::miniquad::date::now() as u64);

    // шрифт с кириллицей: font.ttf рядом с игрой, иначе системный
    let mut font: Option<Font> = None;
    for path in [
        "font.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "C:\\Windows\\Fonts\\tahoma.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
    ] {
        if let Ok(f) = load_ttf_font(path).await {
            font = Some(f);
            break;
        }
    }
    let ui = Ui { font };
    let cat = Catalog::new();
    let mut prof = Profile::load(&cat);
    let mut menu = Menu::new();
    let mut game: Option<Game> = None;
    let mut state = State::Menu;
    let mut last_mouse: Vec2 = mouse_position().into();
    let mut save_t = 0.0f32;

    loop {
        if is_quit_requested() {
            prof.save();
            break;
        }
        let dt = get_frame_time().min(0.05);
        match state {
            State::Menu => {
                let act = menu_frame(&ui, &mut menu, &mut prof, &cat, dt);
                match act {
                    MenuAction::Play(resume) => {
                        game = Some(Game::new(&mut prof, resume));
                        state = State::Playing;
                        set_cursor_grab(true);
                        show_mouse(false);
                        last_mouse = mouse_position().into();
                    }
                    MenuAction::Quit => {
                        prof.save();
                        break;
                    }
                    MenuAction::None => {}
                }
            }
            State::Playing => {
                let m: Vec2 = mouse_position().into();
                let delta = m - last_mouse;
                last_mouse = m;
                if let Some(g) = game.as_mut() {
                    g.update(dt, delta, &mut prof);
                    g.draw(&ui, &prof, &cat);
                }
                save_t += dt;
                if save_t > 8.0 {
                    save_t = 0.0;
                    prof.save();
                }
                if is_key_pressed(KeyCode::Escape) {
                    prof.save();
                    state = State::Menu;
                    menu.nav.reset();
                    goto(&mut menu, Screen::Main);
                    set_cursor_grab(false);
                    show_mouse(true);
                }
            }
        }
        next_frame().await;
    }
}
