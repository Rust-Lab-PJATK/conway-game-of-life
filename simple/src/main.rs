use std::thread;
use std::time::Duration;
use rand::Rng;

const WIDTH: usize = 60;         // Szerokość świata
const HEIGHT: usize = 25;        // Wysokość --''--
const DENSITY: f32 = 0.20;       // Prawdopodobieństwo żywej komórki na starcie (0..1)
const DELAY_MS: u64 = 80;        // Opóźnienie między generacjami (ms)

#[derive(Clone)]
struct World {
    cells: Vec<u8>, // 0 = dead, 1 = alive
    w: usize,
    h: usize,
}

impl World {
    fn new_random(w: usize, h: usize, p_alive: f32) -> Self {
        let mut rng = rand::thread_rng();
        let mut cells = vec![0u8; w * h];
        for c in &mut cells {
            *c = if rng.gen::<f32>() < p_alive { 1 } else { 0 };
        }
        Self { cells, w, h }
    }
}

impl World {
    #[inline]
    fn idx(&self, x: usize, y: usize) -> usize {
        y * self.w + x
    }

    #[inline]
    fn get(&self, x: isize, y: isize) -> u8 {
        // Zawijanie krawędzi (torus)
        let xx = ((x % self.w as isize) + self.w as isize) as usize % self.w;
        let yy = ((y % self.h as isize) + self.h as isize) as usize % self.h;
        self.cells[self.idx(xx, yy)]
    }
}
impl World {
    fn step(&mut self) {
        let mut next = vec![0u8; self.cells.len()];
        for y in 0..self.h {
            for x in 0..self.w {
                let x = x as isize;
                let y = y as isize;
                let n =
                    self.get(x - 1, y - 1) + self.get(x, y - 1) + self.get(x + 1, y - 1) +
                        self.get(x - 1, y    )                      + self.get(x + 1, y    ) +
                        self.get(x - 1, y + 1) + self.get(x, y + 1) + self.get(x + 1, y + 1);

                let me = self.get(x, y);
                let alive = match (me, n) {
                    (1, 2) | (1, 3) => 1,
                    (0, 3) => 1,
                    _ => 0,
                };
                next[self.idx(x as usize, y as usize)] = alive;
            }
        }
        self.cells = next;
    }
}

impl World{
    fn alive_count(&self) -> usize {
        self.cells.iter().map(|&c| c as usize).sum()
    }

    fn render(&self, gen: usize) {
        // ANSI: wyczyść ekran i ustaw kursor na (1,1)
        print!("\x1b[2J\x1b[H"); // https://en.wikipedia.org/wiki/ANSI_character_set

        println!(
            "Conway's Game of Life — gen {} | alive: {}",
            gen,
            self.alive_count()
        );
        println!("{}", "-".repeat(self.w * 2));

        for y in 0..self.h {
            for x in 0..self.w {
                let c = self.cells[self.idx(x, y)];
                if c == 1 {
                    // Dwie pełne kratki dla lepszych proporcji
                    print!("██");
                } else {
                    print!("  ");
                }
            }
            println!();
        }
        println!("\nCtrl+C aby zakończyć.");
        // Wyczyść bufor, żeby efekt był natychmiastowy
        use std::io::{stdout, Write};
        stdout().flush().ok();
    }
}

fn main() {
    let mut world = World::new_random(WIDTH, HEIGHT, DENSITY);
    let mut gen = 0usize;

    loop {
        world.render(gen);
        thread::sleep(Duration::from_millis(DELAY_MS));
        world.step();
        gen = gen.wrapping_add(1);
    }
}