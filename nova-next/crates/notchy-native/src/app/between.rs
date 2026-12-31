// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Between two songs: a player in a browser takes its song away, or says it is paused, until the
//! next one is loaded. The song shown stays until then.
use super::*;

/// How long a song that went away by itself stays: Spotify in Brave was seen gone for 10 s between
/// two songs, an app of its own keeps its place. And one that was skipped.
const GONE: [Duration; 2] = [Duration::from_secs(3), Duration::from_secs(15)];
const SKIPPED: Duration = Duration::from_secs(20);

#[derive(Default)]
pub(super) struct Between {
    /// when Next or Previous was pressed, while a song played
    skip: Option<Instant>,
    gone: Option<Instant>,
}

impl Between {
    pub fn skipped(&mut self, now: Instant, playing: bool) {
        self.skip = playing.then_some(now);
    }
    /// `new` as it is to be shown after `old`, which was read at `at`.
    pub fn song(&mut self, now: Instant, old: &Song, at: Instant, mut new: Song) -> Song {
        self.skip = self.skip.filter(|s| now - *s < SKIPPED);
        if old.has && (!new.has || (new.title.is_empty() && !old.title.is_empty())) {
            let since = *self.gone.get_or_insert(now);
            if self.skip.is_some() || (old.playing && now - since < GONE[old.in_browser() as usize]) {
                return Song { pos: old.now(at), ..old.clone() };
            }
            return new;
        }
        self.gone = None;
        if self.skip.is_some() {
            if new.playing && new.key() != old.key() {
                self.skip = None;
            }
            new.playing = true;
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_stays_until_the_next_one() {
        let s = |title: &str, playing| Song { has: true, title: title.into(), playing, dur: 100.0, ..Default::default() };
        let (t, sec) = (Instant::now(), Duration::from_secs);
        // skipped: gone, then paused without its name, then there
        let mut b = Between::default();
        b.skipped(t, true);
        assert_eq!(b.song(t + sec(15), &s("a", true), t, Song::default()).title, "a");
        assert_eq!(b.song(t + sec(15), &s("a", true), t, s("", false)).title, "a");
        assert!(b.song(t + sec(16), &s("a", true), t, s("b", false)).playing);
        assert!(b.song(t + sec(16), &s("a", true), t, s("b", true)).playing);
        // and a pause after that is a pause
        assert!(!b.song(t + sec(17), &s("b", true), t, s("b", false)).playing);
        // the player was closed: a browser is given longer
        for (app, long) in [("Spotify.exe", 3), ("Brave", 15)] {
            let (mut b, old) = (Between::default(), Song { app: app.into(), ..s("b", true) });
            assert!(b.song(t, &old, t, Song::default()).has);
            assert!(b.song(t + sec(long - 1), &old, t, Song::default()).has);
            assert!(!b.song(t + sec(long), &old, t, Song::default()).has);
        }
        // a paused one goes at once
        assert!(!Between::default().song(t, &s("b", false), t, Song::default()).has);
    }
}