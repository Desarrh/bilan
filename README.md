# Recap

**[⬇ Télécharger Recap.exe / Download](https://github.com/Desarrh/recap/releases/latest/download/Recap.exe)**

Part of [Copper](https://github.com/Desarrh/copper), a set of small Windows apps · [Recap page with screenshots](https://github.com/Desarrh/copper/blob/main/docs/bilan.md)

Weekly review for Windows (formerly Bilan) that crosses sport, gaming, dev and (later) video data into one page, with plain factual findings
("3 sessions, 0 on weeks with more than 15 h of gaming"). Rust + egui, CPU rendering, single portable exe, everything stays local.

Sources (all optional and read-only, a missing source is simply skipped):
- **Dev**: `git log` of the repositories under `C:\Dev`, filtered by author.
- **Gaming**: playtime snapshots of the Ultimate launcher (`%APPDATA%\dev.local.launcher`), estimated per week.
- **Sport**: the latest `appli-sport-*.json` export (Downloads or `%APPDATA%\Recap\sport`).
- **Clipboard & screenshots**: `Memoire.exe --stats-semaine --json`, when installed.

The page shows 12 weeks side by side (gaming, workouts and commits on one week axis, a gaming × workouts scatter plot, highlights); hover a bar for that week's details.
Appearance (⋯ menu or Ctrl+K): background image, glass opacity down to 0 %, Dark / Light / Match Windows theme.

Keys: ←/→ previous/next week, F5 reload (all three can be changed: ⋯ → Shortcuts…), Ctrl+K command palette, F1 help.
For the app launcher: `Recap.exe --resume` (one line about last week) and `Recap.exe --chiffres` (today's active time from the Control app, today's gaming minutes, this week's commits). `Recap.exe --photo` records today's playtime snapshot silently (run daily by the Control app).
An optional scheduled task (menu ⋯, off by default) opens Recap on Monday without stealing focus.

## Language

The interface is available in **English** and **French**. Recap follows the Windows regional format (then the display language); you can change it at any time
from the ⋯ menu (Language) or the command palette (Ctrl+K), without restarting.

## Install

Download `Recap.exe` from the [latest release](https://github.com/Desarrh/recap/releases/latest) and run it. There is nothing to
install, and Recap can update itself from then on.

License: GPL-3.0-or-later.
