//! Live matches: Barcelona's in every competition, and the day's in the Spanish league and the
//! Champions League.
//! shortcut: ESPN's own page feed, free and without a key but not a promised one; a paid source if it stops
use std::collections::HashMap;

use nova_core::http::{get_json, request};
use serde_json::Value;

use crate::{prayer::hour, timer::days};

/// Barcelona
pub const TEAM: &str = "83";
const LEAGUES: [&str; 2] = ["esp.1", "uefa.champions"];
/// only Barcelona's matches are kept of these
const CUPS: [&str; 2] = ["esp.copa_del_rey", "esp.super_cup"];
const FEED: &str = "https://site.api.espn.com/apis/site/v2/sports/soccer";
const MINUTE: f64 = 60e3;
const HOUR: f64 = 60.0 * MINUTE;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Stage {
    #[default]
    Soon,
    Live,
    Over,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Side {
    pub id: String,
    pub name: String,
    pub short: String,
    pub score: u32,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Match {
    pub id: String,
    pub league: String,
    pub slug: String,
    /// ms since 1970
    pub start: f64,
    /// the hour isn't set yet
    pub tbd: bool,
    pub stage: Stage,
    /// "67'", "HT"
    pub clock: String,
    /// home, away
    pub sides: [Side; 2],
    /// the last goal's team, scorer and minute
    pub goal: Option<(String, String, String)>,
}

impl Match {
    pub fn ours(&self) -> bool {
        self.sides.iter().any(|s| s.id == TEAM)
    }
    fn total(&self) -> u32 {
        self.sides[0].score + self.sides[1].score
    }
}

/// "2027-01-02T20:00Z"
fn ms(date: &str) -> Option<f64> {
    let (d, t) = date.strip_suffix('Z')?.split_once('T')?;
    let n = |s: &str, by: char| s.split(by).map(|v| v.parse::<i64>().ok()).collect::<Option<Vec<_>>>();
    let (d, t) = (n(d, '-')?, n(t, ':')?);
    (d.len() == 3 && t.len() >= 2).then(|| (days(d[0], d[1], d[2]) * 1440 + t[0] * 60 + t[1]) as f64 * MINUTE)
}

fn one(e: &Value, league: &Value) -> Option<Match> {
    let league = if e["league"].is_object() { &e["league"] } else { league };
    let c = &e["competitions"][0];
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let side = |which: &str| {
        let t = c["competitors"].as_array()?.iter().find(|t| t["homeAway"] == which)?;
        // the scoreboard says "2", the team's own list { displayValue: "2" }
        let score = t["score"].as_str().or(t["score"]["displayValue"].as_str());
        let t = &t["team"];
        Some(Side { id: s(&t["id"]), name: s(&t["displayName"]), short: s(&t["abbreviation"]), score: score.and_then(|v| v.parse().ok()).unwrap_or(0) })
    };
    let status = &c["status"];
    let stage = match status["type"]["state"].as_str()? {
        "pre" => Stage::Soon,
        "in" => Stage::Live,
        _ => Stage::Over,
    };
    let goal = c["details"].as_array().and_then(|d| d.iter().rev().find(|d| d["scoringPlay"] == true && d["shootout"] != true));
    Some(Match {
        id: s(&e["id"]),
        league: s(if league["shortName"].is_string() { &league["shortName"] } else { &league["name"] }).trim_start_matches("Spanish ").into(),
        slug: s(&league["slug"]),
        start: ms(e["date"].as_str()?)?,
        tbd: e["timeValid"] == false,
        stage,
        clock: if status["type"]["name"] == "STATUS_HALFTIME" { "HT".into() } else { s(&status["displayClock"]) },
        sides: [side("home")?, side("away")?],
        goal: goal.map(|g| (s(&g["team"]["id"]), s(&g["athletesInvolved"][0]["displayName"]), s(&g["clock"]["displayValue"]))),
    })
}

/// What a scoreboard or a team's list says; a match it can't read is left out.
fn read(v: &Value) -> Vec<Match> {
    v["events"].as_array().map_or(vec![], |l| l.iter().filter_map(|e| one(e, &v["leagues"][0])).collect())
}

/// Barcelona's coming matches, soonest first. None: no answer.
fn coming() -> Option<Vec<Match>> {
    let mut l = read(&get_json(&format!("{FEED}/all/teams/{TEAM}/schedule?fixture=true"), 15000).ok()?);
    l.sort_by(|a, b| a.start.total_cmp(&b.start));
    Some(l)
}

/// One league's matches on the day `at` is in (the feed's days are New York's).
fn on_day(slug: &str, at: f64) -> Option<Vec<Match>> {
    let (y, m, d) = nova_core::log::civil(((at - 5.0 * HOUR) / (24.0 * HOUR)).floor() as i64);
    Some(read(&get_json(&format!("{FEED}/{slug}/scoreboard?dates={y}{m:02}{d:02}"), 15000).ok()?))
}

/// Both leagues' matches on a day, and Barcelona's cup match.
fn today(at: f64) -> Option<Vec<Match>> {
    let mut l: Vec<Match> = LEAGUES.iter().map(|s| on_day(s, at)).collect::<Option<Vec<_>>>()?.concat();
    l.extend(CUPS.iter().filter_map(|s| on_day(s, at)).flatten().filter(Match::ours));
    Some(l)
}

/// A match that is on, or should be.
fn near(m: &Match, now: f64) -> bool {
    m.stage == Stage::Live || (m.stage == Stage::Soon && now >= m.start - 2.0 * MINUTE && now < m.start + 3.0 * HOUR)
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Goal {
    /// 0 home, 1 away
    pub side: usize,
    /// empty until the feed names the scorer
    pub by: String,
    pub at: String,
}

/// A goal between two looks at the same match (one taken back by the referee is not).
fn scored(was: &Match, is: &Match) -> Option<Goal> {
    if was.id != is.id || was.stage == Stage::Over || is.stage == Stage::Soon || is.total() <= was.total() {
        return None;
    }
    let side = (is.sides[1].score > was.sides[1].score) as usize;
    let told = is.goal.clone().filter(|g| was.goal.as_ref() != Some(g) && g.0 == is.sides[side].id);
    let (_, by, at) = told.unwrap_or((String::new(), String::new(), is.clock.clone()));
    Some(Goal { side, by, at })
}

/// What the island shows of them.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct View {
    /// Barcelona's: on now, today's, or the next
    pub big: Match,
    /// the day and the hour of `big`
    pub when: (String, String),
    /// the rest of today's, then Barcelona's next, each with when it is
    pub rows: Vec<(Match, String)>,
    /// how many rows are scrolled past
    pub at: usize,
    /// just scored
    pub goal: Option<Goal>,
}
impl View {
    pub fn live(&self) -> bool {
        self.big.stage == Stage::Live
    }
}

/// "Today" and "10:00 PM"
fn when(m: &Match, now: f64, zone: &str) -> (String, String) {
    let (Some(a), Some(b)) = (nova_prayer::wall(zone, m.start), nova_prayer::wall(zone, now)) else { return Default::default() };
    let day = |f: &nova_prayer::icu::Fields| days(f.year as i64, f.month as i64, f.day as i64);
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let name = match day(&a) - day(&b) {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        2..=6 => ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][(day(&a) + 4).rem_euclid(7) as usize].into(),
        _ => format!("{} {}", a.day, MONTHS[a.month as usize - 1]),
    };
    (name, if m.tbd { String::new() } else { hour(a.hour, a.minute) })
}

/// What to ask the feed for; run() waits for the answers, on a thread of its own.
pub struct Order {
    coming: bool,
    today: bool,
    ours: Option<Match>,
    crests: Vec<String>,
    now: f64,
}
#[derive(Default)]
pub struct News {
    coming: Option<Vec<Match>>,
    today: Option<Vec<Match>>,
    ours: Option<Match>,
    crests: Vec<(String, Vec<u8>)>,
}
impl Order {
    pub fn run(self) -> News {
        let mut n = News { coming: self.coming.then(coming).flatten(), today: self.today.then(|| today(self.now)).flatten(), ..Default::default() };
        if let Some(m) = self.ours {
            n.ours = on_day(&m.slug, m.start).and_then(|l| l.into_iter().find(|x| x.id == m.id));
        }
        // the ids go into an address: numbers only
        let mut ids: Vec<&String> = n.coming.iter().chain(&n.today).flatten().flat_map(|m| &m.sides).map(|s| &s.id).filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()) && !self.crests.contains(i)).collect();
        ids.sort();
        ids.dedup();
        let pic = |id: &String| request("GET", &format!("https://a.espncdn.com/combiner/i?img=/i/teamlogos/soccer/500/{id}.png&w=96&h=96"), "", None, 10000).ok().filter(|r| r.ok()).map(|r| (id.clone(), r.body));
        n.crests = ids.into_iter().filter_map(pic).collect();
        n
    }
}

