# 2. Write phrases around structural poles

This chapter turns a scale probe into four short phrases. The goal is to hear
areas of emphasis and return, not to maximize pitch variety.

## Load the phrase study

Open `examples/book/maqam-rast/03-phrases.neu`:

```neume
{{#include ../../../../examples/book/maqam-rast/03-phrases.neu}}
```

Render it:

```text
cargo run -p neume-cli -- play examples/book/maqam-rast/03-phrases.neu \
  --output /tmp/rast-phrases.wav
```

The mini string contains four groups of eight events, one group for each
one-bar phrase. Whitespace does not add musical structure by itself; count
the events when locating the intended phrase boundaries for an edit.

## Phrase 1: establish the lower area

The first eight events move away from the tonic and return toward it. Repeat
the rendered bar several times. The limited ambitus is intentional:
MaqamWorld defines a
[jins as a three-, four-, or five-note melodic unit](https://www.maqamworld.com/en/jins.php),
not as an arbitrary slice of a global scale. The tutorial cannot teach the
full vocabulary of Jins Rast, but it can teach you to compose locally before
expanding the range.

## Phrase 2: approach the secondary pole

The second bar reaches farther upward. Rast commonly places an upper jins
from its fifth-degree region; the
[Rast page](https://www.maqamworld.com/en/maqam/rast.php) describes upper
Rast or Nahawand alternatives. Neume's current `rast` frame records one
computational view. It does not select a modulation for you.

Treat the upper arrival as a question. Do not fill every event with a new
pitch. Repetition and return make the pole audible.

## Phrase 3: remain above before descending

The third bar starts in the upper area rather than leaping there halfway
through. This is the first moment the study asks the listener to hear two
regions in relation.

The word *ghammaz* is useful here because it names more than "scale degree
five." It is a point of melodic emphasis and a common place for a new jins to
begin. That function is why `ModalFrame` stores structural roles separately
from its ordered degree lists.

## Phrase 4: cadence by reduction

The last bar contracts the range and returns. A good exercise is to edit only
its final four source pitches, render again, and compare:

- a direct descent can sound conclusive but generic;
- circling the tonic can strengthen return;
- ending above the tonic leaves the four-bar unit open.

Keep the original file intact and make experiments in `examples/work/`.

## Verify after editing

Use both the parser and scheduler:

```text
cargo run -p neume-cli -- parse examples/book/maqam-rast/03-phrases.neu
cargo test -p neume-dsl --test book_examples
```

Passing the test means the syntax, registry lookup, tuning, modal lens, and
schedule agree. It does not certify idiomatic phrasing. For that, compare your
result with recordings and seek feedback from musicians who practice the
tradition.

Continue to [Compare contour with a directed walk](./03-direction-and-sayr.md).
