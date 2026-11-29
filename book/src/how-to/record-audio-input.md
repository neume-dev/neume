# Record audio input as a clip

Arm a track when you want a microphone or line input to become a
launchable clip. Start with a session in the TUI and a profile with
input enabled. [Configure duplex audio](configure-duplex-audio.md)

## In the TUI improv mode

Press F2 to switch to improv mode. Suppose your session has a track
named `lead`. Arm it, play the part, then disarm it.

```text
:rec arm lead
:rec disarm lead
```

You can also place the cursor on the track and press `r` to toggle
its armed state. Arming starts capture. Disarming completes the take.
Only one track records at a time. Arming another track completes and
disarms the preceding one.

If the profile uses explicit named input buses, use a session with an
`AudioCaptureRoute` for the armed track. The capture then uses
the channels in its mapped bus. [Physical channel maps](../reference/audio-profiles.md#explicit-physical-channel-maps)

## Play and save the take

Once the runtime admits the finished take, it appears in the track's
first empty clip slot. Move to that slot in the grid and hit Enter to
launch it. The normal clip launch boundary applies to playback.

With a saved source such as `song.neu`, Neume writes the audio into
`song.assets/` as a WAV. For example, the first take on track zero is
`track0_take_1.wav`. Save a `.neume-project` snapshot and keep both the
source and assets to reopen the take. [Save and load a runtime project](save-load-project.md)

## See also

- [Reference: TUI (`:rec`)](../reference/tui.md)
- Implementation: [`crates/neume-rt/src/audio_in.rs`](https://github.com/neume-dev/neume/blob/main/crates/neume-rt/src/audio_in.rs).
