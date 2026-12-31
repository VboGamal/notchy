// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The icons, as the page has them.
use super::*;

// the icons (index.html, views/notes.js, views/system-cc.js); circles and rects as paths
pub(super) const NOTE: &[&str] = &["M9 18V5l12-2v13", "M9 18a3 3 0 1 1-6 0a3 3 0 1 1 6 0Z", "M21 16a3 3 0 1 1-6 0a3 3 0 1 1 6 0Z"];
pub(super) const SUN: &[&str] = &["M16 12a4 4 0 1 1-8 0a4 4 0 1 1 8 0Z", "M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M6.3 17.7l-1.4 1.4M19.1 4.9l-1.4 1.4"];
pub(super) const CAMERA: &[&str] = &["m16 13 5.2 3.1a.5.5 0 0 0 .8-.4V8.3a.5.5 0 0 0-.8-.4L16 11", "M4 6h10a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2Z"];
pub(super) const PIN: &[&str] = &["M12 17v5", "M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"];
pub(super) const PHONE: &[&str] = &["M9 2h6a2.5 2.5 0 0 1 2.5 2.5v15A2.5 2.5 0 0 1 15 22H9a2.5 2.5 0 0 1-2.5-2.5v-15A2.5 2.5 0 0 1 9 2Z", "M11 18.5h2"];
pub(super) const ARRIVE: &[&str] = &["M12 4v11", "m7 10 5 5 5-5", "M5 20h14"];
pub(super) const PHOTO: &[&str] = &["M6 4h12a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3Z", "M10.8 10a1.8 1.8 0 1 1-3.6 0a1.8 1.8 0 1 1 3.6 0Z", "m4 18 5.5-5 4 3.5L16 14l5 4.5"];
pub(super) const WHOLE: &[&str] = &["M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"];
pub(super) const BACK: &[&str] = &["m15 18-6-6 6-6"];
pub(super) const OPEN_IT: &[&str] = &["M7 17 17 7M8 7h9v9"];
pub(super) const COPIES: &[&str] = &["M11 9h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-8a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2Z", "M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"];
pub(super) const MIC: &[&str] = &["M12 2a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V5a3 3 0 0 1 3-3Z", "M5 10a7 7 0 0 0 14 0M12 17v4"];
pub(super) const MIC_OFF: &[&str] = &["M12 2a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V5a3 3 0 0 1 3-3Z", "M5 10a7 7 0 0 0 11.5 5.4M19 10a7 7 0 0 1-.6 2.8M12 17v4", "M3 3l18 18"];
pub(super) const CHEVRON: &[&str] = &["m6 9 6 6 6-6"];
pub(super) const BOLT: &[&str] = &["M13 2 4 14h7l-1 8 9-12h-7z"];
pub(super) const KEYS: &[&str] = &["M4 6h16a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2Z", "M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"];
pub(super) const LOCK: &[&str] = &["M7 11h10a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2Z", "M8 11V7a4 4 0 0 1 8 0v4"];
pub(super) const NET: &[&str] = &["M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M2 9a15 15 0 0 1 20 0", NET_DOT];
pub(super) const NET_OFF: &[&str] = &["M2 2l20 20M8.5 16a5 5 0 0 1 7 0M5 12.5a10 10 0 0 1 4.2-2.4M19 12.5a10 10 0 0 0-2.6-1.8M2 9a15 15 0 0 1 4.6-2.9M22 9A15 15 0 0 0 11 5", NET_DOT];
pub(super) const NET_DOT: &str = "M12.9 19.5a.9.9 0 1 1-1.8 0a.9.9 0 1 1 1.8 0Z";
pub(super) const CALENDAR: &[&str] = &["M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2Z", "M16 2v4M8 2v4M3 10h18"];
pub(super) const LINK: &[&str] = &["M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7", "M14 11a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7"];
pub(super) const CALC: &[&str] = &["M6 2h12a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2Z", "M8 6h8M8 11h.01M12 11h.01M16 11h.01M8 15h.01M12 15h.01M16 15h.01M8 19h8"];
pub(super) const WORDS: &[&str] = &["M4 6h16M4 12h16M4 18h10"];
pub(super) const BALL: &[&str] = &["M21.5 12a9.5 9.5 0 1 1-19 0a9.5 9.5 0 1 1 19 0Z", "M12 7.5l4.3 3.1-1.6 5H9.3l-1.6-5ZM12 7.5V2.6M16.3 10.6l4.8-1.5M14.7 15.6l2.9 4M9.3 15.6l-2.9 4M7.7 10.6 2.9 9.1"];
pub(super) const SPARK: &[&str] = &["M12 3v18M3 12h18M5.6 5.6l12.8 12.8M18.4 5.6 5.6 18.4"];
pub(super) const CLAY: Rgba = Rgba(232.0, 162.0, 124.0, 1.0);
pub(super) const SWAP: &[&str] = &["M8 20V5M3.5 9.5 8 5l4.5 4.5M16 4v15M11.5 14.5 16 19l4.5-4.5"];
pub(super) const MOON: &[&str] = &["M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"];
pub(super) const CLOCK: &[&str] = &["M20 13a8 8 0 1 1-16 0a8 8 0 1 1 16 0Z", "M12 9v4l2 2M10 2h4"];
pub(super) const SPEAKER: &[&str] = &["M11 5 6 9H2v6h4l5 4z", "M15.5 8.5a5 5 0 0 1 0 7", "M19 5a10 10 0 0 1 0 14"];
pub(super) const SPEAKER_LOW: &[&str] = &["M11 5 6 9H2v6h4l5 4z", "M15.5 8.5a5 5 0 0 1 0 7"];
pub(super) const SPEAKER_MUTE: &[&str] = &["M11 5 6 9H2v6h4l5 4z", "m22 9-6 6M16 9l6 6"];
pub(super) const PULSE: &[&str] = &["M22 12h-4l-3 9L9 3l-3 9H2"];
pub(super) const PAGE: &[&str] = &["M15.5 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V8.5z", "M15 3v6h6", "M8 13h8M8 17h5"];
pub(super) const CLIP: &[&str] = &["M9 2h6a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1Z", "M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"];
pub(super) const GEAR: &[&str] = &["M15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0Z", "M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"];
pub(super) const POPOUT: &[&str] = &["M21 10V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h4", "M14 13h6a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-6a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2Z"];
pub(super) const PREV: &[&str] = &["M6.5 5.5h2v13h-2zM20 6.2v11.6a.8.8 0 0 1-1.2.7l-8.6-5.8a.85.85 0 0 1 0-1.4l8.6-5.8a.8.8 0 0 1 1.2.7Z"];
pub(super) const NEXT: &[&str] = &["M15.5 5.5h2v13h-2zM4 6.2v11.6a.8.8 0 0 0 1.2.7l8.6-5.8a.85.85 0 0 0 0-1.4L5.2 5.5A.8.8 0 0 0 4 6.2Z"];
pub(super) const PLAY: &[&str] = &["M8 5.6v12.8a1 1 0 0 0 1.5.86l10.2-6.4a1 1 0 0 0 0-1.72L9.5 4.74A1 1 0 0 0 8 5.6Z"];
pub(super) const PAUSE: &[&str] = &["M7.2 5h1.6a1.2 1.2 0 0 1 1.2 1.2v11.6a1.2 1.2 0 0 1-1.2 1.2H7.2a1.2 1.2 0 0 1-1.2-1.2V6.2a1.2 1.2 0 0 1 1.2-1.2Z", "M15.2 5h1.6a1.2 1.2 0 0 1 1.2 1.2v11.6a1.2 1.2 0 0 1-1.2 1.2h-1.6a1.2 1.2 0 0 1-1.2-1.2V6.2a1.2 1.2 0 0 1 1.2-1.2Z"];
pub(super) const COVER_NOTE: &[&str] = &["M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6Z"];
pub(super) const BELL: &[&str] = &["M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.3 21a1.94 1.94 0 0 0 3.4 0"];
pub(super) const BELL_OFF: &[&str] = &["M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.3 21a1.94 1.94 0 0 0 3.4 0", "M3 3l18 18"];
pub(super) const COPY: &[&str] = &["M10.5 8h7a2.5 2.5 0 0 1 2.5 2.5v7a2.5 2.5 0 0 1-2.5 2.5h-7a2.5 2.5 0 0 1-2.5-2.5v-7a2.5 2.5 0 0 1 2.5-2.5Z", "M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"];
pub(super) const TICK: &[&str] = &["m5 12.5 4.5 4.5L19 7"];
pub(super) const FOCUS: &[&str] = &["M20 13a8 8 0 1 1-16 0a8 8 0 1 1 16 0Z", "M12 9v4M9 2h6M17.5 6.5 19 5"];
pub(super) const RESET: &[&str] = &["M3 12a9 9 0 1 0 3-6.7L3 8", "M3 3v5h5"];
pub(super) const PLUS: &[&str] = &["M12 5v14M5 12h14"];
pub(super) const CROSS: &[&str] = &["M18 6 6 18M6 6l12 12"];
// the prayer card's moon: a 90 px circle less the same circle 14 px up and to the left (104 px box)
pub(super) const CRESCENT: &[&str] = &["M19.1633 4.8367A10.3846 10.3846 0 1 1 4.8367 19.1633A10.3846 10.3846 0 0 0 19.1633 4.8367Z"];
pub(super) const S: Option<f32> = Some(1.9);
