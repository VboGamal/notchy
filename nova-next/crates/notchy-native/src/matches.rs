//! Live matches: the chosen team's in every competition, and the day's in the chosen leagues.
//! Barcelona, the Spanish league and the Champions League until Settings says otherwise.
//! shortcut: ESPN's own page feed, free and without a key but not a promised one; a paid source if it stops
use std::{collections::HashMap, sync::Arc};

use nova_core::{http::{encode_component, get_json, request}, settings::Store};
use serde_json::{json, Value};

use crate::{paint::Rgba, prayer::hour, scene::css_color, timer::days};

const FILE: &str = "matches.json";
/// The feed's name for each league offered in Settings, its name there and its picture's number.
const LEAGUES: [(&str, &str, &str); 12] = [
    ("esp.1", "La Liga", "15"),
    ("uefa.champions", "Champions League", "2"),
    ("eng.1", "Premier League", "23"),
    ("ita.1", "Serie A", "12"),
    ("ger.1", "Bundesliga", "10"),
    ("fra.1", "Ligue 1", "9"),
    ("ksa.1", "Saudi League", "2488"),
    ("caf.champions", "CAF Champions", "2391"),
    ("uefa.europa", "Europa League", "2310"),
    ("por.1", "Primeira Liga", "14"),
    ("caf.nations", "Africa Cup", "76"),
    ("fifa.world", "World Cup", "4"),
];
const FEED: &str = "https://site.api.espn.com/apis/site/v2/sports/soccer";
/// How many lines of the standings are in sight.
pub const LINES: usize = 5;
const MINUTE: f64 = 60e3;
const HOUR: f64 = 60.0 * MINUTE;

/// What Settings chose to follow.
#[derive(Clone, PartialEq, Debug)]
pub struct Follow {
    pub on: bool,
    /// the feed's number and name of the team
    pub team: (String, String),
    pub leagues: Vec<&'static str>,
}
impl Default for Follow {
    fn default() -> Self {
        Follow { on: true, team: ("83".into(), "Barcelona".into()), leagues: vec!["esp.1", "uefa.champions"] }
    }
}
impl Follow {
    pub fn load(s: &Store) -> Follow {
        s.load(FILE).map_or_else(Follow::default, |v| Follow::default().with(&v))
    }
    pub fn save(&self, s: &Store) {
        let _ = s.save(FILE, &json!({ "on": self.on, "team": self.team, "leagues": self.leagues }));
    }
    /// These, with what `v` says of them; the team's number goes into an address, so digits only.
    pub fn with(mut self, v: &Value) -> Follow {
        if let Some(on) = v["on"].as_bool() {
            self.on = on;
        }
        if let (Some(id), Some(name)) = (v["team"][0].as_str().filter(|i| number(i)), v["team"][1].as_str()) {
            self.team = (id.into(), name.into());
        }
        if let Some(l) = v["leagues"].as_array() {
            self.leagues = LEAGUES.iter().map(|(slug, ..)| *slug).filter(|s| l.iter().any(|v| v == s)).collect();
        }
        self
    }
    /// For Settings: the choice, and what there is to choose from.
    pub fn page(&self) -> Value {
        json!({ "on": self.on, "team": self.team, "leagues": self.leagues, "all": LEAGUES })
    }
}

fn number(id: &str) -> bool {
    !id.is_empty() && id.len() < 12 && id.bytes().all(|b| b.is_ascii_digit())
}

/// Clubs' or leagues' pictures by their numbers; one that doesn't come is left out.
pub fn pictures(leagues: bool, ids: &[String]) -> Vec<(String, Vec<u8>)> {
    let from = if leagues { "leaguelogos/soccer/500-dark" } else { "teamlogos/soccer/500" };
    let one = |id: &String| request("GET", &format!("https://a.espncdn.com/combiner/i?img=/i/{from}/{id}.png&w=96&h=96"), "", None, 10000).ok().filter(|r| r.ok()).map(|r| (id.clone(), r.body));
    let ids: Vec<_> = ids.iter().filter(|i| number(i)).collect();
    // six at a time
    ids.chunks(6).flat_map(|c| std::thread::scope(|s| c.iter().map(|id| s.spawn(|| one(id))).collect::<Vec<_>>().into_iter().filter_map(|t| t.join().ok()?).collect::<Vec<_>>())).collect()
}

