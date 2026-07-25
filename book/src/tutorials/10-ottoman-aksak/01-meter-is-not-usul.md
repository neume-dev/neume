# 1. Meter is not usul

Time budget: about ten minutes.

Before opening a sound file, build a three-layer model.

## Layer 1: the written meter

`9/8` says that the notated bar spans nine eighth-note units. It does not tell
you where to accent, which hand stroke to use, how a melody relates to the
cycle, or which named usul is sounding.

In Neume, write the layer explicitly as `@meter 9/8`.

Without that directive, the default meter is 4/4. Merely putting nine tokens in
a string does not turn the global bar into 9/8.

## Layer 2: additive grouping

One way to partition nine eighths is:

```text
2 + 2 + 2 + 3
```

Count it as `ONE two | ONE two | ONE two | ONE two three`. This grouping makes
the last unit longer than the preceding units. The Ministry of Culture calls
2+2+2+3 the form that properly bears the Aksak name in its overview
([Turkish Ministry of Culture](https://www.ktb.gov.tr/EN-120261/ottoman-music.html)).

Grouping still does not specify all darb strokes. It only locates four additive
units.

## Layer 3: the named usul

A usul is a learned rhythmic cycle with a characteristic arrangement of
durations, stresses, and strokes. The TDV encyclopedia describes Aksak as nine
time units and six strokes, not four generic accents
([TDV İslâm Ansiklopedisi](https://islamansiklopedisi.org.tr/aksak)).

The Turkish Ministry of Education textbook page used later in this tutorial
derives Aksak from Sofyan plus Türk Aksağı and lists a sequence of named
strokes
([THM Teori ve Uygulaması, p. 85](https://ogmmateryal.eba.gov.tr/kitap/guzel-sanatlar-lisesi/muzik/12/thm-teori-tsm/files/basic-html/page85.html)).
That sequence carries more information than the fraction 9/8.

## Why the distinction matters

Several 9-time Turkish usuls have different internal stroke patterns. The same
government textbook contrasts Aksak with Evfer and Raks Aksağı, while Anadolu
University teaches Aksak, Evfer, Raks Aksağı, Oynak, and other usuls as named
items in its Turkish Music curriculum
([Anadolu University course content](https://www.anadolu.edu.tr/en/academics/faculties/course/244360/tempos-in-turkish-music-i/content)).

Therefore:

- A MIDI file in 9/8 is not automatically Aksak.
- A 2+2+2+3 accent pattern is not automatically a complete usul.
- A named Aksak usul is not a generic label for every Balkan nine-beat dance.

Karaosmanoğlu and colleagues make the final ambiguity explicit: *aksak* names
both a specific usul and a broader asymmetric category in different contexts
([Journal of New Music Research](https://doi.org/10.1080/09298215.2014.924535)).
Always say which meaning you intend.

## A spoken checkpoint

Clap four group starts while speaking nine subdivisions:

```text
CLAP two | CLAP two | CLAP two | CLAP two three
```

Then speak six stroke names across the same nine units:

```text
DÜÜM(2) TE(1) KE(1) DÜÜM(2) TEEK(2) TEK(1)
```

The first line is the additive skeleton. The second is one classroom spelling
of the named usul. You will code both, separately.

Continue to [Use the named punctuation](./02-use-the-punctuation.md).
