# Place two densities in a form

I'd like to hear the four attacks arrive gradually. Let's play two
on the first pass and all four on the second. The cycle takes the
same four pulses both times. We can record the number of attacks as
a *density*, expressed here as a fraction of the original.

Import `density_level`, `cycle_section`, and `cycle_hierarchy`. Take
out the literal voice and add these bindings. For each section we
supply a density and the number of cycles for which to use it.

```neume
half = density_level(1, name='half-density', over=2)
full = density_level(1, name='full-density', over=1)
enter = cycle_section(half, cycles=1, name='entry')
flower = cycle_section(full, cycles=1, name='full-interlock')
form = cycle_hierarchy([enter, flower], label='four-pulse-study')
```

```sh
neume expand examples/book/cyclic-interlocking/02-two-densities.neu
```

If we give `enter` two cycles, where will the full section begin?
Count the eight pulses of the entry, then start the full section on
the ninth. Its attacks still fall at phases 0 through 3. We'll keep
one cycle of each for the two-bar version and give the attacks to
players on the next page.

[Previous, mark four pulses](01-pointed-cycle.md) ·
[Next, assign the attacks](03-roles-and-realization.md)
