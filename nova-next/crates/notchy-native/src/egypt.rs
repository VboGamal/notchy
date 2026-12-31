// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Egyptian league and its clubs, which matches.rs's feed doesn't have: from 365Scores' own page feed,
//! as free, as keyless and as little promised as the other. Its numbers get an "x" in front, so that
//! they and the other feed's can't be taken for each other.
use nova_core::http::{encode_component, get_json};
use serde_json::{json, Value};

use crate::{lineup, matches::{day, ms, Detail, Line, Match, Moment, Place, Player, Side, Stage, What}, paint::Rgba, scene::css_color};

/// The league, as matches.rs names it.
pub const LEAGUE: &str = "x552";
const COUNTRY: i64 = 131;
const FEED: &str = "https://webws.365scores.com/web";
/// The Egyptian clubs that the other feed knows from Africa's cups: its number, this one's and the name.
const TWINS: [(&str, &str, &str); 6] = [
    ("10207", "x8200", "Al Ahly"),
    ("8392", "x8201", "Zamalek"),
    ("20220", "x22143", "Pyramids"),
    ("7339", "x8303", "Al Masry"),
    ("132883", "x29732", "Zed"),
    ("21807", "x50877", "Modern Sport"),
];

/// This feed's number, if it is one of its own.
pub fn number(id: &str) -> Option<&str> {
    id.strip_prefix('x').filter(|i| !i.is_empty() && i.len() < 12 && i.bytes().all(|b| b.is_ascii_digit()))
}

/// A club of the other feed's that this one has too, with its number and name here.
pub fn twin(id: &str) -> Option<(&'static str, &'static str)> {
    TWINS.iter().find(|t| t.0 == id).map(|t| (t.1, t.2))
}

/// Where a club's or a league's picture is.
pub fn picture(league: bool, id: &str) -> Option<String> {
    let of = if league { "Competitions" } else { "Competitors" };
    Some(format!("https://imagecache.365scores.com/image/upload/f_png,q_auto,c_pad,w_128,h_128/{of}/{}", number(id)?))
}

fn ask(what: &str, with: &str) -> Option<Value> {
    get_json(&format!("{FEED}/{what}/?langId=1&timezoneName=UTC&appTypeId=5&{with}"), 15000).ok()
}
fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").into()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |l| l)
}
fn id(v: &Value) -> String {
    v.as_i64().map_or(String::new(), |n| format!("x{n}"))
}
/// "Al Ahly SC" is Al Ahly here as in the other feed.
fn name(t: &Value) -> String {
    let n = t["name"].as_str().unwrap_or("");
    n.strip_suffix(" SC").or(n.strip_suffix(" FC")).unwrap_or(n).into()
}
fn short(t: &Value) -> String {
    // Modern Sport has none
    t["symbolicName"].as_str().filter(|n| !n.is_empty()).map_or_else(|| name(t).chars().take(3).collect::<String>().to_uppercase(), String::from)
}
fn colors(t: &Value) -> Vec<Rgba> {
    ["color", "awayColor"].iter().filter_map(|c| css_color(t[*c].as_str()?)).collect()
}

fn one(g: &Value) -> Option<Match> {
    let stage = match g["statusGroup"].as_i64()? {
        2 => Stage::Soon,
        3 => Stage::Live,
        _ => Stage::Over,
    };
    let side = |t: &Value| Some(Side { id: Some(id(&t["id"])).filter(|i| !i.is_empty())?, name: name(t), short: short(t), score: t["score"].as_f64().unwrap_or(0.0).max(0.0) as u32, colors: colors(t) });
    // put off or called off: no score, and it isn't being played
    if stage == Stage::Over && g["homeCompetitor"]["score"].as_f64().is_none_or(|n| n < 0.0) {
        return None;
    }
    let slug = id(&g["competitionId"]);
    let said = g["competitionDisplayName"].as_str().unwrap_or("");
    let status = g["statusText"].as_str().unwrap_or("");
    Some(Match {
        id: Some(id(&g["id"])).filter(|i| !i.is_empty())?,
        // "Egypt Cup - Round of 16"
        league: if slug == LEAGUE { "Egyptian League".into() } else { said.split(" - ").next().unwrap_or("").into() },
        slug,
        // "2026-12-29T15:00:00+00:00"
        start: ms(&g["startTime"].as_str()?.replace("+00:00", "Z"))?,
        tbd: false,
        stage,
        clock: if status.to_lowercase().replace([' ', '-'], "").contains("halftime") { "HT".into() } else { s(&g["gameTimeDisplay"]) },
        sides: [side(&g["homeCompetitor"])?, side(&g["awayCompetitor"])?],
        goal: None,
        // 1 who is missing, 2 a guess (a day early), 3 the real ones
        lineup: g["lineupsStatus"] == 3,
    })
}
fn read(v: &Value) -> Vec<Match> {
    list(&v["games"]).iter().filter_map(one).collect()
}