#[derive(Default)]
pub struct Matches {
    coming: Vec<Match>,
    today: Vec<Match>,
    ours: Option<Match>,
    coming_at: f64,
    today_at: f64,
    ours_at: f64,
    asked_at: f64,
    asking: bool,
    /// the clubs' pictures as they came
    pub crests: HashMap<String, Vec<u8>>,
}
impl Matches {
    /// What is due: the lists four times a day, the scores every minute while they are looked at,
    /// and Barcelona's own match every 20 s while it is on.
    pub fn order(&mut self, now: f64, seen: bool) -> Option<Order> {
        let (coming, today) = (now >= self.coming_at + 6.0 * HOUR, now >= self.today_at + if seen { MINUTE } else { 6.0 * HOUR });
        let ours = self.ours.clone().filter(|m| near(m, now) && now >= self.asked_at + 20e3);
        if self.asking || !(coming || today || ours.is_some()) {
            return None;
        }
        // no answer: again in five minutes
        let again = now - 6.0 * HOUR + 5.0 * MINUTE;
        if coming {
            self.coming_at = again;
        }
        if today {
            self.today_at = again;
        }
        (self.asked_at, self.asking) = (now, true);
        Some(Order { coming, today, ours, crests: self.crests.keys().cloned().collect(), now })
    }

