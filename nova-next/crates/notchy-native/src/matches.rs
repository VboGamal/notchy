// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Live matches: the chosen team's in every competition, and the day's in the chosen leagues.
//! The Egyptian league and its clubs come from another feed (egypt.rs); their numbers begin with an x.
//! Barcelona, the Spanish league and the Champions League until Settings says otherwise.
//! shortcut: ESPN's own page feed, free and without a key but not a promised one; a paid source if it stops
use std::{collections::HashMap, sync::Arc};

use nova_core::{http::{encode_component, get_json, request}, settings::Store};
use serde_json::{json, Value};

use crate::{egypt, paint::Rgba, prayer::hour, scene::css_color, timer::days};

const FILE: &str = "matches.json";
/// The feed's name for each league offered in Settings, its name there and its picture's number.
const LEAGUES: [(&str, &str, &str); 13] = [
    ("esp.1", "La Liga", "15"),
    ("uefa.champions", "Champions League", "2"),
    ("eng.1", "Premier League", "23"),
    ("ita.1", "Serie A", "12"),
    ("ger.1", "Bundesliga", "10"),
    ("fra.1", "Ligue 1", "9"),
    (egypt::LEAGUE, "Egyptian League", egypt::LEAGUE),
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
        if let (Some(id), Some(name)) = (v["team"][0].as_str().filter(|i| known(i)), v["team"][1].as_str()) {
            // chosen before Egypt's league was here
            self.team = egypt::twin(id).map_or((id.into(), name.into()), |(id, name)| (id.into(), name.into()));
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

/// A number of either feed's.
fn known(id: &str) -> bool {
    number(id) || egypt::number(id).is_some()
}

/// Clubs' or leagues' pictures by their numbers; one that doesn't come is left out.
pub fn pictures(leagues: bool, ids: &[String]) -> Vec<(String, Vec<u8>)> {
    // none in the Store's package: badges and logos are their owners'
    if crate::startup::store() {
        return Vec::new();
    }
    let from = if leagues { "leaguelogos/soccer/500-dark" } else { "teamlogos/soccer/500" };
    let at = |id: &String| egypt::picture(leagues, id).unwrap_or_else(|| format!("https://a.espncdn.com/combiner/i?img=/i/{from}/{id}.png&w=96&h=96"));
    let one = |id: &String| request("GET", &at(id), "", None, 10000).ok().filter(|r| r.ok()).map(|r| (id.clone(), r.body));
    let ids: Vec<_> = ids.iter().filter(|i| known(i)).collect();
    // six at a time
    ids.chunks(6).flat_map(|c| std::thread::scope(|s| c.iter().map(|id| s.spawn(|| one(id))).collect::<Vec<_>>().into_iter().filter_map(|t| t.join().ok()?).collect::<Vec<_>>())).collect()
}

/// Clubs and national teams by name, as [number, name, where it plays]; Egypt's clubs first. None: no answer.
pub fn search(name: &str) -> Option<Vec<[String; 3]>> {
    let (egypt, all) = std::thread::scope(|s| {
        let egypt = s.spawn(|| egypt::search(name));
        let all = teams(name);
        (egypt.join().ok().flatten(), all)
    });
    if egypt.is_none() && all.is_none() {
        return None;
    }
    let all = all.into_iter().flatten().filter(|t| egypt::twin(&t[0]).is_none());
    Some(egypt.into_iter().flatten().take(4).chain(all).take(6).collect())
}
fn teams(name: &str) -> Option<Vec<[String; 3]>> {
    let v = get_json(&format!("https://site.web.api.espn.com/apis/search/v2?query={}&limit=12&type=team", encode_component(name)), 15000).ok()?;
    let teams = v["results"].as_array().into_iter().flatten().flat_map(|r| r["contents"].as_array().into_iter().flatten());
    let one = |t: &Value| {
        // football's number is 600
        let id = t["uid"].as_str()?.strip_prefix("s:600~t:").filter(|i| number(i))?;
        Some([id.into(), t["displayName"].as_str()?.into(), t["subtitle"].as_str().unwrap_or("").into()])
    };
    Some(teams.filter_map(one).collect())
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
    /// Its page has something to say: from an hour before it, when the lineups are known.
    fn told(&self, now: f64) -> bool {
        known(&self.id) && (self.stage != Stage::Soon || now > self.start - 1.25 * HOUR)
    }
    fn total(&self) -> u32 {
        self.sides[0].score + self.sides[1].score
    }
}

/// "2027-01-02T20:00Z"
pub fn ms(date: &str) -> Option<f64> {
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
        // the same club, whichever feed says it
        let (id, name) = t["id"].as_str().and_then(egypt::twin).map_or_else(|| (s(&t["id"]), s(&t["displayName"])), |(id, name)| (id.into(), name.into()));
        Some(Side { id, name, short: s(&t["abbreviation"]), score: score.and_then(|v| v.parse().ok()).unwrap_or(0), colors: colors(t) })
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
    if egypt::number(team).is_some() {
        return egypt::coming(team);
    }
    let mut l = read(&get_json(&format!("{FEED}/all/teams/{team}/schedule?fixture=true"), 15000).ok()?);
    l.sort_by(|a, b| a.start.total_cmp(&b.start));
    Some(l)
}

/// The feed's days are New York's.
pub fn day(at: f64) -> i64 {
    ((at - 5.0 * HOUR) / (24.0 * HOUR)).floor() as i64
}

/// One league's matches on the day `at` is in.
fn on_day(slug: &str, at: f64) -> Option<Vec<Match>> {
    if egypt::number(slug).is_some() {
        return egypt::on_day(slug, at);
    }
    let (y, m, d) = nova_core::log::civil(day(at));
    Some(read(&get_json(&format!("{FEED}/{slug}/scoreboard?dates={y}{m:02}{d:02}"), 15000).ok()?))
}

/// What the Store's package shows in place of a team's crest: its short name on its colours.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Badge {
    pub short: String,
    pub colors: [Rgba; 2],
}

/// The feed's own colours, but for the teams whose shirts it doesn't know.
fn badge(id: &str, short: &str, colors: &[Rgba]) -> Badge {
    const LIGHT: Rgba = Rgba(242.0, 242.0, 246.0, 1.0);
    let colors = match (id, colors) {
        // Barcelona, Real Madrid, Atletico and Betis
        ("83", _) => [Rgba(43.0, 79.0, 163.0, 1.0), Rgba(178.0, 34.0, 68.0, 1.0)],
        ("86", _) => [LIGHT, Rgba(200.0, 176.0, 98.0, 1.0)],
        ("1068", _) => [Rgba(202.0, 54.0, 36.0, 1.0), LIGHT],
        ("244", _) => [Rgba(31.0, 154.0, 77.0, 1.0), LIGHT],
        (_, [a, b, ..]) => [*a, *b],
        (_, [a]) => [*a, LIGHT],
        _ => [Rgba(108.0, 114.0, 128.0, 1.0), Rgba(150.0, 156.0, 168.0, 1.0)],
    };
    Badge { short: short.chars().take(4).collect::<String>().to_uppercase(), colors }
}

fn colors(t: &Value) -> Vec<Rgba> {
    ["color", "alternateColor"].iter().filter_map(|c| css_color(&format!("#{}", t[*c].as_str()?))).collect()
}

/// A league's teams by their numbers, with their short names and colours: its standings don't say them.
fn badges_of(v: &Value) -> HashMap<String, Badge> {
    let teams = v["sports"][0]["leagues"][0]["teams"].as_array();
    let one = |t: &Value| {
        let (t, id) = (&t["team"], t["team"]["id"].as_str()?);
        let name = t["abbreviation"].as_str().or(t["displayName"].as_str().map(|n| n.get(..3).unwrap_or(n)))?;
        Some((id.to_string(), badge(id, name, &colors(t))))
    };
    teams.into_iter().flatten().filter_map(one).collect()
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
        let (id, name) = (e["team"]["id"].as_str()?, e["team"]["displayName"].as_str()?);
        let (id, name) = egypt::twin(id).unwrap_or((id, name));
        let (id, name) = (id.to_string(), name.to_string());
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
    if egypt::number(slug).is_some() {
        return egypt::standings(slug);
    }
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

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Goal,
    Yellow,
    Red,
    /// a player for another
    Change,
}
/// Something that happened in a match.
#[derive(Clone, PartialEq, Debug)]
pub struct Moment {
    pub what: What,
    /// "67'"
    pub at: String,
    /// 0 home, 1 away
    pub side: usize,
    pub who: String,
    /// who passed the ball, or who went off
    pub with: String,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Player {
    pub number: String,
    pub name: String,
    pub yellow: bool,
    pub red: bool,
}
/// One match's moments, in their order, and who began it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Detail {
    pub moments: Vec<Moment>,
    /// home, away: "4-3-3" and its eleven
    pub teams: [(String, Vec<Player>); 2],
}
/// The page of a match says far more (half a megabyte); only this is kept of it.
fn detail(v: &Value) -> Detail {
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mut d = Detail::default();
    let (mut ids, mut short) = ([String::new(), String::new()], HashMap::new());
    for t in list(&v["rosters"]) {
        let i = (t["homeAway"] == "away") as usize;
        ids[i] = s(&t["team"]["id"]);
        for p in list(&t["roster"]) {
            let has = |stat: &str| p["stats"].as_array().is_some_and(|l| l.iter().any(|x| x["name"] == stat && x["value"].as_f64() > Some(0.0)));
            short.insert(s(&p["athlete"]["displayName"]), s(&p["athlete"]["shortName"]));
            if p["starter"] == true {
                d.teams[i].1.push(Player { number: s(&p["jersey"]), name: s(&p["athlete"]["shortName"]), yellow: has("yellowCards"), red: has("redCards") });
            }
        }
        d.teams[i].0 = s(&t["formation"]);
    }
    for e in list(&v["keyEvents"]) {
        let kind = e["type"]["type"].as_str().unwrap_or("");
        let what = match kind {
            _ if e["shootout"] == true => continue,
            _ if e["scoringPlay"] == true => What::Goal,
            "yellow-card" => What::Yellow,
            "substitution" => What::Change,
            k if k.contains("red-card") => What::Red,
            _ => continue,
        };
        let Some(side) = ids.iter().position(|i| *i == s(&e["team"]["id"])) else { continue };
        let by = |i: usize| {
            let name = s(&e["participants"][i]["athlete"]["displayName"]);
            short.get(&name).filter(|n| !n.is_empty()).cloned().unwrap_or(name)
        };
        let mark = if kind.contains("own") { " (OG)" } else if kind.contains("penalty") { " (P)" } else { "" };
        d.moments.push(Moment { what, at: s(&e["clock"]["displayValue"]), side, who: by(0) + mark, with: by(1) });
    }
    d
}

/// The match that was opened.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Game {
    pub of: Match,
    /// who plays, in place of what happened
    pub lineups: bool,
    /// None until it comes
    pub detail: Option<Arc<Detail>>,
    /// the first moment in sight
    pub at: usize,
}

