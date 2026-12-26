# VR Garage

One window that gets the Quest, the streamer, SteamVR and Le Mans Ultimate
talking over the USB cable, and tells you which step is broken when it isn't.

It drives ALVR (or WiVRn); it isn't a streamer itself. The video and tracking
still go through them.

<p align="center">
  <img src="docs/vr-garage.png" width="460" alt="VR Garage in demo mode">
</p>

## Getting it

There's no ready-made download here yet, so it's built from source. You need
[Rust](https://rustup.rs), then:

```sh
sudo apt install build-essential adb
git clone https://github.com/djpek/VR-Garage
cd VR-Garage
cargo build --release
./target/release/vr-garage
```

## Running it

    ./target/release/vr-garage

Needs `adb` for the headset side: `sudo apt install adb`. The first time, put the
headset on and allow USB debugging when it asks.

**Start race night** does the whole sequence: port-forwards the cable, starts
the streamer (ALVR brings up SteamVR by itself), waits for them, then launches
LMU. Put the headset on and open the ALVR (or WiVRn) app in it; it connects to
127.0.0.1 over the cable, no Wi-Fi involved.

Each step also has its own button, with a coloured dot saying whether it's
fine, needs attention, or is missing.

`--demo` pretends everything is installed and plugged in, to look around.
`--check` prints what it can see and exits, handy for a bug report.

## ALVR or WiVRn

Pick in Settings. ALVR + SteamVR is the default: it's what Beat Saber and the
rest need anyway. Switching stops the other streamer first; they can't share the
headset, and WiVRn swaps Steam's VR runtime for its own (xrizer) while it runs,
so "Steam games will use" shows which one is in charge right now.

## Keeping the link alive

`adb reverse` is forgotten whenever the cable blips. With "Keep the USB link
alive" on, the app re-makes it every few seconds while the headset is plugged
in, so a wobble on the cable doesn't mean a trip to the terminal.

## Headset and cable

Buttons to open the streamer app on the headset, wake it, or reboot it (the
usual fix for a black screen in the app). Below that, the things that quietly
ruin wired VR:

- **Link speed**: USB 2 (480 Mbit) means the wrong port or cable; the picture is
  capped and frames drop. USB 3 shows as 5000 Mbit.
- **USB power saving**: if the port is allowed to suspend the headset, the link
  drops mid-session. It shows the udev rule that stops it.
- **CPU governor**: "powersave" holds clocks down between frames.
- **LMU launch options**: shows what Steam will run LMU with, and warns when they
  still point at WiVRn while you're on ALVR (or the other way round).

## ALVR quality

Three presets written into ALVR's settings file (with ALVR closed): Smooth,
Balanced and Sharp, all at 72 Hz with a high constant bitrate, since the cable
has bandwidth to spare. A backup of the file is kept the first time.

## Other games

Beat Saber is there by default. Each game remembers which streamer it needs,
and launching it starts that streamer first.

## LMU VR graphics tune

`scripts/lmu-vr-tune.sh` sets Le Mans Ultimate's VR graphics for a mid-range card. It was
written for an RX 6600 and a Quest 2. Close the game first.

```sh
./scripts/lmu-vr-tune.sh            # balanced: 70 % render scale, MSAA 2x
./scripts/lmu-vr-tune.sh sharp      # 80 % render scale, if balanced has room to spare
./scripts/lmu-vr-tune.sh show       # print what's set now
./scripts/lmu-vr-tune.sh restore    # put your own settings back
```

It copies your settings to `UserData/tune-backup-<date>/` before the first change. If the
game isn't in the usual Steam folder, set `LMU_DIR` to where it is.

## If a step is red

- **Headset: adb missing** — `sudo apt install adb`
- **Headset: unauthorized** — put it on, tick "Allow USB debugging"
- **ALVR not found** — put `alvr_dashboard` on your PATH, or paste the full
  path into Settings > Commands
- **Steam games will use xrizer** — WiVRn is (or was) running; stop it and
  SteamVR goes back to normal
- Still stuck: the last lines of the streamer's log are shown under "What
  happened"; open an issue with a screenshot

## License

[Apache License 2.0](LICENSE): free to use, change and share, including commercially.
If you share VR Garage or something based on it, keep the license and the
[NOTICE](NOTICE) file, which credits Dj vrYT, and say which files you changed.
The SN Pro font is under the SIL Open Font License (`assets/OFL.txt`).