/// Clubs and national teams by name, as [number, name, where it plays]. None: no answer.
pub fn search(name: &str) -> Option<Vec<[String; 3]>> {
    let v = get_json(&format!("https://site.web.api.espn.com/apis/search/v2?query={}&limit=12&type=team", encode_component(name)), 15000).ok()?;
    let teams = v["results"].as_array().into_iter().flatten().flat_map(|r| r["contents"].as_array().into_iter().flatten());
    let one = |t: &Value| {
        // football's number is 600
        let id = t["uid"].as_str()?.strip_prefix("s:600~t:").filter(|i| number(i))?;
        Some([id.into(), t["displayName"].as_str()?.into(), t["subtitle"].as_str().unwrap_or("").into()])
    };
    Some(teams.filter_map(one).take(6).collect())
}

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
    /// its shirt's
    pub colors: Vec<Rgba>,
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
    fn has(&self, team: &str) -> bool {
        self.sides.iter().any(|s| s.id == team)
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
        Some(Side { id: s(&t["id"]), name: s(&t["displayName"]), short: s(&t["abbreviation"]), score: score.and_then(|v| v.parse().ok()).unwrap_or(0), colors: ["color", "alternateColor"].iter().filter_map(|c| css_color(&format!("#{}", t[*c].as_str()?))).collect() })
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

/// The team's coming matches, soonest first. None: no answer.
fn coming(team: &str) -> Option<Vec<Match>> {
    let mut l = read(&get_json(&format!("{FEED}/all/teams/{team}/schedule?fixture=true"), 15000).ok()?);
    l.sort_by(|a, b| a.start.total_cmp(&b.start));
    Some(l)
}

/// The feed's days are New York's.
fn day(at: f64) -> i64 {
    ((at - 5.0 * HOUR) / (24.0 * HOUR)).floor() as i64
}

/// One league's matches on the day `at` is in.
fn on_day(slug: &str, at: f64) -> Option<Vec<Match>> {
    let (y, m, d) = nova_core::log::civil(day(at));
    Some(read(&get_json(&format!("{FEED}/{slug}/scoreboard?dates={y}{m:02}{d:02}"), 15000).ok()?))
}

/// A line of a league's standings.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub rank: u32,
    /// played, won, drawn, lost, goal difference, points
    pub of: [String; 6],
}

/// What the standings show, line by line.
#[derive(Clone, PartialEq, Debug)]
pub enum Line {
    /// "Group A", over its teams
    Group(String),
    Place(Place),
}

fn places(v: &Value) -> Vec<Line> {
    let groups = v["children"].as_array().map_or(&[][..], |g| g);
    let one = |e: &Value| {
        let stat = |name: &str| e["stats"].as_array()?.iter().find(|s| s["name"] == name)?["displayValue"].as_str().map(String::from);
        let (id, name) = (e["team"]["id"].as_str()?.to_string(), e["team"]["displayName"].as_str()?.to_string());
        let of = ["gamesPlayed", "wins", "ties", "losses", "pointDifferential", "points"].map(|n| stat(n).unwrap_or_default());
        Some(Place { id, name, rank: stat("rank")?.parse().ok()?, of })
    };
    let in_group = |g: &Value| {
        let mut l: Vec<Place> = g["standings"]["entries"].as_array().into_iter().flatten().filter_map(one).collect();
        l.sort_by_key(|p| p.rank);
        // "2026-27 CAF Champions League - Group A"
        let name = (groups.len() > 1).then(|| Line::Group(g["name"].as_str().unwrap_or("").rsplit(" - ").next().unwrap_or("").into()));
        name.into_iter().chain(l.into_iter().map(Line::Place)).collect::<Vec<_>>()
    };
    groups.iter().flat_map(in_group).collect()
}

/// A league's standings. None: no answer.
fn standings(slug: &str) -> Option<Vec<Line>> {
    Some(places(&get_json(&format!("https://site.api.espn.com/apis/v2/sports/soccer/{slug}/standings"), 15000).ok()?))
}

