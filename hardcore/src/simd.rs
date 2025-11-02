use rayon::prelude::*;
use rand::{SeedableRng, Rng};
use rand::rngs::StdRng;

use crate::scalar::step_row_scalar;

type Word = u64;

#[inline]
fn cpr(width: usize) -> usize { (width + 63) / 64 }

#[inline]
fn tail_mask(width: usize) -> Word {
    let tb = width % 64;
    if tb == 0 { !0 } else { (1u64 << tb) - 1 }
}

pub fn randomize(board: &mut [Word], width: usize, height: usize, seed: u64, density: f64) {
    let p = density.clamp(0.0, 1.0);
    let mut rng = StdRng::seed_from_u64(seed);
    let cpr = cpr(width);
    for r in 0..height {
        for c in 0..width {
            if rng.gen::<f64>() < p {
                let idx = r * cpr + (c / 64);
                let bit = (c % 64) as u32;
                board[idx] |= 1u64 << bit;
            }
        }
        let last = r * cpr + (cpr - 1);
        board[last] &= tail_mask(width);
    }
}

pub fn population(board: &[Word]) -> u64 {
    board.iter().map(|w| w.count_ones() as u64).sum()
}

pub fn to_ascii(board: &[Word], width: usize, height: usize) -> String {
    let mut out = String::with_capacity(width * (height + 1));
    let cpr = cpr(width);
    for r in 0..height {
        for c in 0..width {
            let idx = r * cpr + (c / 64);
            let bit = (c % 64) as u32;
            let alive = (board[idx] >> bit) & 1 == 1;
            out.push(if alive { '█' } else { ' ' });
        }
        out.push('\n');
    }
    out
}

/// Główna funkcja – aktualizuje całą planszę: next <- f(current)
pub fn update_board(current: &[Word], next: &mut [Word], width: usize, height: usize) {
    let cpr = cpr(width);
    let tail = tail_mask(width);

    let use_avx2 = unsafe { is_x86_feature_detected!("avx2") };
    // (TODO: is_x86_feature_detected!("avx512f") i dodać ścieżkę AVX-512)

    next.par_chunks_mut(cpr)
        .enumerate()
        .for_each(|(r, out_row)| {
            let rn = if r == 0 { height - 1 } else { r - 1 };
            let rs = if r + 1 == height { 0 } else { r + 1 };

            let row_n = &current[rn * cpr .. rn * cpr + cpr];
            let row_c = &current[r * cpr .. r * cpr + cpr];
            let row_s = &current[rs * cpr .. rs * cpr + cpr];

            unsafe {
                if use_avx2 {
                    step_row_avx2(out_row.as_mut_ptr(), row_n.as_ptr(), row_c.as_ptr(), row_s.as_ptr(), cpr, tail);
                } else {
                    step_row_scalar(out_row.as_mut_ptr(), row_n.as_ptr(), row_c.as_ptr(), row_s.as_ptr(), cpr, tail);
                }
            }
        });
}

#[inline(always)]
unsafe fn loadu256(p: *const Word) -> core::arch::x86_64::__m256i {
    use core::arch::x86_64::*;
    _mm256_loadu_si256(p as *const __m256i)
}

#[inline(always)]
unsafe fn storeu256(p: *mut Word, v: core::arch::x86_64::__m256i) {
    use core::arch::x86_64::*;
    _mm256_storeu_si256(p as *mut __m256i, v)
}

