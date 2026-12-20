---
status: accepted
---

# The pedalboard's tracker and pitch shifter changes are not adopted

Open Bass Pedalboard has a hybrid tracker with a sub-octave guard (ADR 0034 there) and a tracker-guided PSOLA shifter (ADR 0057 there). Neither changes anything here.

## The tracker

ADR 0034 starts from zero crossings and checks them with MPM. This plugin already runs FFT-based MPM every 5 ms, so only its sub-octave guard is new: take the octave below when it holds at least a tenth of the power of the picked pitch.

It was measured in a throwaway test on nine synthetic voice spectra at about 30 to 46 pitches in each of the three ranges, counting readings more than 50 cents off. The guard changed **none** of the 27 results. Where MPM picks right, nothing needs fixing. Where MPM reads an octave high (a fundamental 14 dB or more under the second harmonic, with weak odd harmonics), the fundamental also holds under a tenth of the power, so the guard does not fire. A lower threshold was not tried: it is a new design that would need its own check against hum and vocal fry.

## The shifter

The pedalboard's PSOLA is the method this plugin already uses (ADR 0003). Its one addition snaps each pitch mark to the loudest sample within a quarter period. Its own measurements were made without the snap, and it reports none with it. Here it would also break a bound: the shifter reads up to 2.4 periods behind (ADR 0004), and a mark moved a quarter period later needs 2.65, more than the 2.5 the lowest range's frame holds.

## Consequences

The sound is unchanged apart from the latency (ADR 0017). A very weak fundamental can still be read an octave high; a real voice that shows it is the reason to revisit.
