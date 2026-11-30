# Establish Sa

I'll use middle C for Sa in this phrase. Sa gives us a pitch we can
establish and then return to. A pitch with a function of that kind in a
framework is called a *pole* in the package. When we speak of Sa in a
movement, we're referring to its place in the framework.

The package writes a melodic position as a degree and a register offset.
Let's give Sa degree zero in the middle register.

```neume
use org.neume.theory.directional_modal exposing [pedagogical_yaman, position]

framework = pedagogical_yaman()
sa = position(0, register=0)
```

The first file also has a literal MIDI 60 in the voice. Give it a listen
so you'll have a reference when we start moving around it.

```sh
neume play examples/book/directional-yaman/01-establish-sa.neu \
  --output yaman-sa.wav --seconds 3
```

**Question.** If you change `sa` to `position(0, register=1)` here, what
changes in the WAV?

**Answer.** You still hear MIDI 60 because the voice plays the literal
note. The position is one period higher in the framework. We'll connect
the position to the voice through a route on the next page.

[Next, dwell on Ga](02-route-and-gesture.md)