/// The team's coming matches in all its cups, and the one that is on. None: no answer.
pub fn coming(team: &str) -> Option<Vec<Match>> {
    let team = number(team)?;
    let mut l = read(&ask("games/fixtures", &format!("competitors={team}"))?);
    let near = ask("games/current", &format!("competitors={team}")).map_or(vec![], |v| read(&v));
    l.extend(near.into_iter().filter(|m| m.stage != Stage::Over));
    l.sort_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.id.cmp(&b.id)));
    l.dedup_by(|a, b| a.id == b.id);
    Some(l)
}

/// One league's matches on the day `at` is in, as matches.rs counts days.
pub fn on_day(slug: &str, at: f64) -> Option<Vec<Match>> {
    let date = |d: i64| { let (y, m, d) = nova_core::log::civil(d); format!("{d:02}/{m:02}/{y}") };
    // that day ends in the next one here
    let (from, to) = (date(day(at)), date(day(at) + 1));
    let mut l = read(&ask("games", &format!("competitions={}&startDate={from}&endDate={to}", number(slug)?))?);
    l.retain(|m| day(m.start) == day(at));
    Some(l)
}

fn places(v: &Value) -> Vec<Line> {
    // the season's part that is on: later on the table is split in two
    let all = list(&v["standings"]);
    let Some(t) = all.iter().find(|t| t["isCurrentStage"] == true).or(all.last()) else { return vec![] };
    let one = |r: &Value| {
        let n = |k: &str| r[k].as_f64().map_or(String::new(), |n| (n as i64).to_string());
        Some(Place { id: Some(id(&r["competitor"]["id"])).filter(|i| !i.is_empty())?, name: name(&r["competitor"]), rank: r["position"].as_u64()? as u32, of: ["gamePlayed", "gamesWon", "gamesEven", "gamesLost", "ratio", "points"].map(|k| if k == "ratio" && r[k].as_f64() > Some(0.0) { format!("+{}", n(k)) } else { n(k) }) })
    };
    let rows = |group: Option<&Value>| {
        let mut l: Vec<Place> = list(&t["rows"]).iter().filter(|r| group.is_none_or(|g| r["groupNum"] == *g)).filter_map(one).collect();
        l.sort_by_key(|p| p.rank);
        l.into_iter().map(Line::Place).collect::<Vec<_>>()
    };
    let groups = list(&t["groups"]);
    // groups that no team is said to be in are no groups
    if groups.len() < 2 || !list(&t["rows"]).iter().all(|r| groups.iter().any(|g| r["groupNum"] == g["num"])) {
        return rows(None);
    }
    groups.iter().flat_map(|g| std::iter::once(Line::Group(s(&g["name"]))).chain(rows(Some(&g["num"])))).collect()
}
/// A league's standings. None: no answer.
pub fn standings(slug: &str) -> Option<Vec<Line>> {
    Some(places(&ask("standings", &format!("competitions={}", number(slug)?))?))
}

/// A league's teams with their short names and colours, said as the other feed says them.
pub fn teams(slug: &str) -> Option<Value> {
    let v = ask("standings", &format!("competitions={}", number(slug)?))?;
    let bare = |c: &Value| c.as_str().map(|c| c.trim_start_matches('#').to_string());
    let one = |r: &Value| { let t = &r["competitor"]; json!({ "team": { "id": id(&t["id"]), "abbreviation": short(t), "color": bare(&t["color"]), "alternateColor": bare(&t["awayColor"]) } }) };
    let l: Vec<Value> = list(&v["standings"]).iter().flat_map(|t| list(&t["rows"])).map(one).collect();
    Some(json!({ "sports": [{ "leagues": [{ "teams": l }] }] }))
}

