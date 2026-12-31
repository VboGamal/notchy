// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Who begins a match: whether it is known yet, and where on the pitch each stands.
use nova_core::http::get_json;

use crate::matches::{number, Match, Player};

/// Where a place the feed names is: how far from its own goal, and from its left side.
pub fn spot(place: &str) -> (f32, f32) {
    let depth = match place.split('-').next().unwrap_or("") {
        "G" => 0.0,
        "DM" => 2.0,
        "LM" | "RM" | "CM" | "M" => 3.0,
        "AM" => 4.0,
        "LF" | "RF" | "CF" => 5.0,
        "F" => 5.5,
        _ => 1.0,
    };
    let side = match place {
        "LB" | "LM" | "LF" => 0.0,
        "RB" | "RM" | "RF" => 4.0,
        p if p.ends_with("-L") => 1.0,
        p if p.ends_with("-R") => 3.0,
        _ => 2.0,
    };
    (depth, side)
}

/// The eleven line by line from the goalkeeper on, each line from its left; "4-2-3-1" says where the
/// lines end. When it doesn't add up, those who stand as deep make a line.
pub fn placed(formation: &str, mut l: Vec<(Player, (f32, f32))>) -> Vec<Player> {
    l.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
    let mut lines: Vec<usize> = std::iter::once(1).chain(formation.split('-').filter_map(|n| n.trim().parse().ok())).collect();
    if lines.iter().sum::<usize>() != l.len() {
        lines = l.chunk_by(|a, b| a.1.0 == b.1.0).map(|c| c.len()).collect();
    }
    let mut rest = l.into_iter();
    let line = |(row, n): (usize, usize)| {
        let mut l: Vec<_> = rest.by_ref().take(n).collect();
        l.sort_by(|a, b| a.1.1.total_cmp(&b.1.1));
        l.into_iter().map(move |(p, _)| Player { row, ..p }).collect::<Vec<_>>()
    };
    lines.into_iter().enumerate().flat_map(line).collect()
}

/// Whether the other feed has a match's eleven: half a kilobyte until then, where its page is 170.
/// (Egypt's says it in the day's list.)
pub fn out(m: &Match) -> bool {
    let Some(t) = m.sides.iter().find(|s| number(&s.id)).filter(|_| number(&m.id)) else { return false };
    let url = format!("https://sports.core.api.espn.com/v2/sports/soccer/leagues/{}/events/{id}/competitions/{id}/competitors/{}/roster", m.slug, t.id, id = m.id);
    get_json(&url, 15000).is_ok_and(|v| v["entries"].as_array().is_some_and(|l| l.iter().filter(|p| p["starter"] == true).count() >= 11))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_stands_in_his_line() {
        let l = |places: &[&str]| places.iter().map(|p| (Player { name: p.to_string(), ..Default::default() }, spot(p))).collect::<Vec<_>>();
        let said = |f: &str, places: &[&str]| {
            let all = placed(f, l(places));
            all.chunk_by(|a, b| a.row == b.row).map(|c| c.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>()
        };
        // the feed's double pivot are its LM and RM
        assert_eq!(said("4-2-3-1", &["F", "G", "RB", "LB", "CD-R", "CD-L", "RM", "LM", "AM-R", "AM", "AM-L"]), ["G", "LB CD-L CD-R RB", "LM RM", "AM-L AM AM-R", "F"]);
        assert_eq!(said("3-4-2-1", &["G", "CD", "CD-L", "CD-R", "LM", "CM-L", "CM-R", "RM", "CF-L", "CF-R", "F"]), ["G", "CD-L CD CD-R", "LM CM-L CM-R RM", "CF-L CF-R", "F"]);
        // no formation, or not of eleven
        assert_eq!(said("", &["G", "RB", "LB", "CM", "F"]), ["G", "LB RB", "CM", "F"]);
        assert!(placed("4-4-2", vec![]).is_empty());
    }

    /// The feed itself: cargo test -p notchy-native asked -- --ignored --nocapture.
    #[test]
    #[ignore]
    fn the_feed_is_asked() {
        // a day that was played, and one two days ahead when this was written (31 December 2026): not out yet
        for day in ["20261220", "20270102"] {
            let v = get_json(&format!("https://site.api.espn.com/apis/site/v2/sports/soccer/esp.1/scoreboard?dates={day}"), 15000).unwrap();
            for m in crate::matches::read(&v) {
                println!("{} {:?} {}", m.sides[0].name, m.stage, out(&m));
                assert!(out(&m) || m.stage == crate::matches::Stage::Soon);
            }
        }
    }
}
