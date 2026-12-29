//! Other apps' notifications on the island (new in 1.8; "appNotify", off by default). The
//! notification center is read when Windows wrote in it (about 5 s a read, outside the Store); whatever is new
//! since the last read goes to the island as "app-notify". What was there when it was turned on is
//! not shown. Nothing is written to the disk or logged.
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde_json::json;

use crate::ctx::{Ctx, Wake};

/// How many can still be opened: more than the island's list holds.
const KEPT: usize = 100;

pub struct AppNotify {
    ctx: Ctx,
    /// the app of each of the last notifications (id -> AppUserModelId), for "Open"
    apps: Mutex<BTreeMap<u32, String>>,
    enabled: Mutex<bool>,
    wake: Wake,
}

impl AppNotify {
    pub fn new(ctx: Ctx) -> Arc<AppNotify> {
        let on = ctx.on("appNotify");
        Arc::new(AppNotify { ctx, apps: Mutex::new(BTreeMap::new()), enabled: Mutex::new(on), wake: Wake::new() })
    }

    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new()
            .name("nova-appnotify".into())
            .spawn(move || {
                unsafe {
                    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
                }
                let mut seen: Option<HashSet<u32>> = None;
                let mut last = (None, Instant::now());
                // each app's icon and colour, read once
                let mut icons: HashMap<String, Option<(String, [u8; 3])>> = HashMap::new();
                loop {
                    if !*me.enabled.lock().unwrap() {
                        seen = None;
                        me.wake.sleep(60 * 60 * 1000);
                        continue;
                    }
                    // nothing written since the last read: nothing new (looked at now and then all the same)
                    let written = nova_sys::notify::written();
                    if seen.is_some() && written.is_some() && written == last.0 && last.1.elapsed() < Duration::from_secs(30) {
                        me.wake.sleep(1000);
                        continue;
                    }
                    last = (written, Instant::now());
                    // one read at a time: Windows refuses reads that overlap
                    if let Some((ids, mut new)) = nova_sys::notify::read(seen.as_ref()) {
                        new.retain(|n| n.app != "Nova Island");
                        new.sort_by_key(|n| n.id);
                        let mut said: Vec<_> = new
                            .iter()
                            .map(|n| {
                                let icon = icons.entry(n.app.clone()).or_insert_with(|| nova_sys::notify::icon(n)).clone();
                                let (icon, rgb) = icon.map(|(i, c)| (json!(i), json!(c))).unwrap_or((json!(""), json!(null)));
                                let mut apps = me.apps.lock().unwrap();
                                apps.insert(n.id, nova_sys::notify::aumid(n));
                                while apps.len() > KEPT {
                                    apps.pop_first();
                                }
                                json!({ "id": n.id, "app": n.app, "title": n.title, "body": n.body, "more": 0, "icon": icon, "rgb": rgb })
                            })
                            .collect();
                        // the newest one is shown; the ones that came with it are counted, and go to the list
                        if let Some(mut n) = said.pop() {
                            n["more"] = json!(said.len());
                            n["others"] = json!(said);
                            me.ctx.send("app-notify", n);
                        }
                        // read in its own app, or put away in Windows: no longer news here either
                        let gone: Vec<u32> = seen.iter().flatten().filter(|id| !ids.contains(id)).copied().collect();
                        if !gone.is_empty() {
                            me.ctx.send("app-notify-gone", json!(gone));
                        }
                        seen = Some(ids);
                    }
                    me.wake.sleep(1000);
                }
            })
            .expect("nova-appnotify thread");
    }

    /// Opens the app a shown notification came from. The page names the notification, never the
    /// app: only what was read from Windows is opened.
    pub fn open(&self, id: u32) {
        let Some(aumid) = self.apps.lock().unwrap().get(&id).cloned() else { return };
        nova_sys::apps::open_sender(&aumid);
    }

    pub fn set_enabled(&self, on: bool) {
        *self.enabled.lock().unwrap() = on;
        self.wake.wake();
    }
}