    /// The answers. A goal is said only if the last look was a moment ago.
    pub fn news(&mut self, n: News, now: f64) -> Option<Goal> {
        self.asking = false;
        self.crests.extend(n.crests);
        if let Some(mut l) = n.coming {
            l.truncate(8);
            (self.coming, self.coming_at) = (l, now);
        }
        if let Some(l) = n.today {
            (self.today, self.today_at) = (l, now);
        }
        if let Some(m) = n.ours {
            self.today.iter_mut().chain(&mut self.coming).filter(|x| x.id == m.id).for_each(|x| *x = m.clone());
        }
        let on = |m: &&Match| m.stage == Stage::Live || now < m.start + 3.0 * HOUR;
        let next = self.today.iter().find(|m| m.ours()).or_else(|| self.coming.iter().find(on)).cloned();
        let was = std::mem::replace(&mut self.ours, next);
        let recent = now - std::mem::replace(&mut self.ours_at, now) < 2.0 * MINUTE;
        recent.then(|| scored(was.as_ref()?, self.ours.as_ref()?)).flatten()
    }

    pub fn view(&self, now: f64, zone: &str) -> Option<View> {
        let big = self.ours.clone()?;
        let row = |m: &Match| {
            let (day, hour) = when(m, now, zone);
            (m.clone(), if day == "Today" { hour } else if hour.is_empty() { day } else { format!("{day}, {hour}") })
        };
        let mut rows: Vec<_> = self.today.iter().filter(|m| m.id != big.id).map(row).collect();
        rows.sort_by(|(a, _), (b, _)| (a.stage != Stage::Live, a.stage == Stage::Over, a.start).partial_cmp(&(b.stage != Stage::Live, b.stage == Stage::Over, b.start)).unwrap());
        let next = self.coming.iter().filter(|m| m.id != big.id && m.start > now && !self.today.iter().any(|t| t.id == m.id));
        rows.extend(next.map(row));
        Some(View { when: when(&big, now, zone), big, rows, ..Default::default() })
    }

