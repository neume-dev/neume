# OSC control input

Neume accepts Open Sound Control messages through a bounded UDP edge. OSC is
an adapter over the existing endpoint namespace. It does not define another
control registry, mapping language, clock, scheduler, or runtime command
protocol.

## Ownership and flow

`neume-rt` owns UDP input mechanics:

1. authorize the bind address and source IP;
2. rate-limit each source before parsing a datagram;
3. preflight fixed byte, packet-count, and bundle-depth limits;
4. decode and flatten messages and bundles on the receive worker;
5. apply a second per-source decoded-message limit; and
6. post to one fixed-capacity worker queue without blocking.

`neume-live` owns application admission:

1. parse the OSC address as a canonical owner-derived `EndpointPath`;
2. find the descriptor in the exact immutable `EndpointNamespace` exposed to
   the controller;
3. validate access, OSC argument tags, finite values, ranges, steps, and enum
   choices;
4. translate bundle timetags using the existing `PulseClock` tempo and beat;
5. retain future writes in a fixed-capacity ordered store; and
6. lower due writes through the existing typed `LiveRuntime` operations and
   its 256-entry nonblocking command queue.

Network decoding and endpoint validation never run in the audio callback.
When the endpoint projection changes, the application replaces the OSC input
edge with one constructed from the new immutable projection.

## Address and value mapping

An OSC message address is exactly the canonical endpoint path. For example,
the endpoint `/tracks/lead%20synth/pan` uses the same percent-encoded identity
in OSC. Address patterns and aliases are not accepted.

| Endpoint value | Accepted OSC arguments |
| --- | --- |
| trigger | no arguments |
| boolean | one OSC boolean |
| integer | one OSC `i` or `h` value |
| float | one OSC `f` or `d` value |
| text | one OSC string |
| enum | one OSC string present in the descriptor choices |

No numeric type coercion occurs across integer and floating-point endpoint
kinds. Extra arguments are rejected. Read-only descriptors are never lowered.
Boolean track state uses absolute set operations, so repeating a mute, solo,
or record-arm write is idempotent even when callback admission is delayed.

## Bundles and timetags

Messages and nested bundles preserve wire order. A nested immediate bundle
inherits its enclosing timetag. A nested bundle that precedes its enclosing
bundle is rejected.

OSC timetags are NTP wall-clock times. Neume computes their due instant and a
musical target beat from the currently selected `PulseClock` authority and
tempo. The due instant preserves OSC wall-clock semantics even if transport is
stopped. The translated beat is retained in the input snapshot as timing
evidence. Invalid pre-Unix, overflowing, or non-finite translations are
rejected.

## Network authorization

The default configuration binds an ephemeral IPv4 loopback port and accepts
only loopback sources. A wildcard or non-loopback bind requires an explicit
exact-IP allow list:

```rust,ignore
use std::net::IpAddr;
use neume_rt::{OscInputAuthorization, OscInputConfig};

let authorization = OscInputAuthorization::explicit_ip_allow_list([
    "192.0.2.40".parse::<IpAddr>()?,
])?;
let config = OscInputConfig {
    bind: "0.0.0.0:9001".parse()?,
    authorization,
    ..OscInputConfig::default()
};

# Ok::<(), Box<dyn std::error::Error>>(())
```

An explicit policy permits loopback plus only the listed non-loopback IPs. An
empty, duplicate, or unspecified source address is invalid configuration.

## Fixed limits and overload behavior

`OscInputLimits` bounds datagram bytes, packets per datagram, bundle depth,
decoded queue capacity, retained source IPs, datagrams per source per second,
and messages per source per second. `OscControlInputConfig` separately bounds
future timetag writes and the worker polling interval. Every configurable
limit also has a hard ceiling.

Flooding never grows the audio callback's work. Work is rejected at the first
full or rate-limited boundary and represented by monotonic counters. The
combined `OscControlInputSnapshot` reports network authorization, malformed
and oversized packets, pre-decode and post-decode rate limits, queue overflow,
invalid paths and values, future-store overflow, runtime saturation, lowering
failures, pending writes, and the latest translated target beat.

## Application binding

An application projects the namespace from its current owner facts, shares
the runtime with the control worker, and binds the edge:

```rust,ignore
let namespace = neume_live::project_endpoint_namespace(&owner_facts)?;
let input = neume_live::OscControlInput::bind(
    std::sync::Arc::clone(&runtime),
    namespace,
    neume_live::OscControlInputConfig::default(),
)?;
println!("OSC listening on {}", input.local_addr());
```

The application keeps `OscControlInput` alive for as long as the binding is
active. Dropping it stops and joins both workers.