/// "90'" and two more are "90'+2'", as the other feed says it.
fn minute(e: &Value) -> String {
    let at = s(&e["gameTimeDisplay"]);
    match e["addedTime"].as_i64() {
        Some(n) if n > 0 && !at.is_empty() => format!("{at}+{n}'"),
        _ => at,
    }
}
fn player<'a>(g: &'a Value, id: &Value) -> Option<&'a Value> {
    list(&g["members"]).iter().find(|m| id.is_i64() && m["id"] == *id)
}
fn detail(g: &Value) -> Detail {
    let who = |id: &Value, full: bool| player(g, id).map_or(String::new(), |p| {
        let (long, short) = (p["name"].as_str().unwrap_or(""), p["shortName"].as_str().unwrap_or(""));
        if full || short.is_empty() { long.into() } else { short.into() }
    });
    let events = || list(&g["events"]).iter();
    let mut d = Detail::default();
    for (i, t) in [&g["homeCompetitor"], &g["awayCompetitor"]].into_iter().enumerate() {
        let carded = |p: &Value, kind: i64| events().any(|e| e["playerId"] == *p && e["eventType"]["id"] == kind);
        // a guess is not told: it comes a day before the real one
        if t["lineups"]["status"] == "NotConfirmed" {
            continue;
        }
        let eleven = list(&t["lineups"]["members"]).iter().filter(|p| p["status"] == 1);
        let shape = s(&t["lineups"]["formation"]);
        let eleven = eleven.map(|p| {
            let at = |k: &str| p["yardFormation"][k].as_f64().unwrap_or(0.0) as f32;
            let (p, at) = (&p["id"], (at("line"), at("fieldSide")));
            let number = player(g, p).and_then(|m| m["jerseyNumber"].as_i64()).filter(|n| *n > 0).map_or(String::new(), |n| n.to_string());
            (Player { number, name: who(p, false), yellow: carded(p, 2), red: carded(p, 3), row: 0 }, at)
        }).collect();
        d.teams[i] = (shape.clone(), lineup::placed(&shape, eleven));
    }
    d.moments = events().filter_map(|e| {
        let what = match e["eventType"]["id"].as_i64()? {
            1 => What::Goal,
            2 => What::Yellow,
            3 => What::Red,
            1000 => What::Change,
            _ => return None,
        };
        let mark = match (what, e["eventType"]["subTypeId"].as_i64()) {
            (What::Goal, Some(2)) => " (OG)",
            (What::Goal, Some(3)) => " (P)",
            _ => "",
        };
        let side = ["homeCompetitor", "awayCompetitor"].iter().position(|t| g[*t]["id"] == e["competitorId"])?;
        Some(Moment { what, at: minute(e), side, who: who(&e["playerId"], false) + mark, with: who(&e["extraPlayers"][0], false) })
    }).collect();
    d
}
/// What happened in a match, and who plays. None: no answer.
pub fn page(id: &str) -> Option<Detail> {
    Some(detail(&ask("game", &format!("gameId={}", number(id)?))?["game"]))
}

/// The last goal of a match with `total` of them: its team, scorer and minute, once the feed has it.
fn last(g: &Value, total: u32) -> Option<(String, String, String)> {
    let goals: Vec<&Value> = list(&g["events"]).iter().filter(|e| e["eventType"]["id"] == 1).collect();
    let e = goals.last().filter(|_| goals.len() as u32 >= total)?;
    Some((id(&e["competitorId"]), s(&player(g, &e["playerId"])?["name"]), minute(e)))
}
pub fn scorer(m: &Match) -> Option<(String, String, String)> {
    last(&ask("game", &format!("gameId={}", number(&m.id)?))?["game"], m.sides[0].score + m.sides[1].score)
}

