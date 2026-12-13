# Refract Companion backport
This is crates.io eframe 0.31.1, with the original MIT and Apache-2.0 licenses.

Only native/run.rs differs. The Windows scheduler no longer selects Poll
when requesting a redraw. Hidden or minimised windows, which can stop
receiving native redraw events, get a delayed direct pass instead; their
immediate repaint requests are floored at 100 ms. Scheduled redraw processing
does not recurse, and a stop request still exits the event loop.

Backport design reference: https://github.com/emilk/egui/pull/7905
Issue and Windows platform behaviour: https://github.com/emilk/egui/issues/7776
Non-Windows redraw scheduling is left on the original code path.
