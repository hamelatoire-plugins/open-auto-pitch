---
status: accepted (built)
---

# The latency is reported only from `activate`, and no parameter changes it

CLAP 1.2 allows `clap_host_latency::changed()` only inside `clap_plugin::activate()`. nice-plug at `93940e8` calls it at once when the plugin is deactivated, and clap-validator fails its parameter tests for that. Open Bass Pedalboard met the same (ADR 0078 there). Here the voice range set the latency (ADR 0004), so changing the **Range** parameter changed it, mid-playback too.

## Decision

Every range reports the latency of the lowest one, Low voice's frame, about 40 ms. `process` never reports latency. The range now only picks the frame the pitch is measured on, so switching it no longer restarts the shifter or leaves a gap.

The shifter still covers every range: a longer delay only gives a grain more time to arrive.

## Considered options

- **Keep the range's latency and apply it at the next `activate`.** A host would have to be restarted for a range change to take effect, and the shifter would run a longer range in a shorter latency until then, which its grains can't.
- **Patch nice-plug.** Rejected for the reasons in the pedalboard's ADR 0078.

## Consequences

- Middle and High voice were about 27 and 16 ms, and are now 40 ms. Sessions reopen with the host compensating the new figure, so tracks stay aligned, but live monitoring through a high range is later than before.
- `the_latency_is_the_same_for_every_range` and `a_range_change_keeps_the_voice_going` hold this.

## Revisit when

nice-plug reports a latency change only from `activate`. Then each range can report its own latency again.
