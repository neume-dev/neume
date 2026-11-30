# Share an editable program on AT Protocol

Suppose a collaborator wants to change your voicing. They can download
the `.neu` file and work in Neume. A client that works in JSON can use
the same program's *syntax tree*. It can find the voicing call, change
one argument, and write the result back as source. Both views belong
to an exact revision that the collaborator can cite.

## Write and read the program as JSON

I'll use the small voicing example from the jazz tutorial. You can
substitute any `.neu` file. These commands run from the checkout.

```console
cargo run --locked -p neume-atproto -- encode-program \
  examples/book/tonal-jazz-keyboard/02-voice-the-cadence.neu > program.json
cargo run --locked -p neume-atproto -- decode-program program.json --output my-cadence.neu
```

Open `program.json` and find the binding that calls
`keyboard_voicing_plan`. The call, its positional arguments, and
its named arguments are separate parts of the tree. You'll see the
same binding in `my-cadence.neu` in the compiler's canonical spelling.
If you need the exact comments and layout, use the revision's original
source file. [Program JSON reference](../reference/score-sharing.md#editable-program-json)

## Prepare a revision

Use the composition's AT URI and the license for the exact source
you're sharing. Here the DID and timestamp key are examples for a
local test server.

```console
cargo run --locked -p neume-atproto -- preview-program \
  examples/book/tonal-jazz-keyboard/02-voice-the-cadence.neu \
  --composition at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/org.neumelang.score.composition/3ltest2222222 \
  --created-at 2026-11-29T12:00:00Z --license MIT > cadence-revision.json
```

The `program` field carries the tree. For a large or deeply nested program,
repeat the command with `--program-document cadence-program.json`. In this form
the revision names the JSON blob by CID and digest. Keep the exact
source beside it. To check the inline form, run `verify` on the
record and source. For the blob form, use `verify-program-document`
with the record, JSON document, and source in that order.

An import in the tree records what the source imports. If your
collaborator needs local modules or sample files, include the checked
project bundle you intend to share. [Project bundles](../reference/project-bundles.md) ·
[Test publishing and attachment commands](https://github.com/neume-lang/neume/tree/main/integrations/atproto#publish-and-read-on-a-local-test-pds)

## Keep the revision you started from

When you import a revision, keep its `origin.json`. It has the
revision URI and CID. Use it with `--remix-of` if you're starting a
separate composition. To move the original composition's pointer
forward, use `--parent` with its currently selected revision. This
gives each edit a definite starting point, even if two people use
the same title for their work.

The supplied client uses a disposable local PDS. See the score-sharing
reference for the schema authority required to publish these Lexicons
on the network. [AT Protocol score sharing](../reference/score-sharing.md)