/// A match that isn't over as far as is known, past its start.
fn begun(m: &Match, now: f64) -> bool {
    m.stage != Stage::Over && now >= m.start - 2.0 * MINUTE
}

/// A match that is on, or should be.
fn near(m: &Match, now: f64) -> bool {
    m.stage == Stage::Live || (begun(m, now) && now < m.start + 3.0 * HOUR)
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
    /// the team's: on now, today's, or the next; with none known, the day's first
    pub big: Match,
    /// `big` is the team's
    pub ours: bool,
    /// a league is followed, so there are standings to turn to
    pub leagues: bool,
    /// the standings, shown in place of the matches
    pub table: Option<Table>,
    /// the day and the hour of `big`
    pub when: (String, String),
    /// the rest of today's, then the team's next, each with when it is
    pub rows: Vec<(Match, String)>,
    /// how many rows are scrolled past
    pub at: usize,
    /// just scored
    pub goal: Option<Goal>,
}
impl View {
    pub fn live(&self) -> bool {
        self.ours && self.big.stage == Stage::Live
    }
}
/// One league's standings, or the leagues to choose from.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Table {
    pub name: &'static str,
    /// the followed team's number
    pub team: String,
    /// there are matches to go back to
    pub back: bool,
    /// other leagues are followed too
    pub many: bool,
    /// choosing: their names
    pub choose: Option<Vec<&'static str>>,
    /// None until they come
    pub lines: Option<Arc<Vec<Line>>>,
    /// the first line in sight
    pub at: usize,
}
impl Table {
    pub fn len(&self) -> usize {
        self.choose.as_ref().map_or_else(|| self.lines.as_ref().map_or(0, |l| l.len()), |l| l.len())
    }
}
/// The team's line in sight, last.
fn home(l: &[Line], team: &str) -> usize {
    l.iter().position(|l| matches!(l, Line::Place(p) if p.id == team)).map_or(0, |i| (i + 1).saturating_sub(LINES))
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
    follow: Follow,
    coming: bool,
    /// the whole day's
    today: bool,
    /// or only these leagues' scores
    scores: Vec<String>,
    table: Option<&'static str>,
    ours: Option<Match>,
    /// the team's coming matches as they are known
    known: Vec<Match>,
    crests: Vec<String>,
    now: f64,
}
#[derive(Default)]
pub struct News {
    follow: Follow,
    coming: Option<Vec<Match>>,
    today: Option<Vec<Match>>,
    scores: Vec<(String, Vec<Match>)>,
    table: Option<(&'static str, Vec<Line>)>,
    ours: Option<Match>,
    crests: Vec<(String, Vec<u8>)>,
}
impl Order {
    pub fn run(self) -> News {
        let team = &self.follow.team.0;
        let mut n = News { coming: self.coming.then(|| coming(team)).flatten(), ..Default::default() };
        let of = |slug: &str| Some(on_day(slug, self.now)?.into_iter().filter(|m| self.follow.leagues.contains(&slug) || m.has(team)).collect::<Vec<_>>());
        if self.today {
            // its cups: the ones it plays in today
            let mut cups: Vec<_> = n.coming.as_ref().unwrap_or(&self.known).iter().filter(|m| day(m.start) == day(self.now) && !self.follow.leagues.contains(&m.slug.as_str())).map(|m| m.slug.as_str()).collect();
            cups.dedup();
            let l: Option<Vec<_>> = self.follow.leagues.iter().map(|s| of(s)).collect();
            n.today = l.map(|l| l.into_iter().chain(cups.into_iter().filter_map(of)).flatten().collect());
        }
        n.scores = self.scores.iter().filter_map(|s| Some((s.clone(), of(s)?))).collect();
        if let Some(m) = self.ours {
            n.ours = on_day(&m.slug, m.start).and_then(|l| l.into_iter().find(|x| x.id == m.id));
        }
        n.table = self.table.and_then(|s| Some((s, standings(s)?)));
        let teams = n.table.iter().flat_map(|t| &t.1).filter_map(|l| if let Line::Place(p) = l { Some(&p.id) } else { None });
        let mut ids: Vec<String> = n.coming.iter().chain(&n.today).flatten().flat_map(|m| &m.sides).map(|s| &s.id).chain(teams).cloned().filter(|i| !self.crests.contains(i)).collect();
        ids.sort();
        ids.dedup();
        n.crests = pictures(false, &ids);
        n.follow = self.follow;
        n
    }
}

#[derive(Default)]
pub struct Matches {
    follow: Follow,
    coming: Vec<Match>,
    today: Vec<Match>,
    ours: Option<Match>,
    /// when to ask for each next
    coming_due: f64,
    today_due: f64,
    scores_at: f64,
    ours_at: f64,
    asked_at: f64,
    asking: bool,
    /// the team's matches came once, some or none
    known: bool,
    /// the standings by league, and when to ask for each again
    tables: HashMap<&'static str, (f64, Option<Arc<Vec<Line>>>)>,
    /// what the tab shows: the standings of which followed league, choosing another, the first
    /// line in sight (the team's own until it is scrolled) and the first league
    table: bool,
    league: usize,
    choosing: bool,
    at: Option<usize>,
    choose_at: usize,
    /// the clubs' pictures as they came
    pub crests: HashMap<String, Vec<u8>>,
}
impl Matches {
    /// Another choice starts over; an answer still on its way to the last one is dropped.
    pub fn follow(&mut self, f: Follow) {
        if self.follow != f {
            *self = Matches { follow: f, asking: self.asking, crests: std::mem::take(&mut self.crests), ..Default::default() };
        }
    }

