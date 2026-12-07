# Filmam · فیلمام

**A personal movie and TV library for Windows.** Add folders you already have and Filmam turns your local video files into a searchable collection with posters, seasons, episodes, and playback progress.

[راهنمای فارسی](README.fa.md) · [Windows releases](https://github.com/RezaSanagoo/filmam/releases) · [Source code](https://github.com/RezaSanagoo/filmam) · [Report a bug](https://github.com/RezaSanagoo/filmam/issues)

## Install on Windows

1. Open the [Releases page](https://github.com/RezaSanagoo/filmam/releases).
2. Choose a published release and download its Windows installer from **Assets**.
3. Run the installer, extracting the downloaded archive first if necessary.

If no installer is listed yet, you can build Filmam locally using the instructions below.

Open **Folders → Add folder**, choose a folder with your videos, and set its type to **Auto**, **Movies**, or **Series**. Filmam scans subfolders and groups episodes under their shows. You can rescan after adding files. In **Settings**, choose Persian or English and your preferred player.

## What Filmam does

| Feature | What you can do |
| --- | --- |
| **Scan your collection** | Import movies and TV episodes from multiple folders. Filmam recognizes titles, years, quality, and markers for dubbing and subtitles. Episode patterns include `S01E05`, `1x05`, `Season 2` folders, and Persian names and digits. |
| **Browse your library** | See suggested titles, continue watching, recent additions, top-rated titles, and playback history. Search, sort, save favorites, and filter by genre, quality, dubbing, subtitles, or unwatched status. Mark a title or episode as watched and reveal files in Explorer. |
| **Match your titles** | Fetch IMDb ratings, vote counts, posters, genres, synopses, runtimes, age ratings, directors or creators, and cast. Match automatically, search manually, or paste an IMDb link. Edit a title, year, or type, replace a poster from disk, clear a match, or refresh metadata in bulk. IMDb lookup needs internet access and works without an API key; an optional proxy is configurable. |
| **Add Persian metadata** | Provide a TMDB API key or read access token in Settings to match Persian titles, add high-resolution artwork and backdrops, and show Persian synopses when available. |
| **Play the way you want** | Use the bundled mpv player with uosc controls and seek previews, the simpler in-window player, or the Windows default player. Filmam tracks progress in its own players and can play the next episode automatically. mpv handles popular codecs and lets you choose embedded audio and subtitle tracks. |
| **Tune subtitles and controls** | Choose Persian dubbing or original audio, prefer Persian or English subtitles, and use subtitles next to the video or choose one from disk. The simple player supports SRT, WebVTT, ASS/SSA, and Windows-1256 Persian subtitles. Adjust subtitle appearance or timing, change skip intervals, and use keyboard shortcuts for playback, speed, and fullscreen. |
| **Keep titles out of sight** | Hide titles from normal browsing and search in the password-protected section. Filmam hashes the password with Argon2 and can relock the section after inactivity. This controls visibility inside Filmam; it does not encrypt the video files. |
| **Make it yours** | Switch between English and right-to-left Persian. Choose light, dark, or system colors; set an accent; resize text and posters; adjust corners and backdrop blur; and toggle animations, ratings, or quality badges. |

Filmam organizes video files you already have. It does not supply movies, TV series, or streaming subscriptions. It stores the library in `%APPDATA%\com.rezasanagoo.filmam` (`filmam.db` and the `posters` cache). Metadata lookups contact IMDb and, if enabled, TMDB; playback uses your local files.

## Run or build the desktop app

On Windows, install [Tauri’s prerequisites](https://v2.tauri.app/start/prerequisites/) (Microsoft C++ Build Tools, WebView2, and stable Rust) and Node.js for `npx`. From the repository root:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
npx --yes @tauri-apps/cli@2 dev
npx --yes @tauri-apps/cli@2 build
```

The build writes the NSIS installer to `src-tauri/target/release/bundle/nsis/`. A clean checkout does not include the mpv binaries; the simple or system player is useful for local development. The [Windows build workflow](https://github.com/RezaSanagoo/filmam/blob/main/.github/workflows/windows.yml) shows how the official CI build adds mpv, uosc, and thumbfast before bundling.

## Run the landing page

The bilingual website in [`website/`](website/) uses React, Tailwind CSS, and Framer Motion. With Node.js 22.12 or later:

```powershell
cd website
npm ci
npm run dev
```

Run `npm run build` to generate `website/dist/`, and `npm run preview` to check the production output. The build includes English and Persian (`/fa/`) HTML, a sitemap, and search and sharing metadata. It uses the GitHub Pages project URL by default; set `SITE_URL` to the final public URL before building for another host (PowerShell: `$env:SITE_URL = "https://example.com/"`).

## Project layout and contributions

| Path | Purpose |
| --- | --- |
| [`src-tauri/`](src-tauri/) | Tauri and Rust application, including file scanning, IMDb and TMDB integration, SQLite storage, and playback. |
| [`ui/`](ui/) | The desktop app interface, Persian and English translations, settings, and the simple player. |
| [`website/`](website/) | Bilingual landing page. |

Filmam’s [source repository](https://github.com/RezaSanagoo/filmam) is public. The repository does not currently include a project license. You can report bugs or suggest improvements through [GitHub Issues](https://github.com/RezaSanagoo/filmam/issues). For bug reports, include your Windows version, the steps to reproduce, and an example filename with any private information removed.
