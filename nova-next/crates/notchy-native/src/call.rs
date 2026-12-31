// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The adhan with the prayer's alert: the file chosen in Settings (nova-app's adhan.rs keeps it),
//! played by Windows' own player, which is there only while it plays.
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU8, Ordering::Relaxed},
        Arc,
    },
    time::Duration,
};

use windows::{
    core::HSTRING,
    Foundation::TypedEventHandler,
    Media::{Core::MediaSource, Playback::MediaPlayer},
    Storage::StorageFile,
};

const PLAYING: u8 = 0;
const OVER: u8 = 1;
const STOP: u8 = 2;

/// An adhan that plays; dropped, it stops.
pub struct Playing(Arc<AtomicU8>);

impl Playing {
    pub fn over(&self) -> bool {
        self.0.load(Relaxed) != PLAYING
    }
}
impl Drop for Playing {
    fn drop(&mut self) {
        self.0.store(STOP, Relaxed);
    }
}

/// The file for this prayer: Fajr without one of its own takes the other.
pub fn file(fajr: bool) -> Option<PathBuf> {
    crate::adhan::custom(fajr).or_else(|| crate::adhan::custom(false))
}

/// `quiet`: without a sound, for the hidden runs and the test.
pub fn play(file: &Path, quiet: bool) -> Playing {
    let state = Arc::new(AtomicU8::new(PLAYING));
    let (s, path) = (state.clone(), HSTRING::from(file));
    // a thread of its own: opening the player takes a moment, and the island never waits
    std::thread::spawn(move || {
        let run = || -> windows::core::Result<()> {
            let player = MediaPlayer::new()?;
            // it isn't a song: Windows (and so the island) is not told of it
            player.CommandManager()?.SetIsEnabled(false)?;
            player.SetIsMuted(quiet)?;
            let over = |s: &Arc<AtomicU8>| {
                let s = s.clone();
                move || {
                    let _ = s.compare_exchange(PLAYING, OVER, Relaxed, Relaxed);
                }
            };
            let (a, b) = (over(&s), over(&s));
            player.MediaEnded(&TypedEventHandler::new(move |_, _| Ok(a())))?;
            player.MediaFailed(&TypedEventHandler::new(move |_, _| Ok(b())))?;
            player.SetSource(&MediaSource::CreateFromStorageFile(&StorageFile::GetFileFromPathAsync(&path)?.join()?)?)?;
            player.Play()?;
            while s.load(Relaxed) == PLAYING {
                std::thread::sleep(Duration::from_millis(100));
            }
            player.Close()
        };
        if run().is_err() {
            let _ = s.compare_exchange(PLAYING, OVER, Relaxed, Relaxed);
        }
    });
    Playing(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn wait(p: &Playing) -> f32 {
        let t = Instant::now();
        while !p.over() && t.elapsed().as_secs() < 15 {
            std::thread::sleep(Duration::from_millis(20));
        }
        t.elapsed().as_secs_f32()
    }

    #[test]
    fn plays_to_its_end_and_a_bad_file_ends_at_once() {
        let dir = std::env::temp_dir().join("notchy-adhan-test");
        std::fs::create_dir_all(&dir).unwrap();
        // two seconds of silence
        let data = vec![0u8; 8000 * 2 * 2];
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(8000u32.to_le_bytes());
        wav.extend(16000u32.to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        let (good, bad) = (dir.join("good one.wav"), dir.join("bad.mp3"));
        std::fs::write(&good, wav).unwrap();
        std::fs::write(&bad, b"not a sound").unwrap();
        let t = wait(&play(&good, true));
        assert!((1.9..10.0).contains(&t), "{t}");
        assert!(wait(&play(&bad, true)) < 10.0);
        assert!(wait(&play(&dir.join("none.mp3"), true)) < 10.0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
