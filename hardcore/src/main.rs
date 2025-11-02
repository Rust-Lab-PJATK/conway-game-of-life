use clap::Parser;
use rayon::ThreadPoolBuilder;
use std::time::Instant;

mod scalar;
mod simd;

#[derive(Parser, Debug, Clone)]
#[command(name = "hardlife-x", about = "Ultra-hardcore Conway's Game of Life in Rust (bitboards + CSA + AVX2 + Rayon)")]
struct Args {
    /// Board width (cells, must be multiple of 64)
    #[arg(short='w', long, default_value_t = 1024)]
    width: usize,
    /// Board height (cells)
    #[arg(short='h', long, default_value_t = 1024)]
    height: usize,
    /// Steps to run
    #[arg(short='s', long, default_value_t = 100)]
    steps: usize,
    /// Density of alive cells at start (0.0..1.0)
    #[arg(short='d', long, default_value_t = 0.5)]
    density: f64,
    /// Random seed
    #[arg(long, default_value_t = 42u64)]
    seed: u64,
    /// Number of rayon threads (0 = Rayon default)
    #[arg(short='t', long, default_value_t = 0)]
    threads: usize,
    /// Print ASCII (slow, only for small boards)
    #[arg(long, default_value_t = false)]
    ascii: bool,
}

type Word = u64;

#[inline]
fn row_len(width: usize) -> usize { (width + 63) / 64 }

fn main() {
    let args = Args::parse();
    assert!(args.width % 64 == 0, "width must be a multiple of 64 for this build");

    if args.threads > 0 {
        let _ = ThreadPoolBuilder::new().num_threads(args.threads).build_global();
    }

    let w = args.width;
    let h = args.height;
    let cpr = row_len(w);
    let mut cur: Vec<Word> = vec![0; h * cpr];
    let mut nxt: Vec<Word> = vec![0; h * cpr];

    // Losowy start
    simd::randomize(&mut cur, w, h, args.seed, args.density);

    let mut pop = simd::population(&cur);
    let t0 = Instant::now();

    for step in 0..args.steps {
        simd::update_board(&cur, &mut nxt, w, h);

        if args.ascii && (w * h <= 200 * 80) {
            println!("step {step} (pop: {})", pop);
            print!("{}", simd::to_ascii(&nxt, w, h));
        }

        std::mem::swap(&mut cur, &mut nxt);
        pop = simd::population(&cur);
    }

    let dt = t0.elapsed().as_secs_f64();
    let gen_per_sec = (args.steps as f64) / dt;
    println!(
        "Size: {}x{} | Steps: {} | Time: {:.3}s | {:.2} gen/s | Pop: {}",
        w, h, args.steps, dt, gen_per_sec, pop
    );
}