    /// The league whose standings the tab shows.
    fn shown(&self) -> Option<&'static str> {
        let none = self.ours.is_none() && self.today.is_empty();
        self.follow.leagues.get(self.league).filter(|_| self.table || (self.known && none)).copied()
    }

    /// The tab's buttons: 0 the matches, 1 the standings, 2 the league's name, 3 and on the leagues in sight.
    pub fn press(&mut self, i: usize) {
        match i {
            0 | 1 => (self.table, self.choosing) = (i == 1, false),
            2 => (self.choosing, self.choose_at) = (!self.choosing, self.league.min(self.follow.leagues.len().saturating_sub(LINES))),
            _ => (self.league, self.choosing, self.at) = (self.choose_at + i - 3, false, None),
        }
    }
    /// One line down or up.
    pub fn scroll(&mut self, t: &Table, down: bool) {
        let at = if down { (t.at + 1).min(t.len().saturating_sub(LINES)) } else { t.at.saturating_sub(1) };
        if self.choosing {
            self.choose_at = at;
        } else {
            self.at = Some(at);
        }
    }

    /// What is due: the lists four times a day, the scores of the leagues with a match on every
    /// minute while they are looked at, and the team's own match every 20 s while it is on.
    pub fn order(&mut self, now: f64, seen: bool) -> Option<Order> {
        let (coming, today) = (now >= self.coming_due, now >= self.today_due);
        let ours = self.ours.clone().filter(|m| near(m, now) && now >= self.asked_at + 20e3);
        let mut scores: Vec<String> = vec![];
        let table = self.shown().filter(|s| seen && now >= self.tables.get(s).map_or(0.0, |t| t.0));
        if seen && self.shown().is_none() && !today && now >= self.scores_at + MINUTE {
            scores.extend(self.today.iter().filter(|m| begun(m, now)).map(|m| m.slug.clone()));
            scores.sort();
            scores.dedup();
        }
        if !self.follow.on || self.asking || !(coming || today || !scores.is_empty() || table.is_some() || ours.is_some()) {
            return None;
        }
        // no answer: again in five minutes
        if coming {
            self.coming_due = now + 5.0 * MINUTE;
        }
        if today {
            self.today_due = now + 5.0 * MINUTE;
        }
        if today || !scores.is_empty() {
            self.scores_at = now;
        }
        if let Some(s) = table {
            self.tables.entry(s).or_default().0 = now + MINUTE;
        }
        (self.asked_at, self.asking) = (now, true);
        Some(Order { follow: self.follow.clone(), coming, today, scores, table, ours, known: self.coming.clone(), crests: self.crests.keys().cloned().collect(), now })
    }

