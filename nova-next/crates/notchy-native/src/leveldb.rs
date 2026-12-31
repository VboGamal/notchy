// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Reads one value out of a LevelDB table (.ldb), where the browser packs its page's storage away.
//! Only what that needs: the index, the blocks and Snappy. Anything unexpected reads as "not there".

fn number(b: &[u8], i: &mut usize) -> Option<usize> {
    let mut v = 0;
    for shift in (0..56).step_by(7) {
        let c = *b.get(*i)?;
        *i += 1;
        v |= ((c & 127) as usize) << shift;
        if c < 128 {
            return Some(v);
        }
    }
    None
}

fn unsnappy(b: &[u8]) -> Option<Vec<u8>> {
    let little = |b: &[u8]| b.iter().rev().fold(0usize, |v, c| v << 8 | *c as usize);
    let mut i = 0;
    let whole = number(b, &mut i)?;
    let mut out: Vec<u8> = Vec::new();
    while i < b.len() && out.len() <= whole {
        let tag = b[i] as usize;
        i += 1;
        if tag & 3 == 0 {
            let mut n = tag >> 2;
            if n >= 60 {
                let more = n - 59;
                n = little(b.get(i..i + more)?);
                i += more;
            }
            out.extend(b.get(i..i + n + 1)?);
            i += n + 1;
        } else {
            let more = [0, 1, 2, 4][tag & 3];
            let low = little(b.get(i..i + more)?);
            i += more;
            let (n, back) = if tag & 3 == 1 { ((tag >> 2 & 7) + 4, (tag >> 5) << 8 | low) } else { ((tag >> 2) + 1, low) };
            let from = out.len().checked_sub(back).filter(|_| back > 0)?;
            for k in from..from + n {
                out.push(out[k]);
            }
        }
    }
    (out.len() == whole).then_some(out)
}

/// A block's keys and values; `at`: where it is and how long.
fn block(b: &[u8], (at, len): (usize, usize)) -> Option<Vec<(Vec<u8>, Vec<u8>)>> {
    let end = at.checked_add(len)?;
    let raw = b.get(at..end)?;
    let b = if *b.get(end)? == 1 { unsnappy(raw)? } else { raw.to_vec() };
    let tail = b.len().checked_sub(4)?;
    let restarts = u32::from_le_bytes(b[tail..].try_into().ok()?) as usize;
    let end = tail.checked_sub(restarts * 4)?;
    let (mut i, mut key, mut all) = (0, Vec::new(), Vec::new());
    while i < end {
        let (same, new, len) = (number(&b, &mut i)?, number(&b, &mut i)?, number(&b, &mut i)?);
        key.truncate(same);
        key.extend(b.get(i..i.checked_add(new)?)?);
        i += new;
        all.push((key.clone(), b.get(i..i.checked_add(len)?)?.to_vec()));
        i += len;
    }
    Some(all)
}

/// The newest value whose key ends with `key`, and its age number; an empty value: it was deleted.
pub fn find(b: &[u8], key: &str) -> Option<(u64, Vec<u8>)> {
    let handle = |b: &[u8], i: &mut usize| Some((number(b, i)?, number(b, i)?));
    let (foot, mut i) = (&b[b.len().checked_sub(48)?..], 0);
    handle(foot, &mut i)?;
    let index = block(b, handle(foot, &mut i)?)?;
    let all = index.iter().filter_map(|(_, v)| block(b, handle(v, &mut 0)?)).flatten();
    all.filter_map(|(k, v)| {
        let (k, tail) = k.split_at_checked(k.len().checked_sub(8)?)?;
        let tail = u64::from_le_bytes(tail.try_into().ok()?);
        k.ends_with(key.as_bytes()).then_some((tail >> 8, if tail & 255 == 1 { v } else { vec![] }))
    }).max_by_key(|f| f.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_packed_value() {
        assert_eq!(unsnappy(b"\x09\x08abc\x09\x03").unwrap(), b"abcabcabc");
        assert!(unsnappy(b"\x09\x08abc\x09\x07").is_none());
        // a table by hand: a block of two entries (the second key shares its start), the index, the foot
        let entry = |same: u8, k: &[u8], v: &[u8]| [&[same, k.len() as u8, v.len() as u8], k, v].concat();
        let one = |e: Vec<u8>| [e, vec![0, 0, 0, 0, 1, 0, 0, 0]].concat();
        let old = [&b"_x\0\x01my-notes"[..], &(9u64 << 8 | 1).to_le_bytes()].concat();
        let data = one([entry(0, &old, b"\x01new"), entry(12, &(5u64 << 8 | 1).to_le_bytes(), b"\x01old")].concat());
        let index = one(entry(0, b"z", &[0, data.len() as u8]));
        let mut foot = vec![0, 0, data.len() as u8 + 5, index.len() as u8];
        foot.resize(48, 0);
        let table = [data, vec![0; 5], index, vec![0; 5], foot].concat();
        assert_eq!(find(&table, "my-notes"), Some((9, b"\x01new".to_vec())));
        assert_eq!((find(&table, "other"), find(&table[..60], "my-notes"), find(b"", "x")), (None, None, None));
    }
}
