# neume-ornament

An ornament can call for extra notes, a change of pitch within one note,
or both. `OrnamentRegistry` takes a named decoration and realizes it
against the tuning. For instance, a continuous bend is a pitch gesture
first. The destination chooses its bend range and any MIDI channels
when it renders that gesture.

Start with `OrnamentRegistry::with_builtins` and call `realize_decoration`
for a decoration carried by an event. If you need another realization,
implement `OrnamentRealize` and register it. A package can supply
tradition-specific decisions about which ornament to use and where it
belongs.

To hear the difference between a sustained note and the same note with an
oscillation, follow the two renders in the Yaman exercise. The library is
part of the source workspace.
[Add oscillation to a Yaman phrase](../../book/src/tutorials/06-hindustani/05-kampita-study.md) ·
[Continuous pitch gestures](../../book/src/reference/pitch-gestures.md) ·
[Registry and realization API](src/registry.rs)

[MIT license](../../LICENSE)
