# Ableton Extensions capability audit worksheet

Status: not reviewed. Do not fill this worksheet by inference from Live's UI,
MIDI export, Max for Live, Link, Link Audio, or public marketing text.

Record the exact Live edition, version, beta build, SDK release, Node version,
operating system, audit date, reviewers, and distributability decision before
recording any capability. Keep restricted call names inside the authorized
access boundary unless the licensing review explicitly permits publication.

For each area, record invocation context, readable values, writable values,
identity and revision behavior, transaction or undo behavior, limits, errors,
and the verified distributable summary.

| Area | Context | Read | Write | Identity and revision | Undo or transaction | Limits and errors | Evidence status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Tracks and routing | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Scenes and session placement | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Arrangement placement | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| MIDI Notes clips and loop boundaries | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Step Sequencer clips and loop boundaries | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Notes, probability, and MPE | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Tempo and meter | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Tuning | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Automation and modulation | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Devices and parameters | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Audio clips and assets | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Selection and focus | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| UI and user approval | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Filesystem and network | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Local process handoff | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |
| Realtime and background work | Pending audit | Unknown | Unknown | Unknown | Unknown | Unknown | Not reviewed |

The final matrix must map every supported Neume operation to verified SDK
behavior and mark every absent or unstable operation explicitly. It must not
choose a transport before the audit establishes the permitted handoff.

Live 13 beta limits the Extensions SDK's MIDI clip type to MIDI Notes clips.
Verify selection and identity separately for Step Sequencer clips. If an
operation is unavailable for a clip type, preserve that distinction when
reporting the selected scope or an unsupported edit. Record the result on
the exact beta under review. [Live 13 beta release notes](https://www.ableton.com/en/release-notes/live-13-beta/)