    /// The answers. A goal is said only if the last look was a moment ago.
    pub fn news(&mut self, n: News, now: f64) -> Option<Goal> {
        self.asking = false;
        self.crests.extend(n.crests);
        if n.follow != self.follow {
            return None;
        }
        if let Some(mut l) = n.coming {
            l.truncate(8);
            self.known = true;
            // the one that is on stays, whether or not the feed still calls it a coming one
            let on = self.coming.iter().find(|m| near(m, now) && !l.iter().any(|x| x.id == m.id)).cloned();
            (self.coming, self.coming_due) = (on.into_iter().chain(l).collect(), now + 6.0 * HOUR);
        }
        if let Some(l) = n.today {
            // or when the day is over there, a minute later
            let midnight = (day(now) + 1) as f64 * 24.0 * HOUR + 5.0 * HOUR + MINUTE;
            (self.today, self.today_due) = (l, midnight.min(now + 6.0 * HOUR));
        }
        if let Some((slug, l)) = n.table {
            self.tables.insert(slug, (now + 10.0 * MINUTE, Some(Arc::new(l))));
        }
        for (slug, l) in n.scores {
            self.today.retain(|m| m.slug != slug);
            self.today.extend(l);
        }
        if let Some(m) = n.ours {
            self.today.iter_mut().chain(&mut self.coming).filter(|x| x.id == m.id).for_each(|x| *x = m.clone());
        }
        let on = |m: &&Match| m.stage == Stage::Live || now < m.start + 3.0 * HOUR;
        let next = self.today.iter().find(|m| m.has(&self.follow.team.0)).or_else(|| self.coming.iter().find(on)).cloned();
        let was = std::mem::replace(&mut self.ours, next);
        let recent = now - std::mem::replace(&mut self.ours_at, now) < 2.0 * MINUTE;
        recent.then(|| scored(was.as_ref()?, self.ours.as_ref()?)).flatten()
    }

    pub fn view(&self, now: f64, zone: &str) -> Option<View> {
        let leagues = !self.follow.leagues.is_empty();
        if !self.follow.on || (self.ours.is_none() && !(self.known && leagues)) {
            return None;
        }
        let first = || self.today.iter().min_by(|a, b| a.start.total_cmp(&b.start));
        let big = self.ours.as_ref().or_else(first).cloned().unwrap_or_default();
        let row = |m: &Match| {
            let (day, hour) = when(m, now, zone);
            (m.clone(), if day == "Today" { hour } else if hour.is_empty() { day } else { format!("{day}, {hour}") })
        };
        let mut rows: Vec<_> = self.today.iter().filter(|m| m.id != big.id).map(row).collect();
        rows.sort_by(|(a, _), (b, _)| (a.stage != Stage::Live, a.stage == Stage::Over, a.start).partial_cmp(&(b.stage != Stage::Live, b.stage == Stage::Over, b.start)).unwrap());
        let next = self.coming.iter().filter(|m| m.id != big.id && m.start > now && !self.today.iter().any(|t| t.id == m.id));
        rows.extend(next.map(row));
        let table = self.shown().map(|slug| {
            let name = |s: &str| LEAGUES.iter().find(|l| l.0 == s).map_or("", |l| l.1);
            let lines = self.tables.get(slug).and_then(|t| t.1.clone());
            let choose = self.choosing.then(|| self.follow.leagues.iter().map(|s| name(s)).collect());
            let mut t = Table { name: name(slug), team: self.follow.team.0.clone(), back: !big.id.is_empty(), many: self.follow.leagues.len() > 1, choose, lines, at: 0 };
            let at = if self.choosing { self.choose_at } else { self.at.unwrap_or_else(|| t.lines.as_ref().map_or(0, |l| home(l, &t.team))) };
            t.at = at.min(t.len().saturating_sub(LINES));
            t
        });
        Some(View { when: when(&big, now, zone), ours: self.ours.is_some(), leagues, table, big, rows, ..Default::default() })
    }

