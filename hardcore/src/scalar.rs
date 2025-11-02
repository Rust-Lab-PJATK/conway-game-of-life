use core::ptr;

type Word = u64;

#[inline(always)]
fn half_adder(a: Word, b: Word) -> (Word, Word) {
    let sum = a ^ b;
    let carry = a & b;
    (carry, sum)
}

#[inline(always)]
fn full_adder(a: Word, b: Word, c: Word) -> (Word, Word) {
    let t = a ^ b;
    let sum = t ^ c;
    let carry = (a & b) | (t & c);
    (carry, sum)
}

/// Oblicz nowy stan jednego wiersza `out_row` na podstawie wierszy: prev, curr, next.
/// Każdy slice ma długość `cpr` (chunks per row) i zawiera 64 komórki na słowo u64.
pub unsafe fn step_row_scalar(
    out_row: *mut Word,
    prev: *const Word,
    curr: *const Word,
    next: *const Word,
    cpr: usize,
    tail_mask: Word,
) {
    for j in 0..cpr {
        let j_w = if j == 0 { cpr - 1 } else { j - 1 };
        let j_e = if j + 1 == cpr { 0 } else { j + 1 };

        let c = *curr.add(j);
        let n = *prev.add(j);
        let s = *next.add(j);

        // poziome sąsiedztwo z zawinięciem między słowami
        let w  = (c << 1) | (*curr.add(j_w) >> 63);
        let e  = (c >> 1) | (*curr.add(j_e) << 63);
        let nw = (n << 1) | (*prev.add(j_w) >> 63);
        let ne = (n >> 1) | (*prev.add(j_e) << 63);
        let sw = (s << 1) | (*next.add(j_w) >> 63);
        let se = (s >> 1) | (*next.add(j_e) << 63);

        // CSA sieć (8 masek sąsiadów -> cztery bit-płaszczyzny x,y,z,w)
        let (l, i) = full_adder(n,  s,  e);
        let (m, j2)= full_adder(w,  ne, nw);
        let (ncar,k)= half_adder(se, sw);

        let (y, w1) = full_adder(i, j2, k);     // w1 = LSB (parzystość), y = carry z tego poziomu
        let (x, z)  = full_adder(l, m, ncar);   // x sygnalizuje >=4

        // Reguła Life B3/S23:
        // res = (alive OR w1) AND (y XOR z) AND NOT x
        let alive = c;
        let mut res = alive | w1;
        res &= y ^ z;
        res &= !x;

        // maska ogona (ostatnie słowo w wierszu)
        let mut out = res;
        if j + 1 == cpr {
            out &= tail_mask;
        }
        ptr::write(out_row.add(j), out);
    }
}