/// What the island shows of them.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct View {
    /// the match that was opened, shown in place of all of them
    pub game: Option<Game>,
    /// `big` and each of `rows` can be opened
    pub opens: Vec<bool>,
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
    /// the opened one
    game: Option<Match>,
    ours: Option<Match>,
    /// the team's own, as last seen
    was: Option<Match>,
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
    game: Option<(String, Detail)>,
    ours: Option<Match>,
    crests: Vec<(String, Vec<u8>)>,
    badges: Vec<(String, Badge)>,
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
        // Egypt's lists don't say who scored: its page does, asked for when the followed team's match has a new goal
        if let Some(was) = self.was.filter(|m| egypt::number(&m.id).is_some() && m.stage != Stage::Over) {
            let mut same: Vec<&mut Match> = n.today.iter_mut().flatten().chain(n.scores.iter_mut().flat_map(|s| &mut s.1)).chain(&mut n.ours).filter(|m| m.id == was.id && m.total() > was.total()).collect();
            let goal = same.last().and_then(|m| egypt::scorer(m));
            same.iter_mut().for_each(|m| m.goal = goal.clone());
        }
        n.table = self.table.and_then(|s| Some((s, standings(s)?)));
        let page = |m: &Match| if egypt::number(&m.id).is_some() { egypt::page(&m.id) } else { Some(detail(&get_json(&format!("{FEED}/{}/summary?event={}", m.slug, m.id), 15000).ok()?)) };
        n.game = self.game.and_then(|m| Some((m.id.clone(), page(&m)?)));
        let teams = n.table.iter().flat_map(|t| &t.1).filter_map(|l| if let Line::Place(p) = l { Some(&p.id) } else { None });
        let mut ids: Vec<String> = n.coming.iter().chain(&n.today).flatten().flat_map(|m| &m.sides).map(|s| &s.id).chain(teams).cloned().filter(|i| !self.crests.contains(i)).collect();
        ids.sort();
        ids.dedup();
        if cfg!(feature = "store") {
            n.badges = badges(&n, ids, |l| if egypt::number(l).is_some() { egypt::teams(l) } else { get_json(&format!("{FEED}/{l}/teams"), 15000).ok() });
        } else {
            n.crests = pictures(false, &ids);
        }
        n.follow = self.follow;
        n
    }
}