    /// A made-up match, to look at the drawing.
    pub fn made_up(&mut self, now: f64, score: u32) -> Option<Goal> {
        let side = |id: &str, name: &str, short: &str, score| Side { id: id.into(), name: name.into(), short: short.into(), score };
        let m = Match { id: "1".into(), league: "LALIGA".into(), start: now, stage: Stage::Live, clock: "67'".into(), sides: [side(TEAM, "Barcelona", "BAR", score), side("86", "Real Madrid", "RMA", 1)], goal: Some((TEAM.into(), "A Scorer".into(), format!("{score}'"))), ..Default::default() };
        self.news(News { today: Some(vec![m]), ..Default::default() }, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn board(state: &str, home: &str, away: &str) -> Value {
        let team = |id: &str, which: &str, score: &str| json!({ "homeAway": which, "score": score, "team": { "id": id, "displayName": id, "abbreviation": id } });
        let goal = |by: &str, shootout: bool| json!({ "scoringPlay": true, "shootout": shootout, "clock": { "displayValue": "67'" }, "team": { "id": "83" }, "athletesInvolved": [{ "displayName": by }] });
        json!({ "leagues": [{ "slug": "esp.1", "name": "Spanish LALIGA" }], "events": [
            { "id": "broken" },
            { "id": "7", "date": "2027-01-02T20:00Z", "competitions": [{
                "status": { "displayClock": "67'", "type": { "state": state, "name": "" } },
                "competitors": [team("88", "home", home), team("83", "away", away)],
                "details": [goal("First", false), goal("Last", false), { "scoringPlay": false }, goal("Penalty", true)] }] }] })
    }

    #[test]
    fn reads_a_scoreboard() {
        let l = read(&board("in", "1", "2"));
        let m = &l[0];
        assert_eq!((l.len(), m.start, m.stage, m.ours(), m.slug.as_str()), (1, 1_798_920_000_000.0, Stage::Live, true, "esp.1"));
        assert_eq!((m.sides[0].score, m.sides[1].score, m.goal.as_ref().unwrap().1.as_str()), (1, 2, "Last"));
        assert!(read(&json!({})).is_empty());
    }

    #[test]
    fn a_goal_is_told_once() {
        let at = |s: &str, h: &str, a: &str| read(&board(s, h, a)).remove(0);
        let goal = |a: &Match, b: &Match| scored(a, b).map(|g| (g.side, g.by));
        // the feed's last goal is the one it had before: nobody is named
        assert_eq!(goal(&at("in", "0", "0"), &at("in", "0", "1")), Some((1, String::new())));
        let before = Match { goal: None, ..at("in", "0", "0") };
        assert_eq!(goal(&before, &at("in", "0", "1")), Some((1, "Last".into())));
        assert_eq!(goal(&before, &at("post", "1", "0")), Some((0, String::new())), "the named one is the other team's");
        assert_eq!(goal(&at("in", "0", "1"), &at("in", "0", "1")), None);
        assert_eq!(goal(&at("in", "0", "1"), &at("in", "0", "0")), None, "taken back");
        assert_eq!(goal(&at("post", "0", "0"), &at("post", "0", "1")), None);
    }

    #[test]
    fn asks_often_only_around_the_match() {
        let l = |s: &str, away: &str| read(&board(s, "0", away));
        let t = l("pre", "0")[0].start;
        let mut g = Matches::default();
        let what = |o: Option<Order>| o.map(|o| (o.coming, o.today, o.ours.is_some()));
        let mut now = t - 5.0 * HOUR;
        assert_eq!(what(g.order(now, false)), Some((true, true, false)));
        assert_eq!(what(g.order(now, false)), None, "it waits for the answer");
        g.news(News { coming: Some(l("pre", "0")), today: Some(vec![]), ..Default::default() }, now);
        assert_eq!(what(g.order(now + 10.0 * MINUTE, false)), None);
        assert_eq!(what(g.order(now + 10.0 * MINUTE, true)), Some((false, true, false)), "the tab is open");
        // no answer: five minutes later
        g.news(News::default(), now + 10.0 * MINUTE);
        assert_eq!(what(g.order(now + 14.0 * MINUTE, false)), None);
        assert_eq!(what(g.order(now + 15.0 * MINUTE, false)), Some((false, true, false)));
        now = t - MINUTE;
        g.news(News { today: Some(vec![]), ..Default::default() }, now);
        assert_eq!(what(g.order(now, false)), Some((false, false, true)));
        assert_eq!(g.news(News { ours: l("in", "0").pop(), ..Default::default() }, now), None);
        assert!(g.view(now, "Africa/Cairo").unwrap().live());
        assert_eq!(what(g.order(now + 10e3, false)), None);
        assert_eq!(what(g.order(now + 20e3, false)), Some((false, false, true)));
        assert!(g.news(News { ours: l("in", "1").pop(), ..Default::default() }, now + 21e3).is_some());
        // a goal seen long after is not news
        assert_eq!(g.news(News { ours: l("in", "2").pop(), ..Default::default() }, now + HOUR), None);
        g.news(News { ours: l("post", "2").pop(), ..Default::default() }, now + 2.0 * HOUR);
        assert!(g.order(now + 2.0 * HOUR + MINUTE, false).is_none_or(|o| o.ours.is_none()), "over");
        assert_eq!(g.view(now, "Africa/Cairo").unwrap().when, ("Today".into(), "10:00 PM".into()));
    }

    /// The real feed: `cargo test -- --ignored real_feed --nocapture`
    #[test]
    #[ignore]
    fn real_feed() {
        let at = days(2027, 1, 2) as f64 * 24.0 * HOUR + 12.0 * HOUR;
        let mut g = Matches::default();
        let n = g.order(at, false).unwrap().run();
        g.news(n, at);
        let v = g.view(at, "Africa/Cairo").unwrap();
        println!("{} {} {:?}, crests {:?}", v.big.sides[0].name, v.big.sides[1].name, v.when, g.crests.iter().map(|c| (c.0, c.1.len())).collect::<Vec<_>>());
        println!("{:#?}", v.rows.iter().map(|(m, w)| format!("{} {}-{} {w}", m.league, m.sides[0].name, m.sides[1].name)).collect::<Vec<_>>());
        assert!(g.coming.iter().all(Match::ours) && v.big.ours());
    }
}
