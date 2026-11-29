# Compose a melodic study in Maqam Rast

We can stay near the lower Jins Rast for a whole phrase before we
ask an upper region to answer it. We'll write that departure and
return as a short electronic study. Listen for the ghammaz and the
pauses that make each part of the phrase intelligible. The examples
let us inspect a small part of the framework. The recordings give
you music made within its wider practice.

[MaqamWorld's maqam overview](https://www.maqamworld.com/en/maqam.php)
defines maqam as a framework of scale material, habitual phrases, modulation,
ornamentation, intonation, and aesthetic convention. Its melodic course is
*sayr*. The [Jins overview](https://www.maqamworld.com/en/jins.php) describes
a jins as a small melodic unit, its tonic as a resolution point, and the
ghammaz as the most important secondary emphasis and a common starting point
for modulation. The [Rast entry](https://www.maqamworld.com/en/maqam/rast.php)
places Jins Rast on the tonic and an upper Rast or Nahawand area from the fifth
degree.

Those observations produce a practical route:

1. [Compose inside the lower jins](01-frame-and-tuning.md).
2. [Put a generator in a subordinate role](02-phrases-and-poles.md).
3. [Write question, ghammaz, and qafla](03-direction-and-sayr.md).
4. [Arrange the complete study](04-complete-study.md).

The examples preserve Neume's registered `rast` modal frame and
`maqam_24edo` tuning recipe. Active `^degree` atoms state authored contour;
`mode_walk` remains visible as a quiet sketching process rather than being
mistaken for sayr; phrase and humanization transforms shape dynamics and timing.
The final arrangement adds an explicitly labelled electronic proxy for the
Maqsum skeleton.

## A scope contract

The 24-EDO recipe is a reproducible grid, not a complete theory of performed
Arab intonation. Scott Marcus's study of the
[interface between theory and practice](https://doi.org/10.2307/834466)
shows why theoretical divisions must not be collapsed into performed pitch.
The built-in `micro_pluck`, `hollow_flute`, `ambient_drone`, and default drum
kit distinguish software ensemble roles; they do not emulate oud, nay, qanun,
riqq, or tabla.

AMAR's discussion of
[taqsim](https://www.amar-foundation.org/107-the-taqsim-1/) adds another
boundary: freedom from a cyclic rhythm does not mean lack of internal rhythm,
and many melodic rules are learned through practice and listening rather than
verbal description. These fixed miniatures are composed pedagogical studies.

Build the CLI:

```text
cargo build -p neume-cli
```

Verify every `.neu` study through the public parser, scheduler, canonical
unparser, and reparser:

```text
cargo test -p neume-dsl --test activation_examples
```

The Maqam studies use the registered modal-frame, 24-EDO teaching coordinate,
ornament, punctuation, and scheduling surfaces. They do not claim a separate
structural package row in the cross-theory matrix. That distinction prevents
the same application seam from being counted again under a tradition label.

Then [compose inside the lower jins](01-frame-and-tuning.md).
