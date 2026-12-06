# QuadCast Control

QuadCast Control is a small Windows tray app for the HyperX QuadCast S microphone. It controls the microphone's lighting and audio levels, so you don't need NGENUITY for it.

![QuadCast Control window](docs/screenshots/main-en.png)

## What it does

The app talks to the microphone directly over USB and through the Windows audio system. It runs in the system tray and applies your saved settings every time Windows starts or the microphone is plugged in.

- Lighting
  - Effects: Solid, Breathing, Cycle, Confetti, Sun and Twilight
  - Separate colors for the upper and lower zone, plus speed and brightness
  - Presets: save your own lighting setups, and duplicate, rename or delete them
- Audio
  - Mic volume, with an on/off switch
  - Monitoring, which is how loud you hear your own voice in the headphones, with an on/off switch
  - Headphone volume, with an on/off switch
- Mute status
  - When you tap the mute sensor on top of the microphone, the window and the tray icon show it.
  - When the mic is switched off in the app or in Windows, the lighting turns off.
- Profiles
  - A profile stores the three audio levels and a lighting preset.
  - You switch profiles in the window or in the tray menu.
- Start with Windows (optional) and automatic updates
- English and German interface

The gain knob and the polar pattern knob on the microphone are hardware controls, so the app can't change them.

![QuadCast Control window in German](docs/screenshots/main-de.png)

## Download and install

Download the latest version from the [Releases page](https://github.com/Diddlik/quadcast-control/releases/latest). There are two files:

| File | Use |
|---|---|
| `QuadCast.Control_<version>_x64-setup.exe` | Installer. It adds a Start menu entry and updates itself when a new version comes out. |
| `QuadCast-Control_<version>_x64-portable.exe` | Single program file without installation. It tells you when a new version is available, but you download it yourself. |

You need Windows 10 or 11. The app uses Microsoft Edge WebView2, which is part of current Windows versions.

Close NGENUITY before you use QuadCast Control. Both programs send lighting data to the microphone, so they would overwrite each other. While NGENUITY is open, QuadCast Control pauses the lighting and shows a notice, but the audio controls keep working.

## Updates

The installed app checks GitHub for a new version when it starts and every 6 hours after that. When it finds one, it shows a notice in the window and in the tray menu. One click downloads the update, checks its signature, installs it and restarts the app. The app only installs updates with a valid signature.

## Build from source

You need [Rust](https://www.rust-lang.org/tools/install) and [Node.js](https://nodejs.org/). Node.js is only used to build the user interface. The finished program doesn't contain it.

```
npm install
npm run tauri dev      # run in development mode
npm run tauri build    # build the installer and the program file
```

The logic for the microphone, lighting, audio and profiles is written in Rust and lives in `src-tauri/src`. The user interface is HTML, CSS and TypeScript in `src`.

## Release

1. Once, add the repository secrets `TAURI_SIGNING_PRIVATE_KEY` (contents of the private updater key) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The build fails without them.
2. Push a version tag, e.g. `git tag v0.2.0 && git push origin v0.2.0`.
3. GitHub Actions builds on Windows and publishes a release with the installer, the portable program file, the `.sig` signature files and `latest.json` for the updater.

The version in the app and the installer comes from the tag, so `v0.2.0` becomes `0.2.0`.

## License

QuadCast Control is released under the [MIT License](LICENSE).

## Note

QuadCast Control is an independent project. It isn't made, supported or endorsed by HP or HyperX. HyperX, QuadCast and NGENUITY are trademarks of their owners.
