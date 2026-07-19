# 5. Arrangement

Time budget: about fifteen minutes.

You have eleven voices that already span the whole 128-bar timeline. Now you label the bar grid: eleven `section` declarations that name what is happening when.

## Sections are labels, not gates

The voice declarations you wrote in chapters 2-4 carry the full arrangement inside them. The kick already knows it rests during bars 48-55 and 96-103; the pad already knows it does not enter until bar 32; the stab already knows it punches out from bar 40 through 47. The piece will play correctly without any `section` declarations at all.

What sections give you is *names for time*. They serve four roles:

1. The TUI's status line shows the active section name as the transport advances. Reading "main" is more informative than reading "bar 67".
2. The MIDI / MusicXML / Reaper exporters carry section names through as track markers (MIDI) or rehearsal marks (MusicXML / Reaper) so downstream DAWs and scoring software can show the arrangement plan.
3. The improv-mode TUI (`F2`) uses sections as launch quanta: pressing `:goto rebuild` jumps the transport to bar 104 on the next bar boundary.
4. The `neume history blame --section main` workflow lets you ask "which commits changed the main section?", treating the section as a versionable unit.

If you skip sections, the piece still plays. If you want any of these four features, you write them.

## Writing the eleven sections

Append the section block from [`microhouse_d_dorian.neu:371-382`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L371-L382):

```neume
section 'intro'      bars   0..8    voices all
section 'bass_in'    bars   8..16   voices all
section 'perc_in'    bars  16..24   voices all
section 'stab_in'    bars  24..32   voices all
section 'pad_in'     bars  32..40   voices all
section 'clap_in'    bars  40..48   voices all
section 'break_1'    bars  48..56   voices all
section 'main'       bars  56..96   voices all
section 'break_2'    bars  96..104  voices all
section 'rebuild'    bars 104..120  voices all
section 'outro'      bars 120..128  voices all
```

The shape is `section 'NAME' bars LO..HI voices SELECTOR`. The bar range is half-open: `bars 0..8` covers bars 0 through 7 inclusive (eight bars). `voices all` selects every voice declared in the program. The grammar also accepts `voices [a, b, c]` to restrict the section's scope to a named subset, but every section in this piece is whole-arrangement so `all` is right everywhere.

Section names should be short, lowercase, snake-case identifiers. The bundled file uses `intro`, `bass_in`, `perc_in`, `stab_in`, `pad_in`, `clap_in`, `break_1`, `main`, `break_2`, `rebuild`, `outro`. These names map directly onto the bar grid in the index of this tutorial.

The breakdown sections (`break_1`, `break_2`) are eight bars each and sit between the build sections and the main / outro respectively. The main section is forty bars (the longest), and `rebuild` is sixteen bars (one full chord cycle). The build sections at the start are deliberately monotonic in length (eight bars each) so the listener can lock to the pacing; the variable lengths in the middle (40 + 16 + 8) break that pacing once you have established it.

## The arrangement grid in one diagram

```text
bars      voices in
─────  ────────────────────────────────────────────────
  0    kick, hat_closed, shaker
  8    + sub
 16    + hat_open, perc_rim, pad_air
 24    + stab
 32    + pad
 40    + clap
 48    BREAKDOWN (drop kick, sub, clap, perc)
 56    + perc_wood_dub  -- start of `main`
 64    + cowbell, ride
 96    BREAKDOWN
104    full kit returns -- `rebuild`
120    `outro` -- everything fades over the last 8 bars
128    end
```

This diagram is what your eleven `section` declarations say, mapped against the eleven voices. Reading down the left column, each section's start bar is also the bar at which a new voice enters (or two voices drop out for a breakdown).

The structure is the canonical long-form house arrangement: eight bars of intro, six 8-bar build sections, an 8-bar breakdown, a 40-bar main, an 8-bar second breakdown, a 16-bar rebuild, an 8-bar outro. 128 bars total. At 122 BPM each bar is $\frac{60}{122} \cdot 4 \approx 1.967\,\mathrm{s}$, so the piece runs $128 \cdot 1.967 \approx 252\,\mathrm{s} = 4\,\mathrm{minutes}\ 12\,\mathrm{s}$. The header comment in the source rounds this to "~4:11 at 122 BPM" (the rounding falls slightly low because the BPM is exactly 122; the source's estimate is what you would tell a venue when handing in the track).

Parse the file:

```text
cargo run -p neume-cli -- parse examples/work/microhouse.neu
```

The summary should now report eleven sections. The runtime now has enough information to play the piece end-to-end with the section name showing in the status line:

```text
cargo run -p neume-cli -- play examples/work/microhouse.neu
```

You should hear the whole arrangement from intro through outro, with the kit building up over the first 48 bars, the first breakdown, the main section with cowbell and ride entering at bar 64, the second breakdown, the rebuild, and the outro fading everything out. The piece is musically complete.

## Why label like this

Microhouse and rominimal records tend to run between four and eight minutes per track because the genre's listening contract requires time to do its work. The 128-bar / 4:11 form here is the short end of that. The 11-section arrangement is the minimum granularity the music demands: every named section is the *next step* in the form, the place where the listener is supposed to register that something joined or dropped. If you cannot say in a few words what changes at the start of a section, the section probably should not exist (and the source comment block at the top of the file does exactly this: each section gets one line saying what enters or leaves).

### A note for musicologists

The section grammar implements a coarse-grained reduction of the timeline, the same data shape Lerdahl and Jackendoff's GTTM time-span theory [@lerdahl1983generative] uses to express musical grouping at a level above bars but below the whole work. The `neume-hierarchy` crate (see the [explanation chapter](../../explanation/free-hierarchy.md)) lifts this further into a free hierarchical algebra over voices and offers a Schenkerian prolongation reduction and a Narmour implication-realisation classifier. Sections in the surface DSL are the *coarsest* reduction layer; finer reductions are recovered by analysis passes.

## What you have so far

The piece is structurally complete: 11 sections, 11 voices, full 128-bar form. What remains is the mix, which is where microhouse lives or dies.

## See also

- [Reference: declarations (section)](../../reference/declarations.md#section)
- [Explanation: arrangement vs session](../../explanation/arrangement-vs-session.md)
- [Explanation: free hierarchy and reductions](../../explanation/free-hierarchy.md)
- [Previous: harmony](./04-harmony.md)
- [Next: mixing](./06-mixing.md)
