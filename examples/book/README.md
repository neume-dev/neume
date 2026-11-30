# Scores for the Neume book

The tutorial files here run at the point where the text introduces
them. For instance, `spectral/01-two-partials.neu` only defines a
spectrum, while the later files move one partial and ask for a
realization. Open the lesson beside the score to see which lines
each change adds. If you're trying a change of your own, copy that
stage and pass the copy to `neume play`. [Tutorial sequence and prerequisites](../../book/src/tutorials/sequence.md)

Find the first track and short arrangement under `foundations/`, pitch
gestures under `pitch-gesture/`, and the serial, spectral, and ensemble
studies in their named directories. Several directories also have
the finished score linked at the end of the tutorial. You can play
it once you know what each part is doing, or use it to check your own
working file.

Use `cargo test -p neume-dsl --test book_examples` to check the links to
these programs and their parse and print round trips. For standalone
pieces or a patch that needs an external host, use the other two
collections.
[Compositions](../compositions/README.md) · [Integration examples](../integrations/README.md)