/// The new teams' badges. A match on its day brings its own; a coming one says no colours and a table
/// no names: their league's list (`ask`) does.
fn badges(n: &News, ids: Vec<String>, ask: impl Fn(&str) -> Option<Value>) -> Vec<(String, Badge)> {
    let matches = || n.coming.iter().chain(&n.today).flatten();
    let sides = || matches().flat_map(|m| &m.sides);
    let told = |id: &str| sides().any(|s| s.id == id && !s.colors.is_empty());
    let mut known: HashMap<String, Badge> = sides().map(|s| (s.id.clone(), badge(&s.id, &s.short, &s.colors))).collect();
    let table = n.table.iter().filter(|_| ids.iter().any(|i| !known.contains_key(i))).map(|t| t.0);
    let mut leagues: Vec<&str> = table.chain(matches().filter(|m| m.sides.iter().any(|s| ids.contains(&s.id) && !told(&s.id))).map(|m| m.slug.as_str())).collect();
    leagues.sort();
    leagues.dedup();
    let mut missed = false;
    for l in leagues {
        match ask(l) {
            Some(v) => known.extend(badges_of(&v).into_iter().filter(|(id, _)| !told(id))),
            None => missed = true,
        }
    }
    // no answer: a table's are asked for again with the next one
    ids.into_iter().filter_map(|i| known.remove(&i).or_else(|| (!missed).then(|| badge(&i, "", &[]))).map(|b| (i, b))).collect()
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
    /// the opened match, its page, when to ask for it again, and what is shown of it
    game: Option<(String, Option<Arc<Detail>>, f64)>,
    lineups: bool,
    game_at: Option<usize>,
    /// the clubs' pictures as they came
    pub crests: HashMap<String, Vec<u8>>,
    /// or, in the Store's package, their short names and colours
    pub badges: HashMap<String, Badge>,
}
impl Matches {
    /// Another choice starts over; an answer still on its way to the last one is dropped.
    pub fn follow(&mut self, f: Follow) {
        if self.follow != f {
            *self = Matches { follow: f, asking: self.asking, crests: std::mem::take(&mut self.crests), badges: std::mem::take(&mut self.badges), ..Default::default() };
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
    /// A match is opened (its place in the view: 0 the big one, then the rows).
    pub fn open(&mut self, v: &View, i: usize) {
        let m = if i == 0 { Some(&v.big) } else { v.rows.get(i - 1).map(|r| &r.0) };
        if let Some(m) = m.filter(|_| v.opens.get(i) == Some(&true)) {
            (self.game, self.lineups, self.game_at) = (Some((m.id.clone(), None, 0.0)), m.stage == Stage::Soon, None);
        }
    }
    /// Back from it, or between what happened and who plays.
    pub fn turn(&mut self, back: bool) {
        if back {
            self.game = None;
        } else {
            self.lineups = !self.lineups;
        }
    }
    pub fn scroll_game(&mut self, g: &Game, down: bool) {
        let most = g.detail.as_ref().map_or(0, |d| d.moments.len()).saturating_sub(LINES);
        self.game_at = Some(if down { (g.at + 1).min(most) } else { g.at.saturating_sub(1) });
    }
    fn find(&self, id: &str) -> Option<&Match> {
        self.today.iter().chain(&self.ours).chain(&self.coming).find(|m| m.id == id)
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
        // the opened match's page: twice a minute while it is on, and only while it is looked at
        let game = self.game.as_ref().filter(|g| seen && now >= g.2).and_then(|g| self.find(&g.0)).cloned();
        if !self.follow.on || self.asking || !(coming || today || !scores.is_empty() || table.is_some() || ours.is_some() || game.is_some()) {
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
        if let (Some(m), Some(g)) = (&game, &mut self.game) {
            g.2 = now + if m.stage == Stage::Over && g.1.is_some() { HOUR } else { 30e3 };
        }
        (self.asked_at, self.asking) = (now, true);
        Some(Order { follow: self.follow.clone(), coming, today, scores, table, game, ours, was: self.ours.clone(), known: self.coming.clone(), crests: self.crests.keys().chain(self.badges.keys()).cloned().collect(), now })
    }

    /// The answers. A goal is said only if the last look was a moment ago.
    pub fn news(&mut self, n: News, now: f64) -> Option<Goal> {
        self.asking = false;
        self.crests.extend(n.crests);
        self.badges.extend(n.badges);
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
        if let (Some((id, d)), Some(g)) = (n.game, &mut self.game) {
            if g.0 == id {
                g.1 = Some(Arc::new(d));
            }
        }
        for (slug, l) in n.scores {
            self.today.retain(|m| m.slug != slug);
            self.today.extend(l);
        }
        // Africa's cups come from both feeds for Egypt's clubs: one of the two is enough
        let ours: Vec<(String, f64)> = self.today.iter().filter(|m| egypt::number(&m.id).is_some()).flat_map(|m| m.sides.iter().map(|s| (s.id.clone(), m.start))).collect();
        self.today.retain(|m| egypt::number(&m.id).is_some() || !ours.iter().any(|(id, start)| m.has(id) && (m.start - start).abs() < 3.0 * HOUR));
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
        let opens = std::iter::once(&big).chain(rows.iter().map(|r| &r.0)).map(|m| m.told(now)).collect();
        let game = self.game.as_ref().and_then(|(id, d, _)| {
            let most = d.as_ref().map_or(0, |d| d.moments.len()).saturating_sub(LINES);
            // the latest are in sight until it is scrolled
            Some(Game { of: self.find(id)?.clone(), lineups: self.lineups, detail: d.clone(), at: self.game_at.unwrap_or(most).min(most) })
        });
        Some(View { game, opens, when: when(&big, now, zone), ours: self.ours.is_some(), leagues, table, big, rows, ..Default::default() })
    }

    /// A made-up match, to look at the drawing.
    pub fn made_up(&mut self, now: f64, score: u32) -> Option<Goal> {
        let side = |id: &str, name: &str, short: &str, score| Side { id: id.into(), name: name.into(), short: short.into(), score, colors: vec![Rgba(43.0, 98.0, 217.0, 1.0), Rgba(200.0, 25.0, 79.0, 1.0)] };
        let m = Match { id: "1".into(), league: "LALIGA".into(), start: now, stage: Stage::Live, clock: "67'".into(), sides: [side("83", "Barcelona", "BAR", score), side("86", "Real Madrid", "RMA", 1)], goal: Some(("83".into(), "A Scorer".into(), "67'".into())), ..Default::default() };
        let names = ["Barcelona", "Real Madrid", "Atlético Madrid", "Real Betis", "Sevilla", "Villarreal", "Athletic Club"];
        let place = |(i, n): (usize, &&str)| Line::Place(Place { id: if i == 0 { "83".into() } else { i.to_string() }, name: n.to_string(), rank: i as u32 + 1, of: { let (i, won) = (i as i32, 14 - i as i32); [18, won, 1, 3 + i, 33 - 7 * i, 3 * won + 1].map(|v| v.to_string()) } });
        let table = Some(("esp.1", names.iter().enumerate().map(place).collect()));
        let moment = |what, at: &str, side, who: &str, with: &str| Moment { what, at: at.into(), side, who: who.into(), with: with.into() };
        let moments = vec![moment(What::Change, "8'", 1, "N. Vidal", "Q. Serra"), moment(What::Goal, "12'", 0, "A. Leon", "R. Vega"), moment(What::Yellow, "31'", 0, "M. Torres", ""), moment(What::Goal, "45'", 1, "J. Moreno (P)", ""), moment(What::Red, "58'", 1, "D. Navas", ""), moment(What::Goal, "67'", 0, "P. Ramos", "T. Cruz")];
        let eleven = |names: [&str; 11], yellow: usize, red: usize| names.iter().enumerate().map(|(i, p)| { let (number, name) = p.split_once(' ').unwrap(); Player { number: number.into(), name: name.into(), yellow: i == yellow, red: i == red } }).collect();
        if let Some(g) = &mut self.game {
            g.1 = Some(Arc::new(Detail { moments, teams: [("4-3-3".into(), eleven(["1 K. Lopez", "2 D. Costa", "5 B. Silva", "4 S. Marin", "3 L. Diaz", "8 F. Reyes", "6 M. Torres", "10 R. Vega", "7 P. Ramos", "9 A. Leon", "11 T. Cruz"], 6, 99)), ("4-2-3-1".into(), eleven(["1 I. Soto", "2 E. Rubio", "5 G. Prieto", "4 D. Navas", "3 H. Lara", "8 C. Mora", "6 O. Blanco", "10 J. Moreno", "7 N. Vidal", "9 V. Campos", "11 U. Ortiz"], 99, 3))] }));
        }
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
    fn reads_a_match() {
        let player = |name: &str, short: &str, starter: bool, stat: &str| json!({ "starter": starter, "jersey": "7", "athlete": { "displayName": name, "shortName": short }, "stats": [{ "name": "totalGoals", "value": 2.0 }, { "name": stat, "value": 1.0 }] });
        let happened = |kind: &str, team: &str, goal: bool, who: &[&str]| json!({ "type": { "type": kind }, "clock": { "displayValue": "9'" }, "team": { "id": team }, "scoringPlay": goal, "shootout": false, "participants": who.iter().map(|w| json!({ "athlete": { "displayName": w } })).collect::<Vec<_>>() });
        let d = detail(&json!({
            "rosters": [
                { "homeAway": "away", "team": { "id": "86" }, "formation": "4-3-3", "roster": [player("Long Name", "L. Name", true, "yellowCards"), player("On Bench", "O. Bench", false, "")] },
                { "homeAway": "home", "team": { "id": "90" } }],
            "keyEvents": [happened("kickoff", "", false, &[]), happened("penalty---scored", "86", true, &["Long Name"]), happened("substitution", "86", false, &["On Bench", "Long Name"]), happened("yellow-red-card", "90", false, &["Unknown"]), happened("penalty---missed", "90", false, &["Unknown"])] }));
        assert_eq!(d.teams, [(String::new(), vec![]), ("4-3-3".into(), vec![Player { number: "7".into(), name: "L. Name".into(), yellow: true, red: false }])]);
        let l: Vec<_> = d.moments.iter().map(|m| (m.what, m.side, m.who.as_str(), m.with.as_str())).collect();
        assert_eq!(l, [(What::Goal, 1, "L. Name (P)", ""), (What::Change, 1, "O. Bench", "L. Name"), (What::Red, 0, "Unknown", "")]);
        assert_eq!(detail(&Value::Null), Detail::default());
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
    fn a_badge_has_the_teams_name_and_colours() {
        let v = json!({ "sports": [{ "leagues": [{ "teams": [
            { "team": { "id": "243", "abbreviation": "SEV", "color": "ffffff", "alternateColor": "d81022" } },
            { "team": { "id": "90", "displayName": "Deportivo", "color": "3366CC" } }, { "team": { "id": "7", "abbreviation": "abcde" } }, { "team": {} }] }] }] });
        let b = badges_of(&v);
        assert_eq!(b.len(), 3);
        assert_eq!(b["243"], Badge { short: "SEV".into(), colors: [Rgba(255.0, 255.0, 255.0, 1.0), Rgba(216.0, 16.0, 34.0, 1.0)] });
        assert_eq!((b["90"].short.as_str(), b["90"].colors[0]), ("DEP", Rgba(51.0, 102.0, 204.0, 1.0)));
        assert_eq!(b["7"].short, "ABCD");
        // the feed gives Barcelona a red and a yellow
        assert_eq!(badge("83", "BAR", &[Rgba(153.0, 0.0, 0.0, 1.0)]).colors[0].2, 163.0);
    }

    #[test]
    fn a_coming_match_takes_its_colours_from_the_league() {
        let side = |id: &str, colors: &[Rgba]| Side { id: id.into(), short: format!("T{id}"), colors: colors.to_vec(), ..Default::default() };
        let (red, blue) = (Rgba(200.0, 0.0, 0.0, 1.0), Rgba(51.0, 102.0, 204.0, 1.0));
        let coming = Match { slug: "esp.1".into(), sides: [side("88", &[]), side("5", &[])], ..Default::default() };
        let today = Match { slug: "eng.1".into(), sides: [side("5", &[red, red]), side("6", &[red, red])], ..Default::default() };
        let n = News { coming: Some(vec![coming]), today: Some(vec![today]), ..Default::default() };
        let ids = || ["5", "6", "88"].map(String::from).to_vec();
        let list = json!({ "sports": [{ "leagues": [{ "teams": [{ "team": { "id": "88", "abbreviation": "ESP", "color": "3366CC", "alternateColor": "C8142F" } }, { "team": { "id": "5", "abbreviation": "T5", "color": "3366CC" } }] }] }] });
        let got: HashMap<_, _> = badges(&n, ids(), |l| { assert_eq!(l, "esp.1"); Some(list.clone()) }).into_iter().collect();
        assert_eq!((got["88"].short.as_str(), got["88"].colors[0], got["5"].colors[0], got.len()), ("ESP", blue, red, 3));
        // no answer: the name is there, in grey
        assert_eq!(badges(&n, ids(), |_| None).len(), 3);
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

    #[test]
    fn egypts_clubs_are_one_club_in_both_feeds() {
        // Al Ahly, chosen when only the other feed had it
        let f = Follow::default().with(&json!({ "team": ["10207", "Al Ahly SC"], "leagues": ["caf.champions", "x552"] }));
        assert_eq!((f.team.0.as_str(), f.team.1.as_str(), &f.leagues[..]), ("x8200", "Al Ahly", &["x552", "caf.champions"][..]));
        let team = |id: &str, which: &str| json!({ "homeAway": which, "team": { "id": id, "displayName": "Al Ahly SC" } });
        let theirs = one(&json!({ "date": "2027-01-02T20:00Z", "competitions": [{ "status": { "type": { "state": "pre" } }, "competitors": [team("10207", "home"), team("9", "away")] }] }), &Value::Null).unwrap();
        assert_eq!(theirs.sides.map(|s| s.id), ["x8200", "9"]);
        let cup = |id: &str, slug: &str, team: &str| Match { id: id.into(), slug: slug.into(), start: 1e12, sides: [Side { id: team.into(), ..Default::default() }, Side { id: format!("9{id}"), ..Default::default() }], ..Default::default() };
        let mut g = Matches::default();
        g.follow(f.clone());
        g.news(News { follow: f.clone(), coming: Some(vec![]), today: Some(vec![cup("5", "caf.champions", "x8200"), cup("6", "caf.champions", "9"), cup("x7", "x624", "x8200")]), ..Default::default() }, 1e12);
        assert_eq!(g.today.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["6", "x7"]);
        assert!(g.ours.as_ref().is_some_and(|m| m.id == "x7"));
    }

    /// Al Ahly from both feeds: `cargo test -- --ignored real_ahly --nocapture`
    #[test]
    #[ignore]
    fn real_ahly() {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
        let f = Follow::default().with(&json!({ "team": ["x8200", "Al Ahly"], "leagues": ["x552", "caf.champions"] }));
        let mut g = Matches::default();
        g.follow(f);
        let n = g.order(at, true).unwrap().run();
        g.news(n, at);
        let v = g.view(at, "Africa/Cairo").unwrap();
        println!("{} - {} {:?} {:?}", v.big.sides[0].name, v.big.sides[1].name, v.when, v.big);
        println!("{:#?}", v.rows.iter().map(|(m, w)| format!("{} {} {} {}-{} {} {w}", m.league, m.clock, m.sides[0].name, m.sides[0].score, m.sides[1].score, m.sides[1].name)).collect::<Vec<_>>());
        g.press(1);
        let n = g.order(at, true).unwrap().run();
        g.news(n, at);
        let t = g.view(at, "Africa/Cairo").unwrap().table.unwrap();
        println!("{} from line {}: {:#?}", t.name, t.at, t.lines.unwrap());
        println!("crests {:?}", g.crests.iter().map(|c| (c.0, c.1.len())).collect::<Vec<_>>());
        assert!(v.big.has("x8200") && g.crests.len() >= 20);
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
