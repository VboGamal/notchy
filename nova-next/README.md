# The code

| Folder | What |
|---|---|
| `crates/notchy-native` | **The app.** The notch, its tabs, alerts and features, drawn with Direct2D. `src/app.rs` is the live notch, `src/scene.rs` what it looks like |
| `crates/nova-services` | Prayer times, weather, network, calendar, smart clipboard |
| `crates/nova-sys` | Windows: media sessions, volume, brightness, clipboard, notifications |
| `crates/nova-render` | Drawing for the desktop's widgets |
| `crates/nova-web`, `nova-assets` | The Settings window and the mini player: pages in WebView2, embedded in the exe |
| `crates/nova-core`, `nova-prayer`, `nova-sign` | Settings, the maths of prayer times, signatures |
| `crates/nova-app` | The earlier app (up to 1.1.2), whose notch was a web page. A few of its files are still used |
| `pages/` | Pages added to the ones at the root of the repository, or in place of them |
| `parity/` | What the old JavaScript answered, used by the tests |

`crates/nova-assets/build.rs` puts the pages together: the root's files, those in `pages/` over them, and small
edits that each must match exactly once.

`crates/notchy-native/ref/` holds pictures of the earlier app's page. `notchy-native --shots <ref/out> <out>`
draws the same states and says how far each is from them.

The adhan recordings (`pages/sounds/*.mp3`) aren't in the repository. Without them Settings asks for an adhan
file.
