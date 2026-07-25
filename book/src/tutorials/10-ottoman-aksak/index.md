# Aksak: meter, grouping, and named usul

Time budget: about fifty-five minutes, divided into four chapters.

This tutorial builds a 9/8 listening study around Neume's existing
`usul_aksak_9_8` punctuation and Boolean onset lenses. You will learn to hear
2+2+2+3, reconstruct the six stroke starts of a classroom Aksak pattern, and
place a simple nine-slot melody against the cycle.

The most important lesson is a distinction: **9/8 is a meter, 2+2+2+3 is an
additive grouping, and Aksak is a named usul with characteristic strokes.**
Those descriptions overlap, but they are not synonyms.

An academic signal-processing article makes the distinction unusually clear:
the specific Aksak usul has length nine and is commonly notated 9/8, while
*aksak* can also name a wider category of asymmetric cycles
([Karaosmanoğlu et al., “Usul and Makam Driven Automatic Melodic Segmentation”](https://doi.org/10.1080/09298215.2014.924535)).
The TDV İslâm Ansiklopedisi gives the named Aksak as a nine-time, six-stroke
small usul written with an eighth-note unit
([Tanrıkorur, “Aksak”](https://islamansiklopedisi.org.tr/aksak)).

## What you will learn

By the end you will be able to:

1. Set an actual 9/8 bar with `@meter 9/8`.
2. Use the existing `punctuate(:usul_aksak_9_8)` seam and describe exactly
   what its current teaching scaffold represents.
3. Use `onsets` masks to mark the six darb starts
   DÜÜM, TE, KE, DÜÜM, TEEK, TEK.
4. Hear the additive boundary sequence 2+2+2+3 without calling every 9/8
   rhythm Aksak usul.
5. State why a generic Balkan odd-meter pattern and an Ottoman or Turkish
   named usul require different names and evidence.

## Prerequisites

Complete [Your first sound](../01-first-sound.md) and make sure
`cargo run -p neume-cli -- --help` works. Headphones may help distinguish the
generic General MIDI guide pitches, but those pitches are not recordings or
models of Ottoman/Turkish hand-drum timbres.

All runnable files live in `examples/book/ottoman-aksak/`, and every Neume
listing below includes one of those files directly.

## The route

1. **[Meter is not usul](./01-meter-is-not-usul.md)** separates the three
   layers before you write music.
2. **[Use the named punctuation](./02-use-the-punctuation.md)** auditions
   Neume's existing 2+2+2+3 scaffold and identifies its limits.
3. **[Rebuild the darb starts](./03-rebuild-the-darb-starts.md)** uses
   explicit onset masks to hear the six-stroke teaching pattern.
4. **[Compose a bounded study](./04-compose-a-study.md)** adds a melody while
   keeping meter, grouping, and makam claims separate.

## Historical and cultural scope

The Turkish Ministry of Culture describes present-day Turkish Classical Music
as a continuation of Ottoman musical practice adapted to current norms, and
lists usul as one part of a much larger system of forms, makam, performance,
and repertoire
([“Ottoman Music”](https://www.ktb.gov.tr/EN-120261/ottoman-music.html)).
This tutorial says *Ottoman/Turkish* when discussing that documented
continuity. It does not imply that every modern Turkish performance is
historically Ottoman, or that one computer pattern captures the meşk learning
tradition.

It also does not relabel Bulgarian, Macedonian, Greek, Armenian, Romani, Arab,
or other regional odd-meter practices as Ottoman usul. A surface sum such as
2+2+2+3 can travel across repertories while names, strokes, movement, phrase,
and social history remain distinct.

Continue to [Meter is not usul](./01-meter-is-not-usul.md).