    /// A made-up match, to look at the drawing.
    pub fn made_up(&mut self, now: f64, score: u32) -> Option<Goal> {
        let side = |id: &str, name: &str, short: &str, score| Side { id: id.into(), name: name.into(), short: short.into(), score, colors: vec![Rgba(43.0, 98.0, 217.0, 1.0), Rgba(200.0, 25.0, 79.0, 1.0)] };
        let m = Match { id: "1".into(), league: "LALIGA".into(), start: now, stage: Stage::Live, clock: "67'".into(), sides: [side("83", "Barcelona", "BAR", score), side("86", "Real Madrid", "RMA", 1)], goal: Some(("83".into(), "A Scorer".into(), "67'".into())), ..Default::default() };
        let names = ["Barcelona", "Real Madrid", "Atlético Madrid", "Real Betis", "Sevilla", "Villarreal", "Athletic Club"];
        let place = |(i, n): (usize, &&str)| Line::Place(Place { id: if i == 0 { "83".into() } else { i.to_string() }, name: n.to_string(), rank: i as u32 + 1, of: { let (i, won) = (i as i32, 14 - i as i32); [18, won, 1, 3 + i, 33 - 7 * i, 3 * won + 1].map(|v| v.to_string()) } });
        let table = Some(("esp.1", names.iter().enumerate().map(place).collect()));
        self.news(News { today: Some(vec![m]), table, ..Default::default() }, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!((l.len(), m.start, m.stage, m.has("83"), m.slug.as_str()), (1, 1_798_920_000_000.0, Stage::Live, true, "esp.1"));
        assert_eq!((m.sides[0].score, m.sides[1].score, m.goal.as_ref().unwrap().1.as_str()), (1, 2, "Last"));
        assert!(read(&json!({})).is_empty());
    }

    #[test]
    fn reads_the_standings() {
        let e = |id: &str, rank: &str| json!({ "team": { "id": id, "displayName": id }, "stats": [{ "name": "rank", "displayValue": rank }, { "name": "points", "displayValue": "9" }] });
        let g = |name: &str| json!({ "name": name, "standings": { "entries": [e("2", "2"), e("1", "1"), { "team": {} }] } });
        let l = places(&json!({ "children": [g("Cup - Group A"), g("Cup - Group B")] }));
        let said = |l: &Line| match l { Line::Group(g) => g.clone(), Line::Place(p) => format!("{} {}", p.id, p.of[5]) };
        assert_eq!(l.iter().map(said).collect::<Vec<_>>(), ["Group A", "1 9", "2 9", "Group B", "1 9", "2 9"]);
        assert_eq!((home(&l, "2"), home(&l[3..], "x")), (0, 0));
        assert!(places(&json!({ "children": [g("League")] })).len() == 2 && places(&json!({})).is_empty());
    }

    #[test]
    fn the_standings_are_asked_for_when_looked_at() {
        let line = |id: &str| Line::Place(Place { id: id.into(), ..Default::default() });
        let l = || Some(read(&board("pre", "0", "0")));
        let now = l().unwrap()[0].start - 5.0 * HOUR;
        let mut g = Matches::default();
        g.order(now, true).unwrap();
        g.news(News { coming: l(), today: Some(vec![]), ..Default::default() }, now);
        assert!(g.order(now, true).is_none() && g.view(now, "Africa/Cairo").unwrap().table.is_none());
        g.press(1);
        assert!(g.order(now, false).is_none(), "the tab is shut");
        assert_eq!(g.order(now, true).unwrap().table, Some("esp.1"));
        g.news(News { table: Some(("esp.1", ["1", "2", "3", "4", "5", "83", "7"].map(line).into())), ..Default::default() }, now);
        let table = |g: &Matches| g.view(now, "Africa/Cairo").unwrap().table.unwrap();
        assert_eq!((table(&g).at, table(&g).len(), table(&g).back), (1, 7, true), "the team's line is in sight");
        g.scroll(&table(&g), true);
        g.scroll(&table(&g), true);
        assert_eq!(table(&g).at, 2, "the end");
        assert!(g.order(now + 9.0 * MINUTE, true).is_none());
        assert_eq!(g.order(now + 10.0 * MINUTE, true).unwrap().table, Some("esp.1"));
        g.news(News::default(), now + 10.0 * MINUTE);
        g.press(2);
        assert_eq!(table(&g).choose.unwrap(), ["La Liga", "Champions League"]);
        g.press(4);
        assert_eq!((table(&g).name, table(&g).lines.is_none(), table(&g).choose.is_none()), ("Champions League", true, true));
        assert_eq!(g.order(now + 10.0 * MINUTE, true).unwrap().table, Some("uefa.champions"));
        g.press(0);
        assert!(g.view(now, "Africa/Cairo").unwrap().table.is_none());
        // out of season: the standings are all there is
        let mut g = Matches::default();
        assert!(g.view(now, "Africa/Cairo").is_none(), "nothing is known yet");
        g.news(News { coming: Some(vec![]), today: Some(vec![]), ..Default::default() }, now);
        assert!(!table(&g).back && !g.view(now, "Africa/Cairo").unwrap().live());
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
        let what = |o: Option<Order>| o.map(|o| (o.coming, o.today || !o.scores.is_empty(), o.ours.is_some()));
        let mut now = t - 5.0 * HOUR;
        assert_eq!(what(g.order(now, false)), Some((true, true, false)));
        assert_eq!(what(g.order(now, false)), None, "it waits for the answer");
        // no answer: five minutes later
        g.news(News::default(), now);
        assert_eq!(what(g.order(now + 4.0 * MINUTE, false)), None);
        assert_eq!(what(g.order(now + 5.0 * MINUTE, false)), Some((true, true, false)));
        let other = Match { id: "8".into(), slug: "uefa.champions".into(), start: now - HOUR, stage: Stage::Live, ..Default::default() };
        g.news(News { coming: Some(l("pre", "0")), today: Some(vec![other.clone()]), ..Default::default() }, now + 5.0 * MINUTE);
        assert_eq!(what(g.order(now + 10.0 * MINUTE, false)), None);
        assert_eq!(g.order(now + 10.0 * MINUTE, true).unwrap().scores, ["uefa.champions"], "the tab is open, a match is on");
        g.news(News { scores: vec![("uefa.champions".into(), vec![Match { stage: Stage::Over, ..other }])], ..Default::default() }, now + 10.0 * MINUTE);
        assert_eq!(what(g.order(now + 20.0 * MINUTE, true)), None, "none is on");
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

    #[test]
    fn another_choice_starts_over() {
        let f = Follow::default().with(&json!({ "team": ["88", "Espanyol"], "leagues": ["uefa.champions", "eng.1", "../x"] }));
        assert_eq!((f.on, f.team.0.as_str(), &f.leagues[..]), (true, "88", &["uefa.champions", "eng.1"][..]));
        assert_eq!(Follow::default().with(&json!({ "team": ["8/3", "x"], "leagues": 1 })), Follow::default());
        let l = || Some(read(&board("in", "0", "0")));
        let now = l().unwrap()[0].start;
        let mut g = Matches::default();
        g.order(now, false).unwrap();
        g.follow(f.clone());
        g.news(News { today: l(), ..Default::default() }, now);
        assert!(g.today.is_empty(), "the last choice's answer");
        g.order(now, false).unwrap();
        g.news(News { follow: f.clone(), today: l(), ..Default::default() }, now);
        assert!(g.view(now, "Africa/Cairo").unwrap().big.has("88"));
        g.follow(Follow { on: false, ..f });
        assert!(g.order(now, true).is_none() && g.view(now, "Africa/Cairo").is_none());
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
        assert!(g.coming.iter().all(|m| m.has("83")) && v.big.has("83"));
        for (slug, name, _) in LEAGUES {
            let l = standings(slug).unwrap();
            println!("{name}: {} places, first {:?}", l.len(), l.first());
        }
        assert_eq!(standings("esp.1").unwrap().len(), 20);
        println!("{:?}", search("liver"));
        assert_eq!(search("liverpool").unwrap()[0][0], "364");
        let logos: Vec<String> = LEAGUES.iter().map(|l| l.2.into()).collect();
        assert_eq!(pictures(true, &logos).len(), logos.len());
    }
}
