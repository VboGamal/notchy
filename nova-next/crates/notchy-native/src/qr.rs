// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! An address as a QR code: always version 3 (29 squares a side), the least correction, mask 0.
// shortcut: 53 letters at most, an address in the home's network is 45 at the longest

/// A row each, its first square in bit 28.
pub type Code = [u32; N];
pub const N: usize = 29;
const DATA: usize = 55;
const FIX: usize = 15;

pub fn code(text: &str) -> Option<Code> {
    let t = text.as_bytes();
    if t.len() > DATA - 2 {
        return None;
    }
    // "bytes" and their number, then they themselves, all half a byte along
    let mut b = vec![0x40 | (t.len() >> 4) as u8, (t.len() << 4) as u8];
    for c in t {
        *b.last_mut().unwrap() |= c >> 4;
        b.push(c << 4);
    }
    b.extend([0xec, 0x11].iter().cycle().take(DATA - b.len()));
    b.extend(correction(&b));

    let (mut dark, mut taken) = ([[false; N]; N], [[false; N]; N]);
    let mut set = |x: usize, y: usize, on: bool| (dark[y][x], taken[y][x]) = (on, true);
    for i in 0..N {
        set(i, 6, i % 2 == 0);
        set(6, i, i % 2 == 0);
    }
    for (cx, cy) in [(3i32, 3i32), (25, 3), (3, 25)] {
        for (x, y) in (-4..=4).flat_map(|y| (-4..=4).map(move |x| (x, y))) {
            if (0..N as i32).contains(&(cx + x)) && (0..N as i32).contains(&(cy + y)) {
                let far = i32::max(x.abs(), y.abs());
                set((cx + x) as usize, (cy + y) as usize, far != 2 && far != 4);
            }
        }
    }
    for (x, y) in (20..25).flat_map(|y| (20..25).map(move |x| (x, y))) {
        set(x, y, usize::max(x.abs_diff(22), y.abs_diff(22)) != 1);
    }
    // the least correction, mask 0: 01 000 with its own correction
    let kind = {
        let (v, mut r) = (0b01000u32, 0b01000u32);
        for _ in 0..10 {
            r = r << 1 ^ (r >> 9) * 0x537;
        }
        (v << 10 | r) ^ 0x5412
    };
    for i in 0..15 {
        let on = kind >> i & 1 != 0;
        match i {
            0..=5 => set(8, i, on),
            6 | 7 => set(8, i + 1, on),
            8 => set(7, 8, on),
            _ => set(14 - i, 8, on),
        }
        if i < 8 { set(N - 1 - i, 8, on) } else { set(8, N - 15 + i, on) }
    }
    set(8, N - 8, true);

    // the bits go up and down, two columns at a time, from the right
    let mut bits = b.iter().flat_map(|v| (0..8).rev().map(move |i| v >> i & 1 != 0));
    for right in [28, 26, 24, 22, 20, 18, 16, 14, 12, 10, 8, 5, 3, 1usize] {
        let up = (right + 1) & 2 == 0;
        for i in 0..N {
            let y = if up { N - 1 - i } else { i };
            for x in [right, right - 1] {
                if !taken[y][x] {
                    dark[y][x] = bits.next().unwrap_or(false) ^ ((x + y) % 2 == 0);
                }
            }
        }
    }
    Some(dark.map(|r| r.iter().fold(0, |v, d| v << 1 | *d as u32)))
}

/// Reed-Solomon's remainder.
fn correction(b: &[u8]) -> [u8; FIX] {
    fn times(a: u8, b: u8) -> u8 {
        (0..8).rev().fold(0u8, |r, i| (r << 1) ^ ((r >> 7) * 0x1d) ^ ((b >> i & 1) * a))
    }
    let (mut by, mut root) = ([0u8; FIX], 1u8);
    by[FIX - 1] = 1;
    for _ in 0..FIX {
        for j in 0..FIX {
            by[j] = times(by[j], root) ^ by.get(j + 1).copied().unwrap_or(0);
        }
        root = times(root, 2);
    }
    let mut r = [0u8; FIX];
    for v in b {
        let first = v ^ r[0];
        r.rotate_left(1);
        r[FIX - 1] = 0;
        r.iter_mut().zip(by).for_each(|(r, k)| *r ^= times(k, first));
    }
    r
}

#[cfg(test)]
mod tests {
    /// As qrcode-terminal (the one in npm) draws the same address.
    #[test]
    fn as_another_maker_draws_it() {
        let theirs = [
            0x1fc9637f, 0x1047b341, 0x175d155d, 0x174e535d, 0x1744735d, 0x10482341, 0x1fd5557f, 0x1daf00, 0x1df6acc4, 0x2068c69, 0x3f8c1f7, 0x1202d8ea, 0xf518e6b, 0x1dbb806d, 0xee31803, 0x16a59c9a, 0x14e28c43, 0x88e8ce5, 0x1058058b, 0x886f8ea, 0x12e58df0, 0x138d17, 0x1fd3975b, 0x1055bf1b, 0x175e4df8,
            0x174e0f9b, 0x17548e9d, 0x10560b8a, 0x1fd10dcb,
        ];
        assert_eq!(super::code("http://192.168.1.23:51234/0123456789abcdef"), Some(theirs));
        assert_eq!(super::code(&"a".repeat(54)), None);
    }
}
