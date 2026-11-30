# Dwell on Ga

After the Sa we just heard, let's go to Ga, go up to Ma tivra, and come
back to Ga. In the package I'll call this a `:dwell`. The name `dwell.Ga`
lets us find our particular movement in the report. The kind and the
reference to Ga tell the package how to check the position sequence.

Add `movement` and `route` to the import. Keep the `framework` and `sa`
bindings, then put the two movements in a route in the order we want to
hear them.

```neume
ga = position(7, register=0)
ma = position(11, register=0)

establish = movement([sa], kind=:establish, label='establish.Sa', reference='Sa', direction='', register_band='madhya')
dwell = movement([ga, ma, ga], kind=:dwell, label='dwell.Ga', reference='Ga', direction='', register_band='madhya')

opening = route([establish, dwell], name='yaman-dwell-study')
```

We'll look at `target_fixed_midi` and `fixed_midi()` on the next page.
For now, you can hear the route with the settings in this copy.

```sh
neume play examples/book/directional-yaman/02-dwell-on-ga.neu \
  --output yaman-dwell.wav --seconds 5
```

Try singing along after the first note. Where does the last note take
you back to? The opening Sa was a movement of its own. It's Ga that
begins and ends the turn.

[Previous, establish Sa](01-framework-not-scale.md) ·
[Next, check the movement](03-structure-and-diagnostics.md)
