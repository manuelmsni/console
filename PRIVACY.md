# Privacy policy

Last updated: 29 November 2026

Console is a terminal program that runs on your computer. Nobody involved in making it runs a
server for it. It has no accounts, analytics, telemetry or advertising. The developer never
receives any of your data.

## What stays on your computer

Your tabs, their history, saved commands, macros, places, SSH servers and settings are kept in
the app's data folder, encrypted:

- **Normal version:** `%APPDATA%\console\` on Windows, protected by your Windows account.
- **Portable version:** the `data` folder next to the program, protected by your password.

SSH keys stay in your `.ssh` folder, where the system's `ssh` keeps them. Console never sends
them anywhere.

## What goes over the internet

Console connects to other services only for the following:

- **Checking for updates** (can be turned off in Settings → General). The app asks GitHub's
  public API for the latest release of this repository, without any credentials. If you accept
  an update, it is downloaded from GitHub. GitHub sees the request like any other visit to its
  website: see the [GitHub privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement).
- **Backup in Google Drive**, only if you connect it (see below).
- **What you do in the terminal yourself**: the commands you run, SSH connections, links you
  open. These are made by you and by the programs you start, not by Console.

## Backup in Google Drive

This feature is optional. Nothing is sent to Google until you press "Connect Google Drive" in
Settings → Backup and accept in your browser.

**Permission requested.** Only `https://www.googleapis.com/auth/drive.appdata`. This gives
access only to a hidden folder in your Google Drive that belongs to Console. Console cannot
see, read or change any of your other files. To show which account is connected, Console also
asks Google for that account's email address.

**What is stored in Google Drive.** It keeps one file, `console-settings.backup`, which
contains:

- your saved commands
- your macros
- your places
- your SSH server list (names, addresses, users and ports, not keys)
- your settings

It also stores the date of the backup and the app version. Tabs, their history and SSH keys
are not included. The file is protected by your Google account. It is not encrypted with a
separate password.

**What is stored on your computer.** It keeps the permission Google gives the app (a "refresh
token") and the connected email address. They are in `google_drive.json`, in the app's data
folder, encrypted like the rest of your data.

**How the data is used.** Data from Google is only used to save your backup and to restore it
on the computers where you connect the same account. It is not sent to the developer or to
anyone else, and it is not used for advertising or to train AI or machine learning models.
Console's use and transfer of information received from Google APIs follows the
[Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy),
including the Limited Use requirements.

**How to delete it.**

- **Disconnect** (Settings → Backup) withdraws the permission and deletes `google_drive.json`
  from your computer. The backup stays in your Drive.
- **Delete the backup:** in Google Drive, open Settings → Manage apps, then Console → Options →
  Delete hidden app data.
- **Withdraw the permission from Google's side:** go to your Google Account → Security →
  Third-party apps and services.

## Changes

If this policy changes, the new version will be published in this file, with its date, in the
[repository](https://github.com/manuelmsni/console).

## Contact

For questions, open an issue in the
[repository](https://github.com/manuelmsni/console/issues).