/// AVX2: wektoryzowana wersja kroku dla jednego wiersza.
/// Przetwarzamy po 4 słowa u64 (4*64=256 bit) naraz, z przeniesieniami między słowami i grupami.
#[target_feature(enable = "avx2")]
pub unsafe fn step_row_avx2(
    out_row: *mut Word,
    row_n: *const Word,
    row_c: *const Word,
    row_s: *const Word,
    cpr: usize,
    tail_mask: Word,
) {
    use core::arch::x86_64::*;

    // Pełne grupy po 4 u64
    let groups = cpr / 4 * 4;
    for i in (0..groups).step_by(4) {
        // Sąsiednie grupy (wrap na poziomie grup po 4)
        let i_w = if i == 0 { cpr - 4 } else { i - 4 };
        let i_e = if i + 4 == cpr { 0 } else { i + 4 };

        // Załaduj 3 wiersze po 4 słowa
        let c = loadu256(row_c.add(i));
        let n = loadu256(row_n.add(i));
        let s = loadu256(row_s.add(i));

        // Załaduj lewo/prawo grupowe (do przeniesień między lane’ami)
        let c_w = loadu256(row_c.add(i_w));
        let c_e = loadu256(row_c.add(i_e));
        let n_w = loadu256(row_n.add(i_w));
        let n_e = loadu256(row_n.add(i_e));
        let s_w = loadu256(row_s.add(i_w));
        let s_e = loadu256(row_s.add(i_e));

        // Shift w lewo o 1 bit z carry z grupy sąsiadującej (c_w)
        let w = {
            let shifted = _mm256_slli_epi64(c, 1);
            let carry_from_prev = _mm256_srli_epi64(c_w, 63);
            // obróć bity carry między lane’ami: [a,b,c,d] -> [d,a,b,c]
            let rot = _mm256_permute4x64_epi64(carry_from_prev, 0b_1001_0011);
            _mm256_or_si256(shifted, rot)
        };
        // Shift w prawo o 1 bit z carry z grupy sąsiadującej (c_e)
        let e = {
            let shifted = _mm256_srli_epi64(c, 1);
            let carry_from_next = _mm256_slli_epi64(c_e, 63);
            // przesuń do poprzedniego lane: [a,b,c,d] -> [b,c,d,a]
            let rot = _mm256_permute4x64_epi64(carry_from_next, 0b_0011_1001);
            _mm256_or_si256(shifted, rot)
        };
        let nw = {
            let shifted = _mm256_slli_epi64(n, 1);
            let carry_from_prev = _mm256_srli_epi64(n_w, 63);
            let rot = _mm256_permute4x64_epi64(carry_from_prev, 0b_1001_0011);
            _mm256_or_si256(shifted, rot)
        };
        let ne = {
            let shifted = _mm256_srli_epi64(n, 1);
            let carry_from_next = _mm256_slli_epi64(n_e, 63);
            let rot = _mm256_permute4x64_epi64(carry_from_next, 0b_0011_1001);
            _mm256_or_si256(shifted, rot)
        };
        let sw = {
            let shifted = _mm256_slli_epi64(s, 1);
            let carry_from_prev = _mm256_srli_epi64(s_w, 63);
            let rot = _mm256_permute4x64_epi64(carry_from_prev, 0b_1001_0011);
            _mm256_or_si256(shifted, rot)
        };
        let se = {
            let shifted = _mm256_srli_epi64(s, 1);
            let carry_from_next = _mm256_slli_epi64(s_e, 63);
            let rot = _mm256_permute4x64_epi64(carry_from_next, 0b_0011_1001);
            _mm256_or_si256(shifted, rot)
        };

        // CSA w wektorach (sumujemy po-lane’owo)
        let (h1, l1) = {
            let sum = _mm256_xor_si256(_mm256_xor_si256(n, s), e);
            let carry = {
                let ab = _mm256_and_si256(n, s);
                let bc = _mm256_and_si256(s, e);
                let ac = _mm256_and_si256(n, e);
                _mm256_or_si256(_mm256_or_si256(ab, bc), ac)
            };
            (carry, sum)
        };
        let (h2, l2) = {
            let sum = _mm256_xor_si256(_mm256_xor_si256(w, ne), nw);
            let carry = {
                let ab = _mm256_and_si256(w, ne);
                let bc = _mm256_and_si256(ne, nw);
                let ac = _mm256_and_si256(w, nw);
                _mm256_or_si256(_mm256_or_si256(ab, bc), ac)
            };
            (carry, sum)
        };
        let (h3, l3) = {
            let sum = _mm256_xor_si256(se, sw);
            let carry = _mm256_and_si256(se, sw);
            (carry, sum)
        };

        let (h4, ones) = {
            let sum = _mm256_xor_si256(_mm256_xor_si256(l1, l2), l3);
            let carry = {
                let ab = _mm256_and_si256(l1, l2);
                let bc = _mm256_and_si256(l2, l3);
                let ac = _mm256_and_si256(l1, l3);
                _mm256_or_si256(_mm256_or_si256(ab, bc), ac)
            };
            (carry, sum)
        };
        let (fours_base, t) = {
            let sum = _mm256_xor_si256(_mm256_xor_si256(h1, h2), h3);
            let carry = {
                let ab = _mm256_and_si256(h1, h2);
                let bc = _mm256_and_si256(h2, h3);
                let ac = _mm256_and_si256(h1, h3);
                _mm256_or_si256(_mm256_or_si256(ab, bc), ac)
            };
            (carry, sum)
        };

        let twos   = _mm256_xor_si256(h4, t);
        let carry4 = _mm256_and_si256(h4, t);
        let fours  = _mm256_xor_si256(fours_base, carry4);

        // Reguła B3/S23: births = !c & ones & twos & !fours; survives = c & !ones & twos & !fours
        let not_c  = _mm256_xor_si256(c, _mm256_set1_epi64x(-1));
        let not_1  = _mm256_xor_si256(ones, _mm256_set1_epi64x(-1));
        let not_4  = _mm256_xor_si256(fours, _mm256_set1_epi64x(-1));

        let births   = _mm256_and_si256(_mm256_and_si256(not_c, ones), _mm256_and_si256(twos, not_4));
        let survives = _mm256_and_si256(c, _mm256_and_si256(not_1, _mm256_and_si256(twos, not_4)));
        let mut nxt  = _mm256_or_si256(births, survives);

        // Ostatnia grupa może mieć „ogon” (niepełne 64 bity) – maskujemy tylko ostatnie słowo.
        // Tu prosto: jeśli to ostatnia grupa, to zamaskuj jej ostatni lane.
        if i + 4 == cpr && (tail_mask != !0) {
            // wyciągnij wektor do 4 u64, zamaskuj ostatni element i zapisz z powrotem
            let mut tmp = [0u64; 4];
            _mm256_storeu_si256(tmp.as_mut_ptr() as *mut __m256i, nxt);
            tmp[3] &= tail_mask;
            _mm256_storeu_si256((&mut tmp).as_mut_ptr() as *mut __m256i, nxt); // nadpisaliśmy tmp, musimy z niego znów załadować
            nxt = _mm256_loadu_si256((&tmp).as_ptr() as *const __m256i);
        }

        storeu256(out_row.add(i), nxt);
    }

    // Ogon (jeśli cpr niepodzielne przez 4)
    for j in groups..cpr {
        let j_w = if j == 0 { cpr - 1 } else { j - 1 };
        let j_e = if j + 1 == cpr { 0 } else { j + 1 };

        let c = *row_c.add(j);
        let n = *row_n.add(j);
        let s = *row_s.add(j);

        let w  = (c << 1) | (*row_c.add(j_w) >> 63);
        let e  = (c >> 1) | (*row_c.add(j_e) << 63);
        let nw = (n << 1) | (*row_n.add(j_w) >> 63);
        let ne = (n >> 1) | (*row_n.add(j_e) << 63);
        let sw = (s << 1) | (*row_s.add(j_w) >> 63);
        let se = (s >> 1) | (*row_s.add(j_e) << 63);

        let (h1, l1) = ( (n & s) | (s & e) | (n & e), n ^ s ^ e );
        let (h2, l2) = ( (w & ne) | (ne & nw) | (w & nw), w ^ ne ^ nw );
        let (h3, l3) = ( (se & sw), se ^ sw );

        let (h4, ones)      = ( (l1 & l2) | (l2 & l3) | (l1 & l3), l1 ^ l2 ^ l3 );
        let (fours_base, t) = ( (h1 & h2) | (h2 & h3) | (h1 & h3), h1 ^ h2 ^ h3 );

        let twos   = h4 ^ t;
        let fours  = fours_base ^ (h4 & t);

        let births   = (!c) & ones & twos & (!fours);
        let survives =  c   & (!ones) & twos & (!fours);
        let mut out  = births | survives;

        if j + 1 == cpr { out &= tail_mask; }
        *out_row.add(j) = out;
    }
}
