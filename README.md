# Perihelion
**STT app made for VRChat!!**

Perihelion runs a tiny (not) Qwen3 ASR model directly on your machine and connects it to VRChat.

---
## Features?
- Offline...Yeah. It's an offline model.
- It connects to VRChat via OSC.
- It can be set to listen via a toggle, an avatar parameter, or always on.
- You can set up Hotwords in case the model keeps ignoring your phrases.
- Runs on CPU. Your GPU already has enough avatars to worry about.
- It can remember your model and load it when you open the app.
- A mic meter so you can tell if it's actually hearing you.
- Model repair, in case the download decides to eat itself.
---
## Getting it
Grab the latest build from [Releases](../../releases). Duh.
> **Windows only for now.** I don't have a Linux machine to test, sorry!!
---
## First launch
Open **Manage**, pick a model, and hit **Download**.
- **0.6B** is about 1 GB. The smaller one.
- **1.7B** is about 2.4 GB. Bigger, hungrier, might hear you better.

Hit **Start** once it's downloaded, pick your mic in **Settings**, then **Start listening** on Main. Talk. Pause. Words.

Want it to load your model next time? Turn on **Load remembered model at startup** in Settings. It remembers the last model you successfully started. This is off by default.

---
## How to use this thing
Honestly a lot of it is self-explanatory, but here's some more important stuff so you're not confused.
### AI Preferences
- **CPU Threads**
  - 1 to 16. More threads can be faster, but please don't increase it from the default `4` unless you know what you're doing
### Custom Dictionary
One word or phrase per line. The model will try harder to recognize these. Useful for names and whatever weird shit your friends keep saying.

Up to **32 terms / 256 characters total**. Hit **Apply Settings & Reload** when you're done.
### Manage Models
- **Start / Stop** loads or unloads the model. Pick the smaller one if the bigger one is bullying your CPU.
- **Verify / Repair** checks the files and replaces the broken ones. Stop the model first.
- **Retry / Repair** shows up if a download fails. The good files stay, so you don't have to download the entire thing again.
### Danger Zone
- **Delete** in Manage deletes that model's files. Use this if you really want it gone. You can redownload it immediately
- **Reset Config** nukes all your settings back to factory defaults. Useful if you broke something
---
## Will it run on my grandma's life support?
If your PC can handle 5 eboy avatars it can handle this.

---
## Building it yourself
If you're into that:
- [Rust](https://rustup.rs/) (latest stable)
- A C++ compiler (MSVC on Windows)
```bash
git clone https://github.com/Izcahuatl/perihelion.git
cd perihelion
cargo build --release
```
You'll find the binary at `target/release/perihelion.exe`. Keep the DLLs next to it. They're not decorations.

---
## Waaaahh it broke
**"Model not ready" / won't start**
- Make sure your PC isn't a coffee maker
- Use **Verify / Repair** or **Retry / Repair** in Manage

**It's hearing things wrong**
- Try the 1.7B model if your PC can handle it
- Add the problematic words to the **Custom Dictionary**
- Check your mic. If it sounds like you're underwater, the AI will think you're underwater

**No text / mic meter isn't moving**
- Did you start a model and turn listening on?
- Check the microphone in Settings. Two devices can both call themselves Microphone because apparently that's helpful
- **Refresh** if you just plugged it in

**OSC mode does nothing**
- Is OSC enabled in VRChat? (`Options > OSC > Enabled`)
- Does your avatar actually have a parameter named `perihelion`?
- Can it even access ports 9000/9001?

**App crashes on launch**
- Nuke your config folder and start fresh:
  - `%APPDATA%\perihelion\` on Windows
---
## Serious License Stuff
Copyright (C) 2026 Izcahuatl

This program is free software: you can redistribute it and/or modify
it under the terms of the GNU Affero General Public License as published
by the Free Software Foundation, either version 3 of the License, or
(at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU Affero General Public License for more details.

You should have received a copy of the GNU Affero General Public License
along with this program. It can also be found at <https://www.gnu.org/licenses/>.
