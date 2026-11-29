# Share a score revision on AT Protocol

A *composition record* gives people a stable place to find the selected
version of a score. A *revision record* identifies the selected source bytes,
package context, and an inspectable part of the musical structure. A strong
reference pairs that record's AT URI with its content ID, or CID. This lets a
reader ask for the revision they saw earlier, even if the author has selected
another revision in the meantime.

## Preview and verify a revision

Run the offline preview from the repository. Select the score and enter its
license. The preview reads the normal Neume package registry and projects the
retained owner evidence into pinned Lexicons checked with Panproto. For Cycle
Flower, that evidence includes the pointed cycle, its 3/6/3 density hierarchy,
and the realized roles. For Yaman in Teental it includes the declared tuning
and cycle along with its voice identities.

```sh
cargo run --locked -p neume-atproto -- preview \
  examples/book/cyclic-interlocking/cycle-flower.neu \
  --composition at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/test.neume.score.composition/3ltest2222222 \
  --created-at 2026-11-29T00:00:00Z --license MIT > revision.json
cargo run --locked -p neume-atproto -- verify revision.json \
  examples/book/cyclic-interlocking/cycle-flower.neu
```

Use `check-identity` to check that Panproto preserves the declared projection
through an identity migration. The Dockerized PDS rehearsal checks the complete
record by CID, including undeclared fields and the blob descriptor. It also
checks two revisions, an atomic move of the composition pointer, rejection of
a stale publisher, and exact-source import. You can authorize a checked
project bundle and a source-bound audio excerpt as separate attachments.
The `test.neume` Lexicons are for rehearsal. Public publication requires a
controlled Lexicon authority and approved access to the publishing account.
[Commands, pinned Lexicons, and Docker rehearsal](https://github.com/neume-dev/neume/tree/main/integrations/atproto)

## Share a recording or a listen

A rendered recording carries what you can hear. A revision link carries
what you can inspect. When preparing a music-service action, check the
selected recording, exact revision reference, artist account, and visibility.
The local adapters prepare a Bluesky card, a plyr.fm upload, or a Teal play
against pinned schemas. A play report describes a listen that the account
holder agreed to record. It has its own authorization. Service rehearsals
need an authorized account and independently verified receipts for each
destination. [Music service plan and evidence](https://github.com/neume-dev/neume/issues/39)