/// Egypt's football clubs in an answer, the league's first, with their names in English.
fn clubs(v: &Value) -> Vec<(i64, String)> {
    let mut l: Vec<&Value> = list(&v["competitors"]).iter().filter(|t| t["countryId"] == COUNTRY && t["sportId"] == 1 && t["type"] == 1 && t["gender"] != 2 && t["mainCompetitionId"].as_i64().is_some_and(|n| n > 0)).collect();
    // the national teams are the other feed's
    l.retain(|t| !t["nameForURL"].as_str().is_some_and(|n| n == "egypt" || n.starts_with("egypt-u") || n.contains("-u2") || n.contains("-u1")));
    l.sort_by_key(|t| t["mainCompetitionId"] != 552);
    l.into_iter().filter_map(|t| Some((t["id"].as_i64()?, name(t)))).collect()
}
/// Egypt's clubs by name, in English or Arabic, as matches::search says them. None: no answer.
pub fn search(text: &str) -> Option<Vec<[String; 3]>> {
    let arabic = !text.is_ascii();
    // the feed knows Arabic names in Arabic only, and not each with its hamza
    let text = text.replace(['أ', 'إ', 'آ'], "ا");
    let v = get_json(&format!("{FEED}/search/?langId={}&filter=competitors&query={}", if arabic { 27 } else { 1 }, encode_component(&text)), 15000).ok()?;
    let mut l = clubs(&v);
    l.truncate(6);
    if arabic && !l.is_empty() {
        let ids: Vec<String> = l.iter().map(|c| c.0.to_string()).collect();
        let v = ask("competitors", &format!("competitors={}", ids.join(",")))?;
        for c in &mut l {
            if let Some(t) = list(&v["competitors"]).iter().find(|t| t["id"] == c.0) {
                c.1 = name(t);
            }
        }
    }
    Some(l.into_iter().map(|(n, name)| [format!("x{n}"), name, "Egypt".into()]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(group: i64, home: f64, away: f64) -> Value {
        let goal = |team: i64, kind: i64, who: i64, more: i64| json!({ "competitorId": team, "gameTimeDisplay": "45'", "addedTime": more, "playerId": who, "eventType": { "id": 1, "subTypeId": kind } });
        json!({ "id": 9, "competitionId": 552, "competitionDisplayName": "Premier League", "startTime": "2027-01-02T20:00:00+00:00", "statusGroup": group, "statusText": "", "gameTimeDisplay": "67'",
            "homeCompetitor": { "id": 8200, "name": "Al Ahly SC", "symbolicName": "AHL", "score": home, "color": "#9A0B14", "lineups": { "formation": "4-3-3", "members": [{ "id": 1, "status": 1 }, { "id": 2, "status": 2 }] } },
            "awayCompetitor": { "id": 50877, "name": "Modern Sport FC", "symbolicName": "", "score": away },
            "members": [{ "id": 1, "name": "First Man", "shortName": "F. Man", "jerseyNumber": 7 }, { "id": 2, "name": "Second Man" }],
            "events": [goal(8200, 3, 1, 2), { "competitorId": 8200, "playerId": 1, "eventType": { "id": 2 } }, { "eventType": { "id": 12 } },
                { "competitorId": 8200, "gameTimeDisplay": "60'", "playerId": 2, "extraPlayers": [1], "eventType": { "id": 1000 } }, goal(50877, 2, 2, 0)] })
    }

    #[test]
    fn reads_a_match() {
        let m = one(&game(3, 1.0, 1.0)).unwrap();
        assert_eq!((m.id.as_str(), m.slug.as_str(), m.league.as_str(), m.stage, m.clock.as_str(), m.start), ("x9", LEAGUE, "Egyptian League", Stage::Live, "67'", 1_798_920_000_000.0));
        assert_eq!(m.sides.each_ref().map(|s| (s.id.as_str(), s.name.as_str(), s.short.as_str(), s.score, s.colors.len())), [("x8200", "Al Ahly", "AHL", 1, 1), ("x50877", "Modern Sport", "MOD", 1, 0)]);
        let soon = one(&game(2, -1.0, -1.0)).unwrap();
        assert_eq!((soon.stage, soon.sides[0].score), (Stage::Soon, 0));
        assert!(one(&game(4, -1.0, -1.0)).is_none(), "put off");
        assert!(read(&json!({ "games": [{}, { "statusGroup": 3 }] })).is_empty() && read(&Value::Null).is_empty());
        let half = json!({ "statusText": "Halftime" });
        let mut g = game(3, 0.0, 0.0);
        g["statusText"] = half["statusText"].clone();
        assert_eq!(one(&g).unwrap().clock, "HT");
    }

    #[test]
    fn reads_what_happened() {
        let d = detail(&game(3, 1.0, 1.0));
        assert_eq!(d.teams, [("4-3-3".into(), vec![Player { number: "7".into(), name: "F. Man".into(), yellow: true, red: false, row: 0 }]), (String::new(), vec![])]);
        let l: Vec<_> = d.moments.iter().map(|m| (m.what, m.side, m.at.as_str(), m.who.as_str(), m.with.as_str())).collect();
        assert_eq!(l, [(What::Goal, 0, "45'+2'", "F. Man (P)", ""), (What::Yellow, 0, "", "F. Man", ""), (What::Change, 0, "60'", "Second Man", "F. Man"), (What::Goal, 1, "45'", "Second Man (OG)", "")]);
        assert_eq!(last(&game(3, 1.0, 1.0), 2), Some(("x50877".into(), "Second Man".into(), "45'".into())));
        assert_eq!(last(&game(3, 2.0, 1.0), 3), None, "the feed hasn't got it yet");
        assert_eq!(detail(&Value::Null), Detail::default());
        // the guess of the day before
        let mut g = game(2, -1.0, -1.0);
        g["homeCompetitor"]["lineups"]["status"] = json!("NotConfirmed");
        g["lineupsStatus"] = json!(2);
        assert!(detail(&g).teams[0].1.is_empty() && !one(&g).unwrap().lineup);
        g["lineupsStatus"] = json!(3);
        assert!(one(&g).unwrap().lineup);
    }

    #[test]
    fn reads_the_standings() {
        let row = |id: i64, rank: i64, group: Value| json!({ "competitor": { "id": id, "name": "Zed FC" }, "position": rank, "groupNum": group, "gamePlayed": 13, "ratio": -22.0, "points": 37.0 });
        let t = |groups: Value, l: [Value; 2]| places(&json!({ "standings": [{ "isCurrentStage": false }, { "isCurrentStage": true, "groups": groups, "rows": l }] }));
        let said = |l: Vec<Line>| l.iter().map(|l| match l { Line::Group(g) => g.clone(), Line::Place(p) => format!("{} {} {} {}", p.id, p.name, p.of[4], p.of[5]) }).collect::<Vec<_>>();
        assert_eq!(said(t(Value::Null, [row(2, 2, Value::Null), row(1, 1, Value::Null)])), ["x1 Zed -22 37", "x2 Zed -22 37"]);
        let groups = json!([{ "num": 1, "name": "Championship" }, { "num": 2, "name": "Relegation" }]);
        assert_eq!(said(t(groups.clone(), [row(1, 1, json!(1)), row(2, 1, json!(2))])), ["Championship", "x1 Zed -22 37", "Relegation", "x2 Zed -22 37"]);
        assert_eq!(said(t(groups, [row(1, 1, Value::Null), row(2, 2, Value::Null)])).len(), 2);
        assert!(places(&Value::Null).is_empty());
    }

    #[test]
    fn finds_the_clubs() {
        let t = |id: i64, url: &str, country: i64, sport: i64, league: i64| json!({ "id": id, "name": url, "nameForURL": url, "countryId": country, "sportId": sport, "type": 1, "mainCompetitionId": league });
        let v = json!({ "competitors": [t(1, "ismaily", 131, 1, 6994), t(2, "al-ahly-sc", 131, 1, 552), t(3, "shabab", 124, 1, 549), t(4, "al-ahly", 131, 8, 8935), t(5, "egypt", 131, 1, 5930), t(6, "zed-fc-u21", 131, 1, 571), t(7, "youth", 131, 1, 0)] });
        assert_eq!(clubs(&v).iter().map(|c| c.0).collect::<Vec<_>>(), [2, 1]);
        assert_eq!((number("x8200"), number("8200"), number("x8/2"), number("x")), (Some("8200"), None, None, None));
    }

    /// The real feed: `cargo test -- --ignored real_egypt --nocapture`
    #[test]
    #[ignore]
    fn real_egypt() {
        let l = standings(LEAGUE).unwrap();
        println!("{l:?}");
        assert!(l.len() >= 18 && matches!(&l[0], Line::Place(p) if p.of[4].starts_with('+')));
        assert_eq!(teams(LEAGUE).unwrap()["sports"][0]["leagues"][0]["teams"].as_array().unwrap().len(), 20);
        let c = coming("x8200").unwrap();
        println!("{:?}", c.iter().map(|m| (&m.league, &m.sides[0].name, &m.sides[1].name, m.start)).collect::<Vec<_>>());
        // 28 December 2026
        let d = on_day(LEAGUE, 1_798_480_800_000.0).unwrap();
        println!("{:?}", d.iter().map(|m| (&m.id, &m.sides[0].name, m.sides[0].score, m.sides[1].score, &m.sides[1].name)).collect::<Vec<_>>());
        println!("{:?}\n{:?}", page("x4804924"), scorer(d.iter().find(|m| m.id == "x4804924").unwrap()));
        for q in ["ahly", "الأهلي", "zamalek", "البنك الأهلي", "الإسماعيلي", "liverpool"] {
            println!("{q}: {:?}", search(q));
        }
        assert_eq!(search("الزمالك").unwrap()[0], ["x8201", "Zamalek", "Egypt"]);
    }
}
